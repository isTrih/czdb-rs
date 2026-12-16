use aes::{
    cipher::{BlockEncrypt, KeyInit},
    Aes128,
};
use czdb_rs::searcher::{CzdbError, DbSearcher, SearchMode};
use std::net::{Ipv4Addr, Ipv6Addr};

const KEY: &str = "AAECAwQFBgcICQoLDA0ODw==";
const RAW_KEY: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const MODES: [SearchMode; 2] = [SearchMode::Memory, SearchMode::BTree];
const BASE: usize = 28;

// Each block number is the index of its first record. All offsets are relative
// to the super header, including the last record's *start* pointer.
fn fixture(width: usize, rows: &[(u128, u128, &[u8])], blocks: &[usize]) -> Vec<u8> {
    let mut file = vec![0; 12];
    file[8] = 16;
    let mut header = [8; 16];
    header[..8].fill(0);
    Aes128::new(&RAW_KEY.into()).encrypt_block((&mut header).into());
    file.extend(header);
    let mut db = vec![0; 17 + 20 * blocks.len()];
    db[0] = (width == 16) as u8;
    db[9..13].copy_from_slice(&(20 * blocks.len() as u32).to_le_bytes());
    let mut index = Vec::new();
    for &(start, end, region) in rows {
        index.extend_from_slice(&start.to_be_bytes()[16 - width..]);
        index.extend_from_slice(&end.to_be_bytes()[16 - width..]);
        index.extend((db.len() as u32).to_le_bytes());
        index.push(region.len() as u8);
        db.extend(region);
    }
    let step = 2 * width + 5;
    let ptr = db.len();
    db[5..9].copy_from_slice(&(ptr as u32).to_le_bytes());
    db[13..17].copy_from_slice(&((ptr + index.len() - step) as u32).to_le_bytes());
    for (slot, &i) in db[17..].as_chunks_mut::<20>().0.iter_mut().zip(blocks) {
        slot[..width].copy_from_slice(&index[i * step..i * step + width]);
        slot[16..].copy_from_slice(&((ptr + i * step) as u32).to_le_bytes());
    }
    file.extend(db);
    file.extend(index);
    file
}

const A: &[u8] = b"\0\xa1A";
const B: &[u8] = b"\0\xa1B";
const C: &[u8] = b"\0\xa1C";
const D: &[u8] = b"\0\xa1D";

fn address(width: usize, value: u128) -> String {
    if width == 4 {
        Ipv4Addr::from(value as u32).to_string()
    } else {
        Ipv6Addr::from(value).to_string()
    }
}

#[test]
fn memory_includes_last_record() {
    check_blocks(SearchMode::Memory);
}
#[test]
fn btree_includes_block_heads_and_entire_last_block() {
    check_blocks(SearchMode::BTree);
}

fn check_blocks(mode: SearchMode) {
    for w in [4, 16] {
        let file = fixture(
            w,
            &[(10, 15, A), (20, 25, B), (30, 35, C), (40, 45, D)],
            &[0, 2],
        );
        let db = DbSearcher::with_mode(file, KEY, mode).unwrap();
        for i in 0..=255 {
            let expected = match i {
                10..=15 => "A",
                20..=25 => "B",
                30..=35 => "C",
                40..=45 => "D",
                _ => "Unknown",
            };
            assert_eq!(
                db.search(&address(w, i)).unwrap(),
                expected,
                "{w} bytes, IP {i}"
            );
        }
    }
}

#[test]
fn single_record_and_extremes() {
    for mode in MODES {
        for (w, max) in [(4, u32::MAX as u128), (16, u128::MAX)] {
            for (lo, hi) in [(0, max), (0, 0), (max, max), (1, max - 1)] {
                let db =
                    DbSearcher::with_mode(fixture(w, &[(lo, hi, A)], &[0]), KEY, mode).unwrap();
                for i in [0, 1, max - 1, max] {
                    assert_eq!(
                        db.search(&address(w, i)).unwrap(),
                        if (lo..=hi).contains(&i) {
                            "A"
                        } else {
                            "Unknown"
                        }
                    );
                }
            }
        }
    }
}

#[test]
fn overlap_and_duplicate_starts_use_latest_predecessor() {
    for mode in MODES {
        for w in [4, 16] {
            let db = DbSearcher::with_mode(
                fixture(
                    w,
                    &[(0, 90, A), (20, 50, B), (20, 25, C), (80, 95, D)],
                    &[0, 2],
                ),
                KEY,
                mode,
            )
            .unwrap();
            for (i, want) in [
                (19, "A"),
                (20, "C"),
                (25, "C"),
                (26, "Unknown"),
                (79, "Unknown"),
                (80, "D"),
                (96, "Unknown"),
            ] {
                assert_eq!(db.search(&address(w, i)).unwrap(), want);
            }
        }
    }
}

