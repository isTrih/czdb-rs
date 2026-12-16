<p align="center">
  <img src="./docs/banner.svg" alt="czdb-rs · Rust + WebAssembly" width="100%">
</p>

<h1 align="center">CZ88 Community Edition · Open-source Rust reader</h1>

<p align="center">
  <strong>IP geolocation data provided by <a href="https://www.cz88.net">CZ88 (纯真)</a></strong>
</p>

<p align="center">
  <a href="https://www.cz88.net/geo-public"><img src="https://img.shields.io/badge/CZ88-Community-11776e?style=flat-square" alt="CZ88 Community Edition"></a>
  <a href="https://crates.io/crates/czdb-rs"><img src="https://img.shields.io/crates/v/czdb-rs?style=flat-square&amp;logo=rust&amp;color=bd5232" alt="crates.io"></a>
  <a href="https://www.npmjs.com/package/czdb-rs"><img src="https://img.shields.io/npm/v/czdb-rs?style=flat-square&amp;logo=npm&amp;color=bd3841" alt="npm"></a>
  <a href="https://docs.rs/czdb-rs"><img src="https://img.shields.io/badge/docs.rs-API-3465a0?style=flat-square" alt="docs.rs"></a>
  <a href="https://github.com/isTrih/czdb-rs/blob/main/LICENSE.txt"><img src="https://img.shields.io/badge/license-Apache--2.0-11776e?style=flat-square" alt="Apache-2.0"></a>
</p>

<p align="center">
  <a href="https://www.cz88.net/geo-public"><strong>Get CZ88 Community Edition</strong></a> · <a href="#benchmarks">Benchmarks</a> · <a href="#quick-start">Quick start</a> · <a href="https://github.com/isTrih/czdb-rs/blob/main/README.md">中文</a>
</p>

**For AI agents** · [Look up IPs, emit JSON Lines or integrate with Rust, Node.js and Bun](AGENTS.md)

## From QQWry to CZDB, thank you to CZ88 and its contributors

For many developers in China, CZ88 was the first tool they used to look up the city or network operator behind an IP address. The format has evolved from QQWry to CZDB, and the community still helps keep the data current.

