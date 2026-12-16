mod decrypt;
pub mod searcher;

pub use crate::searcher::{CzdbError, DbSearcher, IpType, SearchMode};

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::{DbSearcher, SearchMode};
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub struct CzdbSearcher {
        inner: DbSearcher,
    }

    fn js_error(error: super::CzdbError) -> JsError {
        JsError::new(&error.to_string())
    }

    fn lines<'a>(
        values: impl Iterator<Item = Result<&'a str, super::CzdbError>>,
        capacity: usize,
    ) -> String {
        let mut out = String::with_capacity(capacity);
        for (i, value) in values.enumerate() {
            if i != 0 {
                out.push('\n');
            }
            out.push_str(value.unwrap_or("Error"));
        }
        out
    }

    #[wasm_bindgen]
    impl CzdbSearcher {
        /// Default to Memory (0). Pass 1 for BTree.
        #[wasm_bindgen(constructor)]
        pub fn new(data: Vec<u8>, key: &str, mode: Option<u8>) -> Result<CzdbSearcher, JsError> {
            let mode = match mode.unwrap_or(0) {
                0 => SearchMode::Memory,
                1 => SearchMode::BTree,
                _ => return Err(JsError::new("Expected mode 0 (Memory) or 1 (BTree)")),
            };
            let inner = DbSearcher::with_mode(data, key, mode).map_err(js_error)?;
            Ok(Self { inner })
        }

        #[wasm_bindgen(unchecked_return_type = "string")]
        pub fn search(&self, ip: &str) -> Result<JsValue, JsError> {
            self.inner
                .search(ip)
                .map(JsValue::from_str)
                .map_err(js_error)
        }

        #[wasm_bindgen(unchecked_return_type = "string")]
        pub fn search_u32(&self, ip: u32) -> Result<JsValue, JsError> {
            self.inner
                .search_u32(ip)
                .map(JsValue::from_str)
                .map_err(js_error)
        }

        /// One IP per line (LF or CRLF). Failed lookups become "Error".
        pub fn search_batch(&self, ips: &str) -> String {
            lines(ips.lines().map(|ip| self.inner.search(ip)), ips.len())
        }

        /// One IPv4 address per element. Returns LF-separated results in order.
        pub fn search_batch_u32(&self, ips: &[u32]) -> String {
            lines(
                ips.iter().map(|&ip| self.inner.search_u32(ip)),
                ips.len() * 4,
            )
        }

        pub fn search_mode(&self) -> u8 {
            match self.inner.search_mode() {
                SearchMode::Memory => 0,
                SearchMode::BTree => 1,
            }
        }
    }
}
