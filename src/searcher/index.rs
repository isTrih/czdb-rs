use super::region::Regions;
use super::{le32, CzdbError, InvalidFormat};

pub(super) trait Address: Copy + Ord + Default {
    const WIDTH: usize;
    fn read(bytes: &[u8]) -> Self;
    fn next(self) -> Option<Self>;
    // Left align the significant bits used by the prefix tables.
    fn high(self) -> u64;
}

impl Address for u32 {
    const WIDTH: usize = 4;
    #[inline]
    fn read(bytes: &[u8]) -> Self {
        Self::from_be_bytes(bytes[..4].try_into().unwrap())
    }
    fn next(self) -> Option<Self> {
        self.checked_add(1)
    }
    fn high(self) -> u64 {
        (self as u64) << 32
    }
}
impl Address for u128 {
    const WIDTH: usize = 16;
    #[inline]
    fn read(bytes: &[u8]) -> Self {
        Self::from_be_bytes(bytes[..16].try_into().unwrap())
    }
    fn next(self) -> Option<Self> {
        self.checked_add(1)
    }
    fn high(self) -> u64 {
        (self >> 64) as u64
    }
}

// All windows include a predecessor <= the query. Keep the iteration count
// independent of comparisons so LLVM can use conditional moves.
#[inline(always)]
fn predecessor(mut base: usize, mut len: usize, le: impl Fn(usize) -> bool) -> usize {
    while len > 1 {
        let half = len / 2;
        let mid = base + half;
        base = std::hint::select_unpredictable(le(mid), mid, base);
        len -= half;
    }
    base
}

pub(super) struct Blocks<K> {
    keys: Vec<K>,
    ptrs: Vec<u32>,
    end: usize,
}

impl<K: Address> Blocks<K> {
    pub fn build(db: &[u8], headers: &[u8], start: usize, end: usize) -> Result<Self, CzdbError> {
        let mut keys = Vec::with_capacity(headers.len() / 20);
        let mut ptrs = Vec::with_capacity(headers.len() / 20);
        for h in headers.as_chunks::<20>().0 {
            let ptr = le32(&h[16..]);
            if ptr == 0 {
                break;
            }
            let p = ptr as usize;
            if p < start
                || p >= end
                || !(p - start).is_multiple_of(2 * K::WIDTH + 5)
                || ptrs.last().map_or(p != start, |&last| last >= ptr)
            {
                return Err(InvalidFormat);
            }
            // Public files use a zero routing bound for block zero even
            // when the first covered address is 1. Use the real start.
            let k = K::read(&db[p..]);
            if (K::read(h) != k && !(p == start && K::read(h) == K::default()))
                || keys.last().is_some_and(|&last| last > k)
            {
                return Err(InvalidFormat);
            }
            keys.push(k);
            ptrs.push(ptr);
        }
        if keys.is_empty() {
            return Err(InvalidFormat);
        }
        Ok(Self { keys, ptrs, end })
    }

    #[inline]
    pub fn find(&self, db: &[u8], ip: K) -> (u32, u8) {
        let n = self.keys.partition_point(|&k| k <= ip);
        if n == 0 {
            return (0, 0);
        }
        let start = self.ptrs[n - 1] as usize;
        let end = self.ptrs.get(n).map_or(self.end, |&p| p as usize);
        let step = 2 * K::WIDTH + 5;
        let block = &db[start..end];
        let i = predecessor(0, block.len() / step, |i| K::read(&block[i * step..]) <= ip);
        let row = &block[i * step..];
        if ip > K::read(&row[K::WIDTH..]) {
            return (0, 0);
        }
        (le32(&row[2 * K::WIDTH..]), row[step - 1])
    }
}

const CHILD: u64 = 1 << 63;
const ROOT: usize = 1 << 16;
const DENSE: u32 = 1 << 31;

// Dense /24s need no per-row comparison. Reuse the upper half of their
// first 11 entries for 11 groups of 24 bits, with an 8-bit prefix count.
// The packed region in the low 32 bits always stays in its original slot.
fn encode_dense(rows: &mut [u64]) {
    let mut masks = [0u32; 11];
    for &row in rows.iter() {
        let last = (row >> 32) as u8;
        masks[(last / 24) as usize] |= 1 << (last % 24);
    }
    let mut count = 0;
    for (row, mask) in rows.iter_mut().zip(masks) {
        let rank = (count << 24) | mask;
        *row = ((rank as u64) << 32) | (*row as u32 as u64);
        count += mask.count_ones();
    }
}

