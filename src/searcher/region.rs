//! The public format stores an integer followed by an optional MessagePack string.
//! Commercial databases also use the integer to reference a row of geo columns.
use super::{le32, CzdbError, InvalidFormat};
use crate::decrypt::decrypt_xor;
use std::{collections::HashMap, ops::Range, sync::OnceLock};

pub(super) struct Geo {
    columns: u32,
    bytes: Vec<u8>,
}

impl Geo {
    pub fn load(tail: &[u8], key: &str) -> Result<Option<Self>, CzdbError> {
        if tail.is_empty() {
            return Ok(None);
        }
        let columns = le32(tail.get(..4).ok_or(InvalidFormat)?);
        if columns == 0 {
            return Ok(None);
        }
        let len = le32(tail.get(4..8).ok_or(InvalidFormat)?) as usize;
        let mut bytes = tail[8..].get(..len).ok_or(InvalidFormat)?.to_vec();
        decrypt_xor(key, &mut bytes)?;
        Ok(Some(Self { columns, bytes }))
    }

    fn append(&self, mix: u32, suffix: &[u8], out: &mut String) -> Result<(), CzdbError> {
        let ptr = (mix & 0xff_ffff) as usize;
        let len = (mix >> 24) as usize;
        let mut row = self.bytes.get(ptr..ptr + len).ok_or(InvalidFormat)?;
        let count = match byte(&mut row)? {
            t @ 0x90..=0x9f => (t & 15) as u32,
            0xdc => number(&mut row, 2)?,
            0xdd => number(&mut row, 4)?,
            _ => return Err(InvalidFormat),
        };
        let mut first = true;
        for i in 0..count {
            let field = string(&mut row)?;
            if i < 31 && self.columns & (2 << i) != 0 {
                if !first {
                    out.push('\t');
                }
                out.push_str(&String::from_utf8_lossy(field));
                first = false;
            }
        }
        out.push_str(&String::from_utf8_lossy(suffix));
        Ok(())
    }
}

#[inline]
fn byte(input: &mut &[u8]) -> Result<u8, CzdbError> {
    let (&b, rest) = input.split_first().ok_or(InvalidFormat)?;
    *input = rest;
    Ok(b)
}

fn number(input: &mut &[u8], size: usize) -> Result<u32, CzdbError> {
    // Only the low 32 bits of the geo reference are used, even for uint64.
    let (bytes, rest) = input.split_at_checked(size).ok_or(InvalidFormat)?;
    *input = rest;
    Ok(bytes.iter().fold(0u32, |n, &b| (n << 8) | b as u32))
}

#[inline]
fn string<'a>(input: &mut &'a [u8]) -> Result<&'a [u8], CzdbError> {
    let len = match byte(input)? {
        t @ 0xa0..=0xbf => (t & 31) as usize,
        0xd9 => byte(input)? as usize,
        0xda => number(input, 2)? as usize,
        0xdb => number(input, 4)? as usize,
        _ => return Err(InvalidFormat),
    };
    let (text, rest) = input.split_at_checked(len).ok_or(InvalidFormat)?;
    *input = rest;
    Ok(text)
}

#[inline]
fn fields(mut bytes: &[u8]) -> Result<(u32, &[u8]), CzdbError> {
    let mix = match byte(&mut bytes)? {
        t @ 0..=127 => t as u32,
        0xcc => byte(&mut bytes)? as u32,
        0xcd => number(&mut bytes, 2)?,
        0xce | 0xd2 => number(&mut bytes, 4)?,
        0xcf | 0xd3 => number(&mut bytes, 8)?,
        0xd0 => byte(&mut bytes)? as i8 as u32,
        0xd1 => number(&mut bytes, 2)? as i16 as u32,
        t @ 0xe0..=0xff => t as i8 as u32,
        _ => return Err(InvalidFormat),
    };
    let text = if bytes.is_empty() {
        &[]
    } else {
        string(&mut bytes)?
    };
    Ok((mix, text))
}

/// A temporary bitmap binds the UTF-8 proof to actual row starts. A successful
/// sequential scan alone cannot validate arbitrary pointers into a payload.
struct ValidRows {
    first: usize,
    starts: Vec<u64>,
}

impl ValidRows {
    pub fn scan(data: &[u8], first: usize) -> Option<Self> {
        let mut bytes = data.get(first..)?;
        let mut starts = vec![0; bytes.len().div_ceil(64)];
        while !bytes.is_empty() {
            let pos = data.len() - bytes.len() - first;
            if byte(&mut bytes).ok()? != 0 {
                return None;
            }
            let text = string(&mut bytes).ok()?;
            std::str::from_utf8(text).ok()?;
            starts[pos / 64] |= 1 << (pos % 64);
        }
        Some(Self { first, starts })
    }

