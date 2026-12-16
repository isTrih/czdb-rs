<p align="center">
  <img src="./docs/banner.svg" alt="czdb-rs · Rust + WebAssembly" width="100%">
</p>

<h1 align="center">纯真 IP 库社区版 · Rust 开源查询库</h1>

<p align="center">
  <strong>IP地址位置数据由<a href="https://www.cz88.net">纯真CZ88</a>提供支持</strong>
</p>

<p align="center">
  <a href="https://www.cz88.net/geo-public"><img src="https://img.shields.io/badge/CZ88-Community-11776e?style=flat-square" alt="CZ88 Community Edition"></a>
  <a href="https://crates.io/crates/czdb-rs"><img src="https://img.shields.io/crates/v/czdb-rs?style=flat-square&amp;logo=rust&amp;color=bd5232" alt="crates.io"></a>
  <a href="https://www.npmjs.com/package/czdb-rs"><img src="https://img.shields.io/npm/v/czdb-rs?style=flat-square&amp;logo=npm&amp;color=bd3841" alt="npm"></a>
  <a href="https://docs.rs/czdb-rs"><img src="https://img.shields.io/badge/docs.rs-API-3465a0?style=flat-square" alt="docs.rs"></a>
  <a href="https://github.com/isTrih/czdb-rs/blob/main/LICENSE.txt"><img src="https://img.shields.io/badge/license-Apache--2.0-11776e?style=flat-square" alt="Apache-2.0"></a>
</p>

<p align="center">
  <a href="https://www.cz88.net/geo-public"><strong>申请纯真社区版</strong></a> · <a href="#性能测试">性能测试</a> · <a href="#快速开始">快速开始</a> · <a href="https://github.com/isTrih/czdb-rs/blob/main/README_EN.md">English</a>
</p>

**给 AI Agent**　[直接查询 IP、输出 JSON Lines 或接入 Rust / Node.js / Bun](AGENTS.md)

## 从 QQWry 到 CZDB，感谢纯真二十多年的坚持

很多开发者第一次查一个 IP 属于哪个城市、哪家运营商，用的就是纯真 IP 库。二十多年里，文件格式变了，大家一起纠错、一起受益的习惯延续了下来。

