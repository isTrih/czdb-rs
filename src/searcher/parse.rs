use std::net::Ipv6Addr;

#[inline(always)]
fn octet(input: &mut &[u8]) -> Option<u32> {
    let (&first, rest) = input.split_first()?;
    let d = first.wrapping_sub(b'0');
    if d > 9 {
        return None;
    }
    let mut value = d as u32;
    *input = rest;
    if let Some((&b, rest)) = input.split_first() {
        let digit = b.wrapping_sub(b'0');
        if digit < 10 {
            if d == 0 {
                return None;
            }
            value = value * 10 + digit as u32;
            *input = rest;
            if let Some((&b, rest)) = input.split_first() {
                let digit = b.wrapping_sub(b'0');
                if digit < 10 {
                    value = value * 10 + digit as u32;
                    if value > 255 {
                        return None;
                    }
                    *input = rest;
                }
            }
        }
    }
    Some(value)
}

#[inline]
pub fn v4(s: &str) -> Option<u32> {
    let mut input = s.as_bytes();
    if !(7..=15).contains(&input.len()) {
        return None;
    }
    let a = octet(&mut input)?;
    input = input.strip_prefix(b".")?;
    let b = octet(&mut input)?;
    input = input.strip_prefix(b".")?;
    let c = octet(&mut input)?;
    input = input.strip_prefix(b".")?;
    let d = octet(&mut input)?;
    input
        .is_empty()
        .then_some((a << 24) | (b << 16) | (c << 8) | d)
}

const HEX: [u8; 256] = {
    let mut table = [255; 256];
    let mut d = 0;
    while d < 10 {
        table[b'0' as usize + d] = d as u8;
        d += 1;
    }
    d = 0;
    while d < 6 {
        table[b'a' as usize + d] = 10 + d as u8;
        table[b'A' as usize + d] = 10 + d as u8;
        d += 1;
    }
    table
};

#[inline]
pub fn v6(s: &str) -> Option<u128> {
    let bytes = s.as_bytes();
    if !(2..=45).contains(&bytes.len()) {
        return None;
    }
    let mut i = 0;
    let mut groups = 0;
    let mut prefix = None;
    let mut value = 0u128;
    if bytes.starts_with(b"::") {
        prefix = Some(0);
        i = 2;
    }
    while i < bytes.len() {
        if groups == 8 {
            return None;
        }
        let start = i;
        let mut group = 0u16;
        while i < bytes.len() {
            let d = HEX[bytes[i] as usize];
            if d == 255 {
                break;
            }
            group = (group << 4) | d as u16;
            i += 1;
        }
        if !(1..=4).contains(&(i - start)) {
            return None;
        }
        value = (value << 16) | group as u128;
        groups += 1;
        if i == bytes.len() {
            break;
        }
        if bytes[i] == b'.' {
            return s.parse::<Ipv6Addr>().ok().map(u128::from);
        }
        if bytes[i] != b':' || i + 1 == bytes.len() {
            return None;
        }
        i += 1;
        if bytes[i] == b':' {
            if prefix.is_some() || groups == 8 {
                return None;
            }
            let high = value << (16 * (8 - groups));
            if i + 1 == bytes.len() {
                return Some(high);
            }
            prefix = Some(high);
            value = 0;
            i += 1;
        }
    }
    match prefix {
        Some(high) if groups < 8 => Some(high | value),
        None if groups == 8 => Some(value),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn check(s: &str) {
        assert_eq!(v4(s), s.parse::<Ipv4Addr>().ok().map(u32::from), "{s}");
        assert_eq!(v6(s), s.parse::<Ipv6Addr>().ok().map(u128::from), "{s}");
    }

    #[test]
    fn matches_std() {
        for s in [
            "",
            "::",
            "0.0.0.0",
            "::ffff:192.0.2.1",
            "::1.2.3.4",
            "::ffff:1.02.3.4",
            ":::",
            "1:::2",
            "1::2::3",
            "1:2:3:4:5:6:7:8::",
            "::1:2:3:4:5:6:7:8",
            "00000::1",
            "FFFF:abcd::0:1",
            "::ffff:0:0",
            "1:2:3:4:5:6:1.2.3.4",
            "1:2:3:4:5:6:7:8:",
            "01.1.1.1",
            "1.1.1.00",
            "1.1.1.1.",
            "+1.2.3.4",
            "1.2.3.4\0",
            " 1.2.3.4",
            "::é",
            "[::1]",
            "fe80::1%3",
        ] {
            check(s);
        }
        for n in 0..=999 {
            check(&format!("{n}.20.0.255"));
            check(&format!("0.0.0.{n:03}"));
        }
        for ip in [
            "123.200.0.3",
            "2001:db8::1234",
            "1:2:3:4:5:6:7:8",
            "::ffff:192.0.2.1",
        ] {
            for i in 0..=ip.len() {
                for c in [':', '.', '0', 'a', 'F', '9', 'g', ' '] {
                    let mut s = ip.to_string();
                    s.insert(i, c);
                    check(&s);
                }
            }
        }
    }
}
