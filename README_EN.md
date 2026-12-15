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

Historical Rust release results show **total time per batch**, including lookup, formatting and buffered writes. They exclude database initialization.

| Family | Lookups | Memory | BTree |
| :--- | ---: | ---: | ---: |
| IPv4 | 5,485 | **1.46 ms** | 1.65 ms |
| IPv6 | 2,010 | **0.43 ms** | 0.48 ms |

Historical WASM default-mode times were **8.75 ms** for IPv4 and **1.51 ms** for IPv6. The two scripts time different operations. Hardware and database versions were not recorded.

[Run the benchmark locally](#local-verification) with the [IPv4](https://github.com/isTrih/czdb-rs/blob/main/tests/IPV4.txt) and [IPv6](https://github.com/isTrih/czdb-rs/blob/main/tests/IPV6.txt) samples to measure your setup.

## Quick start

1. Get the database files and matching key from [CZ88 Community Edition](https://www.cz88.net/geo-public). The examples read from `czdb/` in the current working directory.
2. Set the `CZDB_SECRET` environment variable. Keep the key out of source control.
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
use czdb_rs::searcher::DbSearcher;
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let key = env::var("CZDB_SECRET")?;
    let data = fs::read("czdb/cz88_public_v4.czdb")?;
    let db = DbSearcher::new(data, &key)?;

    for ip in ["8.8.8.8", "1.1.1.1"] {
        println!("{ip}\t{}", db.search(ip)?);
    }
    Ok(())
}
```

### Node.js / Bun · WebAssembly

```bash
npm install czdb-rs
# bun add czdb-rs
```

```js
import { readFileSync } from "node:fs";
import { CzdbSearcher } from "czdb-rs";

const key = process.env.CZDB_SECRET;
if (!key) throw new Error("CZDB_SECRET is required");

const data = readFileSync("czdb/cz88_public_v4.czdb");
const db = new CzdbSearcher(data, key);
try {
  console.log(db.search("8.8.8.8"));
  console.log(db.search_batch(["1.1.1.1", "8.8.4.4"]));
} finally {
  db.free();
}
```

### Handling results

- **Match** — `search` returns a region string. Fields depend on the database. The repository sample maps `1.0.1.0` to `中国–福建\t电信`, where `\t` represents a tab.
- **Miss** — `search` returns `"Unknown"`. A malformed IP or an address family mismatch returns `Err` in Rust and throws in JavaScript.
- **Batch** — `search_batch` preserves input order and returns `"Error"` for each failed lookup. Use `search` for detailed errors.

## Search modes

Both modes keep the entire database in memory. They differ in the extra index they build.

| Mode | Index | Rust | JavaScript |
| --- | --- | --- | --- |
| Memory (default) | Binary search over the start addresses of all IP ranges | `DbSearcher::new(data, &key)?` | `new CzdbSearcher(data, key)` |
| BTree | Search a smaller block index, then binary search within a block | `DbSearcher::with_mode(data, &key, SearchMode::BTree)?` | `CzdbSearcher.new_with_mode(data, key, 1)` |

Import `czdb_rs::searcher::SearchMode` for BTree in Rust. In JavaScript, `db.search_mode()` returns `0` for Memory or `1` for BTree.

## Local verification

With both databases and `CZDB_SECRET` in place, run these commands from the repository root.

```bash
cargo test --test test_search
cargo test --release --test bench_rust bench_all_modes -- --exact --nocapture
```

The benchmark overwrites the corresponding Rust results under `tests/output/`. It measures lookups, formatting and buffered writes together. Use it to compare whole batches in the same environment.
