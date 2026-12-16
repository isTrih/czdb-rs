mod common;
use common::{body, key, le, random, samples};
use czdb_rs::searcher::{DbSearcher, SearchMode};
use std::{
    fs,
    hint::black_box,
    io::{BufWriter, Write},
    net::{Ipv4Addr, Ipv6Addr},
    time::Instant,
};

fn median_ns<T, R>(inputs: &[T], mut lookup: impl FnMut(&T) -> R) -> f64 {
    let repeats = 100_000usize.div_ceil(inputs.len());
    let mut times = Vec::new();
    for round in 0..11 {
        let now = Instant::now();
        for _ in 0..repeats {
            for input in inputs {
                black_box(lookup(black_box(input)));
            }
        }
        if round >= 2 {
            times.push(now.elapsed().as_nanos() as f64 / (repeats * inputs.len()) as f64);
        }
    }
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

fn measure(version: u8, mode: SearchMode, key: &str) {
    let file = fs::read(format!("czdb/cz88_public_v{version}.czdb")).unwrap();
    let mut init = Vec::new();
    for _ in 0..7 {
        let bytes = file.clone(); // Simulate a fresh read, outside initialization timing.
        let now = Instant::now();
        let db = DbSearcher::with_mode(bytes, key, mode).unwrap();
        init.push(now.elapsed());
        black_box(db);
    }
    init.sort();
    let db = DbSearcher::with_mode(file.clone(), key, mode).unwrap();
    let ips = samples(version);
    let owned = median_ns(&ips, |s| db.search(s).unwrap().to_owned());
    let borrowed = median_ns(&ips, |s| db.search(s).unwrap());
    let data = body(&file, key);
    let start = le(&data[5..]);
    let last = le(&data[13..]);
    let mut rng = random();
    macro_rules! numeric {
        ($ty:ty,$addr:ty,$method:ident) => {{
            let numbers: Vec<$ty> = ips
                .iter()
                .map(|s| <$ty>::from(s.parse::<$addr>().unwrap()))
                .collect();
            let width = std::mem::size_of::<$ty>();
            let step = 2 * width + 5;
            let count = (last - start) / step + 1;
            let records: Vec<_> = (0..100_000)
                .map(|_| {
                    let p = start + (rng() as usize % count) * step;
                    <$ty>::from_be_bytes(data[p..p + width].try_into().unwrap())
                })
                .collect();
            (
                median_ns(&numbers, |&ip| db.$method(ip).unwrap()),
                median_ns(&records, |&ip| db.$method(ip).unwrap()),
            )
        }};
    }
    let (typed, random) = if version == 4 {
        numeric!(u32, Ipv4Addr, search_u32)
    } else {
        numeric!(u128, Ipv6Addr, search_u128)
    };

    let results: Vec<_> = ips.iter().map(|s| db.search(s).unwrap()).collect();
    fs::create_dir_all("target/bench").unwrap();
    let now = Instant::now();
    let path = format!(
        "target/bench/rust_ipv{version}_{}.txt",
        format!("{mode:?}").to_lowercase()
    );
    let mut out = BufWriter::new(fs::File::create(path).unwrap());
    for (ip, result) in ips.iter().zip(results) {
        writeln!(out, "{ip}\t{result}").unwrap();
    }
    out.flush().unwrap();
    let export = now.elapsed();
    println!("IPv{version} {mode:?} | init {:.3} ms | heap {:.2} MiB | {} samples ns/op: search {borrowed:.2}, explicit copy {owned:.2}, numeric {typed:.2} | 100k random record starts numeric {random:.2} ns/op | export {:.3} ms",init[3].as_secs_f64()*1e3,db.heap_bytes() as f64/1048576.0,ips.len(),export.as_secs_f64()*1e3);
}

#[test]
#[ignore = "requires both public files and a key, run in release with --ignored --nocapture"]
fn bench_all_modes() {
    let key = key().expect("Set CZDB_KEY or CZDB_SECRET");
    for version in [4, 6] {
        for mode in [SearchMode::Memory, SearchMode::BTree] {
            measure(version, mode, &key);
        }
    }
}