#[test]
fn commercial_geo_columns_and_suffix() {
    let geo = b"\xdc\0\x03\xa1X\xd9\x01Y\xda\0\x01Z";
    let mut row = vec![0xce, geo.len() as u8, 0, 0, 1];
    row.extend(b"\xa2\tQ");
    for mode in MODES {
        let mut file = fixture(4, &[(0, 10, &row)], &[0]);
        file.extend(0b1010u32.to_le_bytes());
        file.extend((1 + geo.len() as u32).to_le_bytes());
        file.extend(
            [0].iter()
                .chain(geo)
                .enumerate()
                .map(|(i, b)| b ^ RAW_KEY[i % 16]),
        );
        let db = DbSearcher::with_mode(file, KEY, mode).unwrap();
        let result: &str = db.search("0.0.0.1").unwrap();
        assert_eq!(result, "X\tZ\tQ");
        assert!(std::ptr::eq(result, db.search_u32(10).unwrap()));
    }
}

#[test]
fn invalid_index_offsets_are_errors() {
    for mode in MODES {
        let file = fixture(4, &[(1, 10, A), (15, 25, B)], &[0, 1]);
        for pos in [8, BASE + 5, BASE + 9, BASE + 13] {
            let mut bad = file.clone();
            bad[pos..pos + 4].fill(0xff);
            assert!(matches!(
                DbSearcher::with_mode(bad, KEY, mode),
                Err(CzdbError::InvalidFormat)
            ));
        }
        assert!(DbSearcher::with_mode(file[..file.len() - 1].to_vec(), KEY, mode).is_err());
    }
}

#[test]
fn typed_and_borrowed_apis() {
    for mode in MODES {
        for w in [4, 16] {
            let mut file = fixture(w, &[(1, 2, A)], &[0]);
            // The public files use zero as the first routing bound.
            file[BASE + 17..BASE + 17 + w].fill(0);
            let db = DbSearcher::with_mode(file, KEY, mode).unwrap();
            assert_eq!(db.search_mode(), mode);
            let ip = address(w, 1);
            let addr = ip.parse().unwrap();
            assert_eq!(db.search_ip(addr).unwrap(), "A");
            let borrowed: &str = db.search(&ip).unwrap();
            assert_eq!(borrowed, "A");
            assert_eq!(db.search(&address(w, 0)).unwrap(), "Unknown");
            let mut out = String::with_capacity(64);
            let ptr = out.as_ptr();
            db.search_into(&ip, &mut out).unwrap();
            assert_eq!(out, "A");
            assert_eq!(ptr, out.as_ptr());
            assert!(matches!(
                db.search_into("bad", &mut out),
                Err(CzdbError::IpParseError(_))
            ));
            assert_eq!(out, "A");
            if w == 4 {
                assert_eq!(db.search_v4(Ipv4Addr::from(1)).unwrap(), "A");
                assert!(matches!(db.search("::1"), Err(CzdbError::InvalidIpType)));
                assert!(matches!(db.search_u128(1), Err(CzdbError::InvalidIpType)));
            } else {
                assert_eq!(db.search_v6(Ipv6Addr::from(1)).unwrap(), "A");
                assert!(matches!(
                    db.search("0.0.0.1"),
                    Err(CzdbError::InvalidIpType)
                ));
                assert!(matches!(db.search_u32(1), Err(CzdbError::InvalidIpType)));
            }
        }
    }
}

#[test]
fn encoding_fallbacks_and_invalid_records() {
    let encoded: &[&[u8]] = &[
        b"\xcc\0\xa1A",
        b"\xcd\0\0\xd9\x01A",
        b"\xce\0\0\0\0\xda\0\x01A",
        b"\xcf\0\0\0\0\0\0\0\0\xdb\0\0\0\x01A",
        b"\0\xa1\xff",
        b"\0",
        b"\0\xa2X",
        b"\0\xd9",
    ];
    let rows: Vec<_> = encoded
        .iter()
        .enumerate()
        .map(|(i, &r)| (i as u128, i as u128, r))
        .collect();
    for mode in MODES {
        let db = DbSearcher::with_mode(fixture(4, &rows, &[0]), KEY, mode).unwrap();
        for i in 0..4 {
            assert_eq!(db.search_u32(i).unwrap(), "A");
        }
        let repaired: &str = db.search_u32(4).unwrap();
        assert_eq!(repaired, "\u{fffd}");
        assert!(std::ptr::eq(repaired, db.search("0.0.0.4").unwrap()));
        assert_eq!(db.search_u32(5).unwrap(), "");
        for i in 6..8 {
            assert!(matches!(db.search_u32(i), Err(CzdbError::InvalidFormat)));
        }
    }
}