impl Radix<true> {
    fn packed_v4(rows: &mut [u64]) -> Self {
        let mut table = Self::new(rows.len(), |i| rows[i]);
        for bounds in table.bounds.as_chunks_mut::<257>().0 {
            for j in 0..256 {
                let lo = bounds[j] as usize;
                let hi = bounds[j + 1] as usize;
                if hi - lo >= 16 {
                    encode_dense(&mut rows[lo..hi]);
                    bounds[j] |= DENSE;
                }
            }
        }
        table
    }

    #[inline(always)]
    pub fn lookup(&self, rows: &[u64], ip: u32) -> u32 {
        let target = ip.high() | u32::MAX as u64;
        let (lo, hi) = self.window(target);
        let i = if lo & DENSE as usize != 0 {
            let base = lo ^ DENSE as usize;
            let last = ip as u8;
            let word = (rows[base + (last / 24) as usize] >> 32) as u32;
            let mask = (1 << (last % 24 + 1)) - 1;
            let rank = (word >> 24) + (word & mask).count_ones();
            // rank==0 selects the last record of the previous prefix.
            // At address zero the sentinel guarantees rank>=1.
            base + rank as usize - 1
        } else {
            predecessor(lo, hi - lo, |i| rows[i] <= target)
        };
        rows[i] as u32
    }
}

/// A leaf packs the inclusive lower and exclusive upper index in one word.
/// Internal nodes point to 256 consecutive descriptors in the same array.
pub(super) struct Radix<const V4: bool> {
    nodes: Vec<u64>,
    // IPv4 never needs another level after /24. Adjacent children share
    // a boundary, so each split costs 257 u32s instead of 256 u64s.
    bounds: Vec<u32>,
}

impl<const V4: bool> Radix<V4> {
    fn new(len: usize, key: impl Fn(usize) -> u64) -> Self {
        let mut table = Self {
            nodes: vec![0; ROOT],
            bounds: Vec::new(),
        };
        let mut lo = 0;
        for p in 0..ROOT {
            let mut hi = lo;
            while hi < len && (key(hi) >> 48) as usize == p {
                hi += 1;
            }
            table.nodes[p] = table.node(lo, hi, 48, 4, &key);
            lo = hi;
        }
        table.nodes.shrink_to_fit();
        table.bounds.shrink_to_fit();
        table
    }

    fn heap_bytes(&self) -> usize {
        self.nodes.capacity() * 8 + self.bounds.capacity() * 4
    }

    fn node(
        &mut self,
        mut lo: usize,
        hi: usize,
        shift: u32,
        depth: u8,
        key: &impl Fn(usize) -> u64,
    ) -> u64 {
        let threshold = if V4 { 96 } else { 256 };
        if hi - lo <= threshold || depth == 0 {
            // Retain the preceding range even for an entirely empty prefix.
            // The zero sentinel guarantees hi >= 1, including in the first leaf.
            return ((hi as u64) << 32) | lo.saturating_sub(1) as u64;
        }
        let base = if V4 {
            self.bounds.len()
        } else {
            let base = self.nodes.len();
            self.nodes.resize(base + 256, 0);
            base
        };
        for b in 0..256 {
            let mut end = lo;
            while end < hi && ((key(end) >> (shift - 8)) & 255) as usize == b {
                end += 1;
            }
            if V4 {
                self.bounds.push(lo as u32);
            } else {
                self.nodes[base + b] = self.node(lo, end, shift - 8, depth - 1, key);
            }
            lo = end;
        }
        if V4 {
            self.bounds.push(hi as u32);
        }
        CHILD | base as u64
    }

    #[inline(always)]
    fn window(&self, high: u64) -> (usize, usize) {
        let mut d = self.nodes[(high >> 48) as usize];
        let mut shift = 48;
        while d & CHILD != 0 {
            shift -= 8;
            let idx = d as u32 as usize + ((high >> shift) & 255) as usize;
            if V4 {
                let start = self.bounds[idx];
                let end = self.bounds[idx + 1] & !DENSE;
                if start & DENSE != 0 {
                    return (start as usize, end as usize);
                }
                return ((start as usize).saturating_sub(1), end as usize);
            }
            d = self.nodes[idx];
        }
        let lo = d as u32 as usize;
        (lo, (d >> 32) as usize)
    }

    #[inline(always)]
    pub fn find<T>(&self, high: u64, rows: &[T], le: impl Fn(&T) -> bool) -> usize {
        let (lo, hi) = self.window(high);
        predecessor(lo, hi - lo, |i| le(&rows[i]))
    }
}

pub(super) enum Index {
    Packed4(Vec<u64>, Radix<true>),
    Packed6(Vec<u128>, Vec<u32>, Radix<false>),
    Wide4(Vec<(u32, u32, u8)>, Radix<true>),
    Wide6(Vec<(u128, u32, u8)>, Radix<false>),
    Tree4(Blocks<u32>),
    Tree6(Blocks<u128>),
}

