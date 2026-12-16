// Run from the repository root with bun run npm-test/bench.ts.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { strict as assert } from "node:assert";
import { CzdbSearcher } from "../pkg/czdb_rs.js";

const key = process.env.CZDB_KEY || process.env.CZDB_SECRET;
if (!key) throw new Error("Set CZDB_KEY or CZDB_SECRET");

const dir = "target/bench";
mkdirSync(dir, { recursive: true });
const native = await import("czdb").catch(() => null);
const results = [];

function measure(name: string, ips: string[], initMs: number, search: (ip: string) => string) {
    const times: number[] = [];
    let regions: string[] = [];
    for (let round = 0; round < 11; round++) {
        const start = performance.now();
        regions = ips.map(search);
        if (round >= 2) times.push(performance.now() - start);
    }
    const median = times.sort((a, b) => a - b)[4];
    const start = performance.now();
    const lines = ips.map((ip, i) => `${ip}\t${regions[i]}`);
    writeFileSync(`${dir}/${name}.txt`, lines.join("\n") + "\n");
    results.push({
        name, count: ips.length, init_ms: initMs.toFixed(3),
        query_ns: Math.round(median * 1e6 / ips.length),
        export_ms: (performance.now() - start).toFixed(3),
    });
    return regions;
}

for (const version of [4, 6]) {
    const path = `czdb/cz88_public_v${version}.czdb`;
    const data = readFileSync(path);
    const ips = readFileSync(`tests/IPV${version}.txt`, "utf8")
        .split("\n").map(s => s.split("/")[0].trim()).filter(Boolean);
    let reference: string[] | undefined;
    for (const mode of [0, 1]) {
        const start = performance.now();
        const db = new CzdbSearcher(data, key, mode);
        const init = performance.now() - start;
        try {
            assert.equal(db.search_mode(), mode);
            const name = `wasm_ipv${version}_${mode ? "btree" : "memory"}`;
            const rows = measure(name, ips, init, ip => db.search(ip));
            if (reference) assert.deepEqual(rows, reference);
            reference = rows;
            const expected = rows.join("\n");
            const input = ips.join("\r\n");
            const batch = (label: string, lookup: () => string) => {
                const times: number[] = [];
                for (let round = 0; round < 11; round++) {
                    const start = performance.now();
                    const output = lookup();
                    const elapsed = performance.now() - start;
                    assert.equal(output, expected);
                    if (round >= 2) times.push(elapsed);
                }
                const median = times.sort((a,b) => a-b)[4];
                results.push({ name: name + label, count: ips.length,
                    query_ns: Math.round(median * 1e6 / ips.length) });
            };
            batch("_batch", () => db.search_batch(input));
            assert.equal(db.search_batch("invalid\n"), "Error");
            assert.equal(db.search_batch(""), "");
            if (version === 4) {
                const numbers = Uint32Array.from(ips, ip => ip.split(".").reduce(
                    (n, octet) => n * 256 + Number(octet), 0));
                batch("_batch_u32", () => db.search_batch_u32(numbers));
                assert.equal(db.search_u32(0x08080808), db.search("8.8.8.8"));
                assert.equal(db.search_batch_u32(new Uint32Array([0, 0xffffffff])),
                    "Unknown\n" + db.search("255.255.255.255"));
            }
        } finally {
            db.free();
        }
    }
    if (native) {
        const start = performance.now();
        const db = new native.default(path, native.QueryType.MEMORY, key);
        const init = performance.now() - start;
        try {
            measure(`native_ipv${version}`, ips, init, ip => db.search(ip) ?? "Unknown");
        } finally {
            db.close();
        }
    }
}
console.table(results);