[纯真自 2005 年起免费发布 IP 库](https://www.cz88.net/help/community)。一条宽带线路换了运营商，一段 IP 的归属地发生了变化，熟悉当地网络的用户就能把线索反馈给纯真。今天，[纯真社区版](https://www.cz88.net/geo-public)仍在**每周更新**。感谢纯真团队长期整理和发布数据，也感谢每一位提交过纠错的用户。

纯真还公开了[多种语言的 CZDB 解析程序](https://www.cz88.net/help/community)。我们写 `czdb-rs`，希望 Rust 开发者也能方便地用上这份数据。加载一次 CZDB 文件，就可以在本地反复查询 IPv4 或 IPv6。Node.js 和 Bun 通过 WebAssembly 调用同一套 Rust 实现，查询时无需把 IP 发给远程服务。

### 哪个版本适合你？

| | [纯真社区版](https://www.cz88.net/geo-public) · 本项目适配 | [纯真商业版](https://www.cz88.net/price) |
| --- | --- | --- |
| 使用场景 | 个人学习、课程演示、学术研究、非商用原型 | 商业 App、SaaS、广告投放等生产场景 |
| 数据与支持 | 社区参与纠错，无商业级精度及售后保障 | 专业团队维护，可按产品选择区县、街道等精度及售后支持 |
| 获取方式 | 申请免费授权，下载 IPv4 / IPv6 离线 CZDB 文件 | 按业务需要购买离线库或在线 API |

> **代码与数据分别授权。** `czdb-rs` 是第三方开源项目，[Apache-2.0](https://github.com/isTrih/czdb-rs/blob/main/LICENSE.txt) 仅适用于项目代码。数据库与密钥请按[纯真社区版授权说明](https://www.cz88.net/geo-public)自行申请并按要求署名。根据[纯真官方指引](https://www.cz88.net/faq)，请勿将社区版直接作为商业数据库用于上线产品，商用请向纯真确认授权并选购相应产品。

## 性能测试

0.2.0 本地 Release 复测使用 Windows x64、i7-10700、rustc 1.100.1 和 2026-12-09 社区版数据库。查询列是仓库样本的单次耗时，单位为 ns。初始化和导出单独计时。

| 地址族与模式 | 初始化 ms | 持有堆内存 MiB | `search` | 整数查询 | `search` 后显式复制 |
| --- | ---: | ---: | ---: | ---: | ---: |
| IPv4 Memory | 37.980 | 24.97 | 28.82 | 14.87 | 87.78 |
| IPv4 BTree | 0.031 | 30.74 | 137.35 | 106.28 | 258.71 |
| IPv6 Memory | 15.313 | 11.31 | 38.65 | 26.31 | 98.31 |
| IPv6 BTree | 0.020 | 17.69 | 107.82 | 96.20 | 162.29 |

每次运行预热两轮后取九轮查询中位数，再对三次运行取中位数。初始化取七轮中位数，排除文件读取。堆内存按缓冲区容量合计，不含分配器开销。随机抽取 10 万个记录起点时，Memory 整数查询的中位数为 IPv4 107.44 ns、IPv6 154.91 ns。IPv4 三次结果在 102.26–124.31 ns 之间，受系统负载影响。

可用仓库中的 [IPv4 样本](https://github.com/isTrih/czdb-rs/blob/main/tests/IPV4.txt)和 [IPv6 样本](https://github.com/isTrih/czdb-rs/blob/main/tests/IPV6.txt)在自己的机器上[复测](#本地验证)。

## 快速开始

1. 从[纯真社区版](https://www.cz88.net/geo-public)获取数据库和配套密钥。示例从当前工作目录的 `czdb/` 下读取文件。
2. 将密钥设为环境变量 `CZDB_KEY` 或 `CZDB_SECRET`，避免把密钥写入源码或提交到仓库。
3. 按地址类型创建查询器并复用。双栈应用需要分别加载两个文件。

| 地址类型 | 文件路径 | 查询示例 |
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

以上示例使用本仓库的 0.2.0 接口。测试尚未发布的本地版本时，请在依赖中指定仓库路径，JS 使用 `make build-wasm` 生成的 `pkg/czdb_rs.js`。Rust 接口需要 Rust 1.88 或更高版本。`search` 现在返回 `Result<&str, CzdbError>`。只在需要独立持有结果时调用 `db.search(ip)?.to_owned()`。

| 输入或需求 | 推荐调用 |
| --- | --- |
| 字符串 IP | `db.search("8.8.8.8")?` |
| 已解析的地址 | `db.search_ip(ip)?`、`db.search_v4(v4)?`、`db.search_v6(v6)?` |
| 网络字节序对应的整数 | `db.search_u32(0x08080808)?`、`db.search_u128(1)?` |
| 复用已有的 String | `db.search_into(ip, &mut out)?`，成功时替换内容 |

所有单条查询都直接借用结果，已有整数地址时用 `search_u32` 或 `search_u128` 可跳过解析。商业版地理列在加载时预拼接。若数据含有无效 UTF-8，Memory 加载时缓存修复后的文本，BTree 社区版首次遇到这种文本时扫描并缓存。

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

### 如何处理查询结果

- **命中**时，`search` 返回归属地字符串，字段随数据库而定。仓库样例中，`1.0.1.0` 对应 `中国–福建\t电信`，其中 `\t` 表示制表符。
- **未命中**时返回 `"Unknown"`。IP 格式错误或地址类型与数据库不匹配时，Rust 返回 `Err`，JavaScript 抛出异常。
- **批量查询**时，`search_batch` 接收用 LF 或 CRLF 分隔的 IP 字符串，`search_batch_u32` 接收 `Uint32Array`。两者都按顺序返回用 LF 分隔的字符串，单项出错时该行是 `"Error"`。

## 查询模式

Memory 初始化时重建索引，随后释放原始索引区，适合重复查询。BTree 保留完整文件，只额外加载块头，适合快速启动。`db.heap_bytes()` 返回 Rust 查询器持有的缓冲区容量总和。

| 模式 | 索引方式 | Rust | JavaScript |
| --- | --- | --- | --- |
| Memory（默认） | 自适应前缀表和紧致区间索引 | `DbSearcher::new(data, &key)?` | `new CzdbSearcher(data, key)` |
| BTree | 先查块索引，再在块内二分查找，减少额外索引内存 | `DbSearcher::with_mode(data, &key, SearchMode::BTree)?` | `new CzdbSearcher(data, key, 1)` |

Rust 使用 BTree 时需导入 `czdb_rs::searcher::SearchMode`。JavaScript 可调用 `db.search_mode()` 确认模式，`0` 表示 Memory，`1` 表示 BTree。

## 本地验证

合成库测试无需密钥。将两份数据库放在 `czdb/`，在环境变量或根目录 `.env` 设置 `CZDB_KEY` 或 `CZDB_SECRET`，即可自动校验真实库的每条记录边界、全部块首、仓库样本和每个地址族 10 万个随机地址。

```bash
cargo test --release -- --nocapture
cargo test --release --test bench_rust -- --ignored --nocapture
make test-js
```

基准分别报告初始化、查询和导出时间。结果写入 `target/bench/`。JS 测试需要 wasm-pack 和 Bun，会核验实际模式、单条与批量结果。
