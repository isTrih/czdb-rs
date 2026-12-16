// Run from the repository root with node --env-file=.env examples/lookup.cjs 8.8.8.8 ::1
const { readFileSync } = require("node:fs");
const { isIP } = require("node:net");
const { CzdbSearcher } = require("../pkg/czdb_rs.js");

const key = process.env.CZDB_KEY || process.env.CZDB_SECRET;
if (!key) throw new Error("Set CZDB_KEY or CZDB_SECRET");
const ips = process.argv.slice(2);
if (!ips.length || ips.some(ip => !isIP(ip))) {
    throw new Error("Pass one or more IPv4 or IPv6 addresses");
}

const databases = new Map();
try {
    for (const ip of ips) {
        const family = isIP(ip);
        if (!databases.has(family)) {
            const data = readFileSync(`czdb/cz88_public_v${family}.czdb`);
            databases.set(family, new CzdbSearcher(data, key));
        }
        const region = databases.get(family).search(ip);
        console.log(JSON.stringify({ ip, region }));
    }
} finally {
    for (const db of databases.values()) db.free();
}
