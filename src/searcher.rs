//! CZDB lookups over an owned database buffer.
mod index;
mod parse;
mod region;

use crate::decrypt::decrypt_aes_ecb;
use index::{Address, Blocks, Index};
use region::{Geo, Regions};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use thiserror::Error;
use CzdbError::InvalidFormat;

#[derive(Error, Debug)]
pub enum CzdbError {
    #[error("IO error")]
    IoError(#[from] std::io::Error),
    #[error("Decryption error")]
    DecryptError(#[from] crate::decrypt::DecryptError),
    #[error("Invalid database format")]
    InvalidFormat,
    #[error("Client ID mismatch")]
    ClientIdMismatch,
    #[error("IP parse error")]
    IpParseError(#[from] std::net::AddrParseError),
    #[error("Invalid IP Type")]
    InvalidIpType,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IpType {
    Ipv4,
    Ipv6,
}

/// Search mode enumeration
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SearchMode {
    /// Full memory load with optimized binary search
    Memory,
    /// Keep the original file buffer and index only the block headers.
    BTree,
}

#[inline]
fn le32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}

fn offset(data: &[u8], key: &str) -> Result<usize, CzdbError> {
    let header = data.get(..12).ok_or(InvalidFormat)?;
    let size = le32(&header[8..]) as usize;
    let encrypted = data[12..].get(..size).ok_or(InvalidFormat)?;
    let decoded = decrypt_aes_ecb(key, encrypted)?;
    if decoded.len() < 8 {
        return Err(InvalidFormat);
    }
    if le32(&decoded) >> 20 != le32(&header[4..]) {
        return Err(CzdbError::ClientIdMismatch);
    }
    (12 + size)
        .checked_add(le32(&decoded[4..]) as usize)
        .ok_or(InvalidFormat)
}

/// Reusable searcher for one address family. All successful lookups borrow
/// from this searcher. Call `.to_owned()` only if the result must outlive it.
pub struct DbSearcher {
    regions: Regions,
    index: Index,
    ip_type: IpType,
}

impl DbSearcher {
    /// Read one CZDB file and build the default Memory index.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_file(path: impl AsRef<std::path::Path>, key: &str) -> Result<Self, CzdbError> {
        Self::new(std::fs::read(path)?, key)
    }

    pub fn new(data: Vec<u8>, key: &str) -> Result<Self, CzdbError> {
        Self::with_mode(data, key, SearchMode::Memory)
    }

    pub fn with_mode(data: Vec<u8>, key: &str, mode: SearchMode) -> Result<Self, CzdbError> {
        let offset = offset(&data, key)?;
        let db = data.get(offset..).ok_or(InvalidFormat)?;
        let header = db.get(..17).ok_or(InvalidFormat)?;
        let v4 = header[0] & 1 == 0;
        let ip_type = if v4 { IpType::Ipv4 } else { IpType::Ipv6 };
        let step = if v4 { 13 } else { 37 };
        let start = le32(&header[5..]) as usize;
        let header_len = le32(&header[9..]) as usize;
        let last = le32(&header[13..]) as usize;
        // The file stores the start of the final record, not an exclusive end.
        let end = last.checked_add(step).ok_or(InvalidFormat)?;
        if start > last
            || !(last - start).is_multiple_of(step)
            || end > db.len()
            || start < 17
            || header_len > start - 17
            || !header_len.is_multiple_of(20)
        {
            return Err(InvalidFormat);
        }
        let geo = Geo::load(&db[end..], key)?;
        let mut regions = Regions::new(data, offset, start, end, step, geo.as_ref());
        let index = match mode {
            SearchMode::Memory => Index::memory(&mut regions, end, v4)?,
            SearchMode::BTree => {
                let db = &regions.data[offset..];
                let headers = &db[17..17 + header_len];
                if v4 {
                    Index::Tree4(Blocks::build(db, headers, start, end)?)
                } else {
                    Index::Tree6(Blocks::build(db, headers, start, end)?)
                }
            }
        };
        Ok(Self {
            regions,
            index,
            ip_type,
        })
    }

    /// Retained buffer capacities in bytes, excluding allocator overhead.
    pub fn heap_bytes(&self) -> usize {
        self.index.heap_bytes() + self.regions.heap_bytes()
    }

    pub fn search_mode(&self) -> SearchMode {
        match self.index {
            Index::Tree4(_) | Index::Tree6(_) => SearchMode::BTree,
            _ => SearchMode::Memory,
        }
    }

    /// Address family declared in the database header.
    pub fn ip_type(&self) -> IpType {
        self.ip_type
    }

    /// Borrow the matching region, or "Unknown" for an uncovered address.
    /// An invalid IP and a valid IP of the other family return distinct errors.
    #[inline]
    pub fn search(&self, ip: &str) -> Result<&str, CzdbError> {
        match self.ip_type {
            IpType::Ipv4 => {
                if let Some(addr) = parse::v4(ip) {
                    return self.search_u32(addr);
                }
            }
            IpType::Ipv6 => {
                if let Some(addr) = parse::v6(ip) {
                    return self.search_u128(addr);
                }
            }
        }
        // Preserve the distinction between a valid IP of the wrong family
        // and invalid syntax, including std's AddrParseError.
        self.search_ip(ip.parse()?)
    }

    /// Replace the output on success, reusing its existing allocation.
    pub fn search_into(&self, ip: &str, out: &mut String) -> Result<(), CzdbError> {
        let value = self.search(ip)?;
        out.clear();
        out.push_str(value);
        Ok(())
    }

    #[inline]
    pub fn search_ip(&self, ip: IpAddr) -> Result<&str, CzdbError> {
        match ip {
            IpAddr::V4(addr) => self.search_v4(addr),
            IpAddr::V6(addr) => self.search_v6(addr),
        }
    }

    #[inline]
    pub fn search_v4(&self, ip: Ipv4Addr) -> Result<&str, CzdbError> {
        self.search_u32(ip.into())
    }
    #[inline]
    pub fn search_v6(&self, ip: Ipv6Addr) -> Result<&str, CzdbError> {
        self.search_u128(ip.into())
    }

    /// Numeric IPv4, e.g. 0x01020304 for 1.2.3.4.
    #[inline]
    pub fn search_u32(&self, ip: u32) -> Result<&str, CzdbError> {
        let (ptr, len) = match &self.index {
            Index::Packed4(rows, radix) => {
                let value = radix.lookup(rows, ip);
                (value >> 8, value as u8)
            }
            Index::Wide4(rows, radix) => {
                let i = radix.find(ip.high(), rows, |row| row.0 <= ip);
                (rows[i].1, rows[i].2)
            }
            Index::Tree4(tree) => tree.find(&self.regions.data[self.regions.offset..], ip),
            _ => return Err(CzdbError::InvalidIpType),
        };
        self.regions.get(ptr, len)
    }

    /// Numeric IPv6 in the same order as u128::from(Ipv6Addr).
    #[inline]
    pub fn search_u128(&self, ip: u128) -> Result<&str, CzdbError> {
        let (ptr, len) = match &self.index {
            Index::Packed6(keys, vals, radix) => {
                let i = radix.find(ip.high(), keys, |&key| key <= ip);
                let value = vals[i];
                (value >> 8, value as u8)
            }
            Index::Wide6(rows, radix) => {
                let i = radix.find(ip.high(), rows, |row| row.0 <= ip);
                (rows[i].1, rows[i].2)
            }
            Index::Tree6(tree) => tree.find(&self.regions.data[self.regions.offset..], ip),
            _ => return Err(CzdbError::InvalidIpType),
        };
        self.regions.get(ptr, len)
    }
}
