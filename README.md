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

下面是仓库记录的 Rust Release 历史成绩。每个数字都是**整批 IP 的总耗时**，包含查询、结果格式化和缓冲写入，不含数据库初始化。

| 地址类型 | 查询次数 | Memory | BTree |
| :--- | ---: | ---: | ---: |
| IPv4 | 5,485 | **1.46 ms** | 1.65 ms |
| IPv6 | 2,010 | **0.43 ms** | 0.48 ms |

仓库还记录了 WASM 默认模式的整批用时，IPv4 为 **8.75 ms**，IPv6 为 **1.51 ms**。两套脚本的计时范围不同，原始记录也未注明硬件和数据库版本，数据仅供参考。

可用仓库中的 [IPv4 样本](https://github.com/isTrih/czdb-rs/blob/main/tests/IPV4.txt)和 [IPv6 样本](https://github.com/isTrih/czdb-rs/blob/main/tests/IPV6.txt)在自己的机器上[复测](#本地验证)。

## 快速开始

1. 从[纯真社区版](https://www.cz88.net/geo-public)获取数据库和配套密钥。示例从当前工作目录的 `czdb/` 下读取文件。
2. 将密钥设为环境变量 `CZDB_SECRET`，避免把密钥写入源码或提交到仓库。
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

### 如何处理查询结果

- **命中**时，`search` 返回归属地字符串，字段随数据库而定。仓库样例中，`1.0.1.0` 对应 `中国–福建\t电信`，其中 `\t` 表示制表符。
- **未命中**时返回 `"Unknown"`。IP 格式错误或地址类型与数据库不匹配时，Rust 返回 `Err`，JavaScript 抛出异常。
- **批量查询**时，`search_batch` 按输入顺序返回结果，单项查询出错时该项为 `"Error"`。需要具体错误时请逐条调用 `search`。

## 查询模式

两种模式都将完整数据库保留在内存中，区别在于额外构建的索引。

| 模式 | 索引方式 | Rust | JavaScript |
| --- | --- | --- | --- |
| Memory（默认） | 为每个 IP 段建立起始地址索引，直接二分查找 | `DbSearcher::new(data, &key)?` | `new CzdbSearcher(data, key)` |
| BTree | 先查块索引，再在块内二分查找，减少额外索引内存 | `DbSearcher::with_mode(data, &key, SearchMode::BTree)?` | `CzdbSearcher.new_with_mode(data, key, 1)` |

Rust 使用 BTree 时需导入 `czdb_rs::searcher::SearchMode`。JavaScript 可调用 `db.search_mode()` 确认模式，`0` 表示 Memory，`1` 表示 BTree。

## 本地验证

在仓库根目录准备好两份数据库和 `CZDB_SECRET` 后运行以下命令。

```bash
cargo test --test test_search
cargo test --release --test bench_rust bench_all_modes -- --exact --nocapture
```

基准测试会覆盖 `tests/output/` 下对应的 Rust 结果文件。计时包含查询、格式化和缓冲写入，适合比较同一环境下的整批耗时。
