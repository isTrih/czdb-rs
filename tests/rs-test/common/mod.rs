use aes::{
    cipher::{BlockDecrypt, KeyInit},
    Aes128,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::fs;

#[path = "../../../examples/support/mod.rs"]
mod support;
pub use support::key;

pub fn samples(version: u8) -> Vec<String> {
    fs::read_to_string(format!("tests/IPV{version}.txt"))
        .unwrap()
        .lines()
        .map(|s| s.split('/').next().unwrap().trim())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn le(bytes: &[u8]) -> usize {
    u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize
}

// Independent reader for the downloaded public fixtures. It uses neither the
// searcher's header parser nor its compact index or MessagePack decoder.
pub fn body<'a>(data: &'a [u8], key: &str) -> &'a [u8] {
    let mut block = [0u8; 16];
    block.copy_from_slice(&data[12..28]);
    Aes128::new_from_slice(&STANDARD.decode(key).unwrap())
        .unwrap()
        .decrypt_block((&mut block).into());
    &data[12 + le(&data[8..]) + le(&block[4..])..]
}

pub fn random() -> impl FnMut() -> u64 {
    let mut seed = 0x9e3779b97f4a7c15u64;
    move || {
        seed ^= seed >> 12;
        seed ^= seed << 25;
        seed ^= seed >> 27;
        seed.wrapping_mul(0x2545F4914F6CDD1D)
    }
}
