# 用 czdb-rs 0.2.0 离线查询 IP

## 直接查询

在仓库根目录运行。IPv4 使用 `czdb/cz88_public_v4.czdb`，IPv6 使用 `czdb/cz88_public_v6.czdb`。只需准备输入涉及的地址族。密钥取自 `CZDB_KEY` 或 `CZDB_SECRET`，保存在环境变量或本机 `.env`。不要在命令参数、日志、回复或提交中暴露密钥。

**有 Rust 1.88+** 时运行 [Rust 示例](examples/lookup.rs)。一次传入整批 IP，按输入顺序读取标准输出。每行仅按第一个制表符切分，归属地内部也可能有制表符。

```sh
cargo run --quiet --release --example lookup -- 8.8.8.8 2001:4860:4860::8888
```

**需要 JSON Lines** 时运行 [Node.js / Bun 示例](examples/lookup.cjs)。如果缺少 `pkg/czdb_rs.js` 或对应的 `.wasm` 文件，先在源码仓库运行 `wasm-pack build --target nodejs --release`。选下面一条命令即可。Node 已有环境变量时可省略 `--env-file=.env`。

```sh
node --env-file=.env examples/lookup.cjs 8.8.8.8 2001:4860:4860::8888
bun examples/lookup.cjs 8.8.8.8 2001:4860:4860::8888
```

每行 JSON 有 `ip` 和 `region`。检查退出码为 0、输出行数等于输入数，再引用结果。`Unknown` 表示数据库未覆盖。输入错误、缺库或解密失败时报告具体错误，保留原始归属地字段。结果注明数据来源为纯真 CZ88。

## 接入其他项目

1. 确认使用 0.2.0 接口。本地 Rust 项目在 `[dependencies]` 添加 `czdb-rs = { path = "../czdb-rs" }`，按实际目录调整。Node.js / Bun 从构建后的 `pkg/czdb_rs.js` 导入 `CzdbSearcher`。已安装的包先核对版本和导出，参见 [Rust 和 JS 示例](README.md#快速开始)。
2. 每个地址族创建一个查询器并复用。默认 Memory 适合高频查询。优先启动速度时用 Rust 的 `SearchMode::BTree` 或 JS 的 `new CzdbSearcher(data, key, 1)`。JS 用完在 `finally` 中调用 `free()`。
3. Rust 用 `db.search("8.8.8.8")?` 查询字符串，已有 `IpAddr` 时用 `search_ip`，已有整数时用 `search_u32` 或 `search_u128`。结果是借用的 `&str`，仅需独立持有时调用 `.to_owned()`。应用自行读取密钥并传给构造函数。
4. JS 批量查询按地址族分组。`search_batch` 接收换行分隔的字符串，IPv4 整数可直接传 `search_batch_u32(new Uint32Array([0x08080808]))`。按 LF 拆分返回值，单项失败为 `Error`。混合地址族按原下标还原顺序。
5. 验收时对比同库的 `8.8.8.8` 和 `0x08080808` 查询结果。用无效输入检查错误处理。真实库会更新，避免写死地区或运营商。