#[test]
fn misdirected_pointer_cannot_bypass_utf8_checks() {
    let mut file = fixture(4, &[(0, 0, b"\0\xa4\0\0\0X"), (1, 1, B)], &[0]);
    let second = file.len() - 13;
    let p = (17 + 20 + 2u32).to_le_bytes();
    file[second + 8..second + 12].copy_from_slice(&p);
    let db = DbSearcher::new(file, KEY).unwrap();
    assert!(db.search_u32(1).is_err());

    let mut file = fixture(4, &[(0, 1, b"\0\xa2\xc3\xa9")], &[0]);
    *file.last_mut().unwrap() = 3;
    let db = DbSearcher::new(file, KEY).unwrap();
    assert!(db.search_u32(0).is_err());
}

#[test]
fn wide_pointers_and_dense_prefixes() {
    for w in [4, 16] {
        let mut file = fixture(w, &[(1, 2, A)], &[0]);
        let mut row = file.split_off(file.len() - (2 * w + 5));
        let ptr = 1u32 << 24;
        file.resize(BASE + ptr as usize, 0);
        file.extend(B);
        row[2 * w..2 * w + 4].copy_from_slice(&ptr.to_le_bytes());
        for pos in [5, 13, 17 + 16] {
            file[BASE + pos..BASE + pos + 4].copy_from_slice(&(ptr + 3).to_le_bytes());
        }
        file.extend(row);
        let db = DbSearcher::new(file, KEY).unwrap();
        assert_eq!(db.search(&address(w, 1)).unwrap(), "B");

        // More than 256 starts in one prefix, with empty neighbors, gaps
        // and an interval spanning the next prefix.
        let prefix = if w == 4 {
            0x1234u128 << 16
        } else {
            0x2a0104f8u128 << 96
        };
        let mut rows: Vec<_> = (0..600)
            .map(|i| (prefix + 2 * i, prefix + 2 * i, A))
            .collect();
        rows.push((prefix + 1200, prefix + 0x20000, B));
        let db = DbSearcher::new(fixture(w, &rows, &[0, 300]), KEY).unwrap();
        for i in 0..1200 {
            assert_eq!(
                db.search(&address(w, prefix + i)).unwrap(),
                if i % 2 == 0 { "A" } else { "Unknown" }
            );
        }
        assert_eq!(db.search(&address(w, prefix + 0x10000)).unwrap(), "B");
        assert_eq!(db.search(&address(w, prefix + 0x20001)).unwrap(), "Unknown");
    }
}

#[test]
fn dense_v4_preserves_predecessors_across_sparse_and_empty_buckets() {
    // A full /24, one sparse /24, an empty /24, then a dense /24 whose
    // first record starts late enough to leave an entire 24-bit mask empty.
    let mut rows: Vec<_> = (0..256)
        .map(|i| (i, i, if i % 2 == 0 { A } else { B }))
        .collect();
    rows.push((256, 799, C));
    rows.extend((800..1024).map(|i| (i, i, if i % 2 == 0 { A } else { B })));
    let file = fixture(4, &rows, &[0, 256]);
    let db = DbSearcher::new(file, KEY).unwrap();
    for i in 0..=1024 {
        let expected = match i {
            256..=799 => "C",
            1024 => "Unknown",
            n if n % 2 == 0 => "A",
            _ => "B",
        };
        assert_eq!(db.search_u32(i).unwrap(), expected, "IP {i}");
    }
}

#[test]
fn malformed_block_and_geo_offsets() {
    let file = fixture(4, &[(1, 2, A), (3, 4, B)], &[0, 1]);
    let first = BASE + 17 + 16;
    for ptr in [
        0,
        1,
        u32::MAX,
        u32::from_le_bytes(file[first..first + 4].try_into().unwrap()) + 1,
    ] {
        let mut bad = file.clone();
        bad[first..first + 4].copy_from_slice(&ptr.to_le_bytes());
        assert!(DbSearcher::with_mode(bad, KEY, SearchMode::BTree).is_err());
    }
    for mode in MODES {
        let mut bad = file.clone();
        bad.extend(2u32.to_le_bytes());
        bad.extend(u32::MAX.to_le_bytes());
        assert!(DbSearcher::with_mode(bad, KEY, mode).is_err());
    }
}