[CZ88 has published a free IP database since 2005](https://www.cz88.net/help/community). When an address range changes hands or a local network changes, people who know that network can report a correction. [Community Edition](https://www.cz88.net/geo-public) receives **weekly updates**. We thank the CZ88 team for maintaining and publishing the data, and everyone who has taken the time to submit corrections.

CZ88 already shares [readers in several languages](https://www.cz88.net/help/community). We built `czdb-rs` to make the same data easy to use in Rust. Load a CZDB file once and look up IPv4 or IPv6 addresses locally. Node.js and Bun use the same Rust code through WebAssembly. Queries never send IP addresses to a remote service.

### Which edition fits your project?

| | [Community Edition](https://www.cz88.net/geo-public) · supported here | [Commercial products](https://www.cz88.net/price) |
| --- | --- | --- |
| Use cases | Learning, teaching, research and non-commercial prototypes | Production apps, SaaS and advertising |
| Data and support | Community corrections, without commercial accuracy or support commitments | Professional maintenance, with district or street detail and support depending on the product |
| Access | Apply for free access to offline IPv4 and IPv6 CZDB files | Purchase an offline database or online API access |

> **Code and data are licensed separately.** `czdb-rs` is an independent project. [Apache-2.0](https://github.com/isTrih/czdb-rs/blob/main/LICENSE.txt) applies to the code only. Follow the [community terms](https://www.cz88.net/geo-public) for data access, keys and attribution. [CZ88 advises](https://www.cz88.net/faq) against using community data directly as a commercial database. For commercial deployments, confirm licensing with CZ88 and choose the appropriate product.

## Benchmarks

Local 0.2.0 release build on Windows x64 with an i7-10700, rustc 1.100.1 and the 2026-12-09 public files. Lookup columns show nanoseconds per sample, excluding initialization and export.

| Family and mode | Init ms | Retained heap MiB | `search` | Numeric | `search` plus explicit copy |
| --- | ---: | ---: | ---: | ---: | ---: |
| IPv4 Memory | 37.980 | 24.97 | 28.82 | 14.87 | 87.78 |
| IPv4 BTree | 0.031 | 30.74 | 137.35 | 106.28 | 258.71 |
| IPv6 Memory | 15.313 | 11.31 | 38.65 | 26.31 | 98.31 |
| IPv6 BTree | 0.020 | 17.69 | 107.82 | 96.20 | 162.29 |

The table reports medians across three runs. Each run uses two warmups and nine timed rounds for lookups and seven rounds for initialization, excluding file I/O. Heap figures sum buffer capacities and exclude allocator overhead. For 100,000 randomly sampled record starts, numeric Memory lookups took 107.44 ns for IPv4 and 154.91 ns for IPv6. IPv4 varied from 102.26 to 124.31 ns across runs.

[Run the benchmark locally](#local-verification) with the [IPv4](https://github.com/isTrih/czdb-rs/blob/main/tests/IPV4.txt) and [IPv6](https://github.com/isTrih/czdb-rs/blob/main/tests/IPV6.txt) samples to measure your setup.

## Quick start

1. Get the database files and matching key from [CZ88 Community Edition](https://www.cz88.net/geo-public). The examples read from `czdb/` in the current working directory.
2. Set `CZDB_KEY` or `CZDB_SECRET` in the environment. Keep the key out of source control.
3. Create one searcher per address family and reuse it. Dual-stack applications need both files.

| Family | File | Example address |
| --- | --- | --- |
| IPv4 | `czdb/cz88_public_v4.czdb` | `8.8.8.8` |
| IPv6 | `czdb/cz88_public_v6.czdb` | `2001:4860:4860::8888` |

### Rust

```bash
cargo add czdb-rs
```

```rust
use czdb_rs::DbSearcher;
use std::env;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let key = env::var("CZDB_KEY").or_else(|_| env::var("CZDB_SECRET"))?;
    let db = DbSearcher::from_file("czdb/cz88_public_v4.czdb", &key)?;

    for ip in ["8.8.8.8", "1.1.1.1"] {
        println!("{ip}\t{}", db.search(ip)?);
    }
    Ok(())
}
```

The examples use the 0.2.0 APIs in this checkout. To test locally before publication, use a Cargo path dependency and import the JS module from `pkg/czdb_rs.js` after `make build-wasm`. Version 0.2.0 requires Rust 1.88 or later. `search` now returns `Result<&str, CzdbError>`. Call `db.search(ip)?.to_owned()` only when the result must outlive the searcher.

| Input or use case | Method |
| --- | --- |
| IP string | `db.search("8.8.8.8")?` |
| Parsed address | `db.search_ip(ip)?`, `db.search_v4(v4)?`, `db.search_v6(v6)?` |
| Numeric address in network order | `db.search_u32(0x08080808)?`, `db.search_u128(1)?` |
| Reuse a String | `db.search_into(ip, &mut out)?` replaces the contents on success |

Single lookups borrow their results. For numeric addresses, `search_u32` and `search_u128` skip parsing. Geographic columns are joined at initialization. Memory caches repaired UTF-8 at load time. For public files, BTree scans and caches repairs only when it encounters invalid UTF-8.

### Node.js / Bun · WebAssembly

```bash
npm install czdb-rs
# bun add czdb-rs
```

```js
import { readFileSync } from "node:fs";
import { CzdbSearcher } from "czdb-rs";

const key = process.env.CZDB_KEY || process.env.CZDB_SECRET;
if (!key) throw new Error("Set CZDB_KEY or CZDB_SECRET");

const data = readFileSync("czdb/cz88_public_v4.czdb");
const db = new CzdbSearcher(data, key);
try {
  console.log(db.search("8.8.8.8"));
  console.log(db.search_u32(0x08080808));
  console.log(db.search_batch("1.1.1.1\n8.8.4.4"));
  console.log(db.search_batch_u32(new Uint32Array([0x01010101, 0x08080404])));
} finally {
  db.free();
}
```

### Handling results

- **Match** — `search` returns a region string. Fields depend on the database. The repository sample maps `1.0.1.0` to `中国–福建\t电信`, where `\t` represents a tab.
- **Miss** — `search` returns `"Unknown"`. A malformed IP or an address family mismatch returns `Err` in Rust and throws in JavaScript.
- **Batch** — `search_batch` accepts a single LF- or CRLF-separated string. `search_batch_u32` accepts a `Uint32Array`. Both return an LF-separated string in input order with `"Error"` for failed lookups.

## Search modes

Memory rebuilds a compact index and releases the original index bytes. BTree retains the entire file and builds a small block index for fast startup. In Rust, `db.heap_bytes()` reports retained buffer capacity.

| Mode | Index | Rust | JavaScript |
| --- | --- | --- | --- |
| Memory (default) | Adaptive prefix tables and compact ranges | `DbSearcher::new(data, &key)?` | `new CzdbSearcher(data, key)` |
| BTree | Search a smaller block index, then binary search within a block | `DbSearcher::with_mode(data, &key, SearchMode::BTree)?` | `new CzdbSearcher(data, key, 1)` |

Import `czdb_rs::searcher::SearchMode` for BTree in Rust. In JavaScript, `db.search_mode()` returns `0` for Memory or `1` for BTree.

## Local verification

Synthetic tests run without a key. With both files in `czdb/` and `CZDB_KEY` or `CZDB_SECRET` in the environment or root `.env`, the suite also checks every record boundary, block start, sample and 100,000 random addresses per family.

```bash
cargo test --release -- --nocapture
cargo test --release --test bench_rust -- --ignored --nocapture
make test-js
```

Benchmarks report initialization, lookup and export times separately. Output goes to `target/bench/`. JS verification requires wasm-pack and Bun and checks the selected mode and both batch APIs.
