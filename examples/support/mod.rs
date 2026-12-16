use std::{env, fs};

// Only the repository examples and tests read .env. Applications supply the key.
pub fn key() -> Option<String> {
    for name in ["CZDB_KEY", "CZDB_SECRET"] {
        if let Ok(value) = env::var(name) {
            return Some(value);
        }
    }
    let file = fs::read_to_string(".env").ok()?;
    file.trim_start_matches('\u{feff}')
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once('=')?;
            matches!(name.trim(), "CZDB_KEY" | "CZDB_SECRET")
                .then(|| value.trim().trim_matches(['\'', '"']).to_owned())
        })
}
