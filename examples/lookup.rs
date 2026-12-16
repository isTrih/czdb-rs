//! Run from the repository root with `cargo run -q --release --example lookup -- 8.8.8.8 ::1`.
mod support;

use czdb_rs::DbSearcher;
use std::{env, error::Error, net::IpAddr};

fn main() -> Result<(), Box<dyn Error>> {
    let ips: Vec<IpAddr> = env::args()
        .skip(1)
        .map(|s| s.parse())
        .collect::<Result<_, _>>()?;
    if ips.is_empty() {
        return Err("Pass one or more IPv4 or IPv6 addresses".into());
    }
    let key = support::key().ok_or("Set CZDB_KEY or CZDB_SECRET in the environment or .env")?;
    let mut v4 = None;
    let mut v6 = None;
    for ip in ips {
        let (slot, path) = match ip {
            IpAddr::V4(_) => (&mut v4, "czdb/cz88_public_v4.czdb"),
            IpAddr::V6(_) => (&mut v6, "czdb/cz88_public_v6.czdb"),
        };
        let db = match slot {
            Some(db) => db,
            None => {
                slot.insert(DbSearcher::from_file(path, &key).map_err(|e| format!("{path} - {e}"))?)
            }
        };
        println!("{ip}\t{}", db.search_ip(ip)?);
    }
    Ok(())
}
