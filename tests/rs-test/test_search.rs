mod common;
use common::{body, key, le, random, samples};
use czdb_rs::{DbSearcher, IpType, SearchMode};
use std::{fs, net::IpAddr, path::Path};

fn value(bytes: &[u8]) -> u128 {
    bytes.iter().fold(0, |n, &b| (n << 8) | b as u128)
}

fn public_region<'a>(db: &'a [u8], row: &[u8]) -> &'a str {
    let p = le(&row[row.len() - 5..]);
    let mut bytes = &db[p..p + row[row.len() - 1] as usize];
    assert_eq!(rmp::decode::read_int::<u64, _>(&mut bytes).unwrap(), 0);
    let len = rmp::decode::read_str_len(&mut bytes).unwrap() as usize;
    std::str::from_utf8(&bytes[..len]).unwrap()
}

fn verify(version: u8, width: usize) {
    let path = format!("czdb/cz88_public_v{version}.czdb");
    let Some(key) = key().filter(|_| Path::new(&path).exists()) else {
        eprintln!("Skipping optional IPv{version} public fixture (requires {path} and CZDB_KEY or CZDB_SECRET)");
        return;
    };
    let memory = DbSearcher::from_file(&path, &key).unwrap();
    assert_eq!(
        memory.ip_type(),
        if width == 4 {
            IpType::Ipv4
        } else {
            IpType::Ipv6
        }
    );
    let file = fs::read(path).unwrap();
    let tree = DbSearcher::with_mode(file.clone(), &key, SearchMode::BTree).unwrap();
    let db = body(&file, &key);
    let step = 2 * width + 5;
    let start = le(&db[5..]);
    let raw = &db[start..le(&db[13..]) + step];
    let count = raw.len() / step;
    let row = |i: usize| &raw[i * step..(i + 1) * step];
    let first = |i| value(&row(i)[..width]);
    let last = |i| value(&row(i)[width..2 * width]);
    let check = |ip: u128, expected: &str| {
        for searcher in [&memory, &tree] {
            let actual = if width == 4 {
                searcher.search_u32(ip as u32)
            } else {
                searcher.search_u128(ip)
            }
            .unwrap();
            assert_eq!(
                actual,
                expected,
                "IPv{version} {:?} at {ip:x}",
                searcher.search_mode()
            );
        }
    };
    let oracle = |ip: u128| {
        let mut lo = 0;
        let mut hi = count;
        while lo < hi {
            let mid = (lo + hi) / 2;
            if first(mid) <= ip {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        if lo == 0 || last(lo - 1) < ip {
            "Unknown"
        } else {
            public_region(db, row(lo - 1))
        }
    };

    // Every record, including the last. Clip an overlapping end at the next
    // start and check the original end separately against the full index.
    for i in 0..count {
        let lo = first(i);
        let hi = last(i);
        let next = (i + 1 < count).then(|| first(i + 1));
        if next == Some(lo) {
            continue;
        }
        let expected = public_region(db, row(i));
        check(lo, expected);
        match next {
            Some(n) if n <= hi => {
                check(n - 1, expected);
                check(hi, oracle(hi));
            }
            Some(n) if hi + 1 < n => {
                check(hi, expected);
                check(hi + 1, "Unknown");
                check(n - 1, "Unknown");
            }
            _ => check(hi, expected),
        }
    }
    let mut blocks = 0;
    for h in db[17..17 + le(&db[9..])].as_chunks::<20>().0 {
        let ptr = le(&h[16..]);
        if ptr == 0 {
            break;
        }
        let bound = value(&h[..width]);
        check(bound, oracle(bound));
        let i = (ptr - start) / step;
        check(first(i), public_region(db, row(i)));
        blocks += 1;
    }
    let mask = if width == 4 {
        u32::MAX as u128
    } else {
        u128::MAX
    };
    for ip in [0, 1, mask] {
        check(ip, oracle(ip));
    }
    let ips = samples(version);
    for s in &ips {
        let ip = match s.parse::<IpAddr>().unwrap() {
            IpAddr::V4(ip) => u32::from(ip) as u128,
            IpAddr::V6(ip) => ip.into(),
        };
        let want = oracle(ip);
        assert_eq!(memory.search(s).unwrap(), want);
        assert_eq!(tree.search(s).unwrap(), want);
    }
    let mut rng = random();
    for _ in 0..100_000 {
        let ip = (((rng() as u128) << 64) | rng() as u128) & mask;
        check(ip, oracle(ip));
    }
    println!("IPv{version} verified {count} records, {blocks} blocks, {} samples, 100000 random addresses",ips.len());
}

#[test]
fn public_ipv4() {
    verify(4, 4);
}
#[test]
fn public_ipv6() {
    verify(6, 16);
}