    pub fn contains(&self, data: &[u8], ptr: usize, len: u8) -> bool {
        let Some(pos) = ptr.checked_sub(self.first) else {
            return false;
        };
        if self
            .starts
            .get(pos / 64)
            .is_none_or(|bits| bits & (1 << (pos % 64)) == 0)
        {
            return false;
        }
        // Only canonical zero + fixstr/str8 records can infer the payload
        // offset from the index length alone. Other encodings use decode().
        match len {
            2..=33 => data[ptr + 1] == 0xa0 + (len - 2),
            35..=255 => data[ptr + 1] == 0xd9 && data[ptr + 2] == len - 3,
            _ => false,
        }
    }
}

// Only strings that cannot be borrowed from the file need new storage.
// Deduplicate by source row so repeated IP ranges share the same region.
#[derive(Default)]
struct Pool {
    text: String,
    spans: HashMap<(u32, u8), Range<usize>>,
}

impl Pool {
    fn get(&self, key: (u32, u8)) -> Result<&str, CzdbError> {
        let span = self.spans.get(&key).ok_or(InvalidFormat)?;
        Ok(&self.text[span.clone()])
    }

    fn build(data: &[u8], raw: &[u8], step: usize, geo: Option<&Geo>) -> Self {
        let mut pool = Self::default();
        for row in raw.chunks_exact(step) {
            let ptr = le32(&row[step - 5..]);
            let len = row[step - 1];
            if ptr == 0 || pool.spans.contains_key(&(ptr, len)) {
                continue;
            }
            let Some(bytes) = data.get(ptr as usize..).and_then(|s| s.get(..len as usize)) else {
                continue;
            };
            let Ok((mix, text)) = fields(bytes) else {
                continue;
            };
            let start = pool.text.len();
            if let Some(map) = geo.filter(|_| mix != 0) {
                if map.append(mix, text, &mut pool.text).is_err() {
                    pool.text.truncate(start);
                    continue;
                }
            } else if std::str::from_utf8(text).is_err() {
                pool.text.push_str(&String::from_utf8_lossy(text));
            } else {
                continue;
            }
            pool.spans.insert((ptr, len), start..pool.text.len());
        }
        pool.text.shrink_to_fit();
        pool
    }
}

pub(super) struct Regions {
    pub data: Vec<u8>,
    pub offset: usize,
    pub limit: usize,
    validated: bool,
    end: usize,
    step: usize,
    has_geo: bool,
    pool: OnceLock<Pool>,
}

impl Regions {
    pub fn new(
        data: Vec<u8>,
        offset: usize,
        limit: usize,
        end: usize,
        step: usize,
        geo: Option<&Geo>,
    ) -> Self {
        let regions = Self {
            data,
            offset,
            limit,
            end,
            step,
            validated: false,
            has_geo: geo.is_some(),
            pool: OnceLock::new(),
        };
        if geo.is_some() {
            regions.prepare_pool(geo);
        }
        regions
    }

    fn prepare_pool(&self, geo: Option<&Geo>) -> &Pool {
        self.pool.get_or_init(|| {
            let db = &self.data[self.offset..];
            Pool::build(&db[..self.limit], &db[self.limit..self.end], self.step, geo)
        })
    }

    // Called before discarding the raw index. BTree retains that index, so
    // public files need no full scan unless malformed UTF-8 is encountered.
    pub fn prepare_memory(&mut self, min: usize) {
        if self.has_geo {
            return;
        }
        let db = &self.data[self.offset..];
        if let Some(valid) = ValidRows::scan(&db[..self.limit], min) {
            self.validated = db[self.limit..self.end].chunks_exact(self.step).all(|row| {
                let ptr = le32(&row[self.step - 5..]) as usize;
                ptr == 0 || valid.contains(db, ptr, row[self.step - 1])
            });
        }
        if !self.validated {
            self.prepare_pool(None);
        }
    }

    pub fn heap_bytes(&self) -> usize {
        self.data.capacity()
            + self.pool.get().map_or(0, |pool| {
                pool.text.capacity()
                    + pool.spans.capacity() * std::mem::size_of::<((u32, u8), Range<usize>)>()
            })
    }

    #[inline(always)]
    pub fn get(&self, ptr: u32, len: u8) -> Result<&str, CzdbError> {
        if ptr == 0 {
            return Ok("Unknown");
        }
        if self.validated {
            let start = self.offset + ptr as usize;
            let header = 2 + usize::from(len > 33);
            let text = &self.data[start + header..start + len as usize];
            // SAFETY: Every nonzero Memory pointer and length passed
            // ValidRows::contains. This is exactly the payload checked by
            // from_utf8 in scan(), retained unchanged after truncation.
            return Ok(unsafe { std::str::from_utf8_unchecked(text) });
        }
        self.decode(ptr, len)
    }

    fn decode(&self, ptr: u32, len: u8) -> Result<&str, CzdbError> {
        let bytes = self.data[self.offset..self.offset + self.limit]
            .get(ptr as usize..)
            .and_then(|s| s.get(..len as usize))
            .ok_or(InvalidFormat)?;
        let (mix, text) = fields(bytes)?;
        if self.has_geo && mix != 0 {
            return self.pool.get().ok_or(InvalidFormat)?.get((ptr, len));
        }
        match std::str::from_utf8(text) {
            Ok(s) => Ok(s),
            Err(_) => self.prepare_pool(None).get((ptr, len)),
        }
    }
}