// Replace inclusive ends with Unknown transitions only where there is a gap.
// A later start supersedes the previous range even if the ranges overlap.
fn normalize<K: Address>(raw: &[u8], mut emit: impl FnMut(K, u32, u8)) -> Result<(), CzdbError> {
    let step = 2 * K::WIDTH + 5;
    let mut rows = raw.chunks_exact(step).peekable();
    let mut next = Some(K::default());
    let mut prev = None;
    while let Some(row) = rows.next() {
        let start = K::read(row);
        let end = K::read(&row[K::WIDTH..]);
        if end < start {
            return Err(InvalidFormat);
        }
        if let Some(r) = rows.peek() {
            let following = K::read(r);
            if following < start {
                return Err(InvalidFormat);
            }
            if following == start {
                continue;
            }
        }
        if let Some(gap) = next.filter(|&x| x < start) {
            emit(gap, 0, 0);
            prev = Some((0, 0));
        }
        let ptr = le32(&row[2 * K::WIDTH..]);
        let len = row[step - 1];
        if prev != Some((ptr, len)) {
            emit(start, ptr, len);
            prev = Some((ptr, len));
        }
        next = end.next();
    }
    if let Some(gap) = next {
        emit(gap, 0, 0);
    }
    Ok(())
}

impl Index {
    pub fn heap_bytes(&self) -> usize {
        fn bytes<T>(v: &Vec<T>) -> usize {
            v.capacity() * std::mem::size_of::<T>()
        }
        match self {
            Self::Packed4(rows, r) => bytes(rows) + r.heap_bytes(),
            Self::Packed6(keys, vals, r) => bytes(keys) + bytes(vals) + r.heap_bytes(),
            Self::Wide4(rows, r) => bytes(rows) + r.heap_bytes(),
            Self::Wide6(rows, r) => bytes(rows) + r.heap_bytes(),
            Self::Tree4(t) => bytes(&t.keys) + bytes(&t.ptrs),
            Self::Tree6(t) => bytes(&t.keys) + bytes(&t.ptrs),
        }
    }

    pub fn memory(regions: &mut Regions, end: usize, v4: bool) -> Result<Self, CzdbError> {
        let db = &regions.data[regions.offset..];
        let step = if v4 { 13 } else { 37 };
        let raw = &db[regions.limit..end];
        let count = raw.len() / step + 2;
        let mut min = regions.limit;
        let mut max = 0;
        for row in raw.chunks_exact(step) {
            let ptr = le32(&row[step - 5..]) as usize;
            if ptr == 0 {
                continue;
            }
            if ptr > regions.limit || row[step - 1] as usize > regions.limit - ptr {
                return Err(InvalidFormat);
            }
            min = min.min(ptr);
            max = max.max(ptr);
        }
        regions.prepare_memory(min);
        let raw = &regions.data[regions.offset + regions.limit..regions.offset + end];

        // Both address families use the full 32-bit pointer if any row needs it.
        let index = match (v4, max < 1 << 24) {
            (true, true) => {
                let mut rows = Vec::with_capacity(count);
                normalize::<u32>(raw, |k, p, l| {
                    rows.push(((k as u64) << 32) | ((p as u64) << 8) | l as u64)
                })?;
                rows.shrink_to_fit();
                let radix = Radix::packed_v4(&mut rows);
                Self::Packed4(rows, radix)
            }
            (false, true) => {
                let mut keys = Vec::with_capacity(count);
                let mut vals = Vec::with_capacity(count);
                normalize::<u128>(raw, |k, p, l| {
                    keys.push(k);
                    vals.push((p << 8) | l as u32);
                })?;
                keys.shrink_to_fit();
                vals.shrink_to_fit();
                let radix = Radix::new(keys.len(), |i| keys[i].high());
                Self::Packed6(keys, vals, radix)
            }
            (true, false) => {
                let mut rows = Vec::with_capacity(count);
                normalize::<u32>(raw, |k, p, l| rows.push((k, p, l)))?;
                rows.shrink_to_fit();
                let radix = Radix::new(rows.len(), |i| rows[i].0.high());
                Self::Wide4(rows, radix)
            }
            (false, false) => {
                let mut rows = Vec::with_capacity(count);
                normalize::<u128>(raw, |k, p, l| rows.push((k, p, l)))?;
                rows.shrink_to_fit();
                let radix = Radix::new(rows.len(), |i| rows[i].0.high());
                Self::Wide6(rows, radix)
            }
        };
        regions.data.truncate(regions.offset + regions.limit);
        regions.data.shrink_to_fit();
        Ok(index)
    }
}
