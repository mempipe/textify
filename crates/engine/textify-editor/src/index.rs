//! Sparse coordinate leaves for syntax-backed documents. A mark stores
//! a 12-bit leaf offset and a character class. No source characters are kept.
//! Ordinary ASCII runs need no marks, including punctuation and spaces.
use super::*;
const LIMIT: usize = 4096;
const MASK: u16 = 4095;
const LF: u16 = 0;
const TWO: u16 = 1 << 12;
const THREE: u16 = 2 << 12;
const HIGH: u16 = 3 << 12;
const LOW: u16 = 4 << 12;
fn pos(m: u16) -> usize {
    (m & MASK) as usize
}
fn kind(m: u16) -> u16 {
    m & !MASK
}
fn push_marks(v: &mut Vec<u16>, s: &[u16], start: usize) {
    for (i, &c) in s.iter().enumerate() {
        let tag = match c {
            10 => LF,
            0..128 => continue,
            128..2048 => TWO,
            0xd800..0xdc00 => HIGH,
            0xdc00..0xe000 => LOW,
            _ => THREE,
        };
        v.push(tag | (start + i) as u16);
    }
}
pub(super) fn summary(v: &[u16], n: usize) -> Size {
    let mut size = Size {
        units: n,
        bytes: n,
        ..Size::default()
    };
    let mut after_high = None;
    for &m in v {
        let p = pos(m);
        if p >= n {
            break;
        }
        match kind(m) {
            LF => size.lf += 1,
            TWO => size.bytes += 1,
            LOW => {
                if after_high != Some(p) {
                    size.bytes += 2
                }
                if p == 0 {
                    size.first = 0xdc00
                }
            }
            HIGH => {
                size.bytes += 2;
                after_high = Some(p + 1);
                if p + 1 == n {
                    size.last = 0xd800
                }
            }
            _ => size.bytes += 2,
        }
    }
    size
}
fn node(v: Vec<u16>, n: usize) -> Tree {
    debug_assert!(n > 0 && n <= LIMIT);
    // A run of LF-only marks is already a sorted line table.
    let size = if v.iter().fold(0, |bits, &m| bits | m) <= MASK {
        Size {
            units: n,
            bytes: n,
            lf: v.len(),
            ..Size::default()
        }
    } else {
        summary(&v, n)
    };
    Arc::new(Node {
        size,
        height: 1,
        data: Data::Index(v.into_boxed_slice()),
    })
}
pub(super) fn bulk(s: &[u16]) -> Root {
    if s.is_empty() {
        return None;
    }
    if s.len() <= LIMIT - 128 {
        // Count first to avoid repeatedly resizing small sparse arrays. The
        // ASCII reduction and the newline count vectorize on native targets.
        if s.iter().fold(0, |bits, &c| bits | c) < 128 {
            let lines = s.iter().map(|&c| usize::from(c == 10)).sum();
            let mut v = Vec::with_capacity(lines);
            if lines != 0 {
                for (i, &c) in s.iter().enumerate() {
                    if c == 10 {
                        v.push(i as u16)
                    }
                }
            }
            return Some(node(v, s.len()));
        }
        let mut v = Vec::new();
        push_marks(&mut v, s, 0);
        if v.len() <= 160 || s.len() < 512 {
            return Some(node(v, s.len()));
        }
        // Keep edit work bounded in Unicode-heavy text.
        let n = s.len() / 2;
        let i = v.partition_point(|&m| pos(m) < n);
        return Some(pair(
            part(&v[..i], 0, n).unwrap(),
            part(&v[i..], n, s.len()).unwrap(),
        ));
    }
    let m = s.len() / 2;
    join(bulk(&s[..m]), bulk(&s[m..]))
}
fn shift(dest: &mut Vec<u16>, v: &[u16], base: usize, to: usize) {
    // Offsets stay within the low 12 bits by construction.
    let delta = (to as u16).wrapping_sub(base as u16);
    dest.extend(v.iter().map(|&m| m.wrapping_add(delta)))
}
pub(super) fn combine(a: &[u16], b: &[u16], split: usize, n: usize) -> Tree {
    let mut v = Vec::with_capacity(a.len() + b.len());
    v.extend_from_slice(a);
    shift(&mut v, b, 0, split);
    node(v, n)
}
fn part(v: &[u16], from: usize, to: usize) -> Root {
    if from == to {
        return None;
    }
    let mut next = Vec::with_capacity(v.len());
    shift(&mut next, v, from, 0);
    Some(node(next, to - from))
}
pub(super) fn splice(t: &Tree, r: Range<usize>, s: &[u16]) -> Root {
    if r.len() == t.size.units {
        return bulk(s);
    }
    if let Data::Pair(a, b) = &t.data {
        let n = a.size.units;
        if r.end <= n {
            return join(splice(a, r, s), Some(b.clone()));
        }
        if r.start >= n {
            return join(Some(a.clone()), splice(b, r.start - n..r.end - n, s));
        }
        return join(splice(a, r.start..n, s), splice(b, 0..r.end - n, &[]));
    }
    let Data::Index(v) = &t.data else {
        unreachable!()
    };
    let before = &v[..v.partition_point(|&m| pos(m) < r.start)];
    let after = &v[v.partition_point(|&m| pos(m) < r.end)..];
    let n = t.size.units - r.len() + s.len();
    if n > LIMIT {
        return join(
            join(part(before, 0, r.start), bulk(s)),
            part(after, r.end, t.size.units),
        );
    }
    let mut next = Vec::with_capacity(before.len() + after.len());
    next.extend_from_slice(before);
    push_marks(&mut next, s, r.start);
    shift(&mut next, after, r.end, r.start + s.len());
    Some(node(next, n))
}
pub(super) fn newline(v: &[u16], n: usize) -> Option<usize> {
    v.iter()
        .copied()
        .filter(|&m| kind(m) == LF)
        .nth(n - 1)
        .map(pos)
}
pub(super) fn byte_to_offset(prefix: Size, v: &[u16], byte: usize) -> Option<usize> {
    let mut value = prefix.bytes;
    let mut offset = 0;
    let mut after_high = hi(prefix.last).then_some(0);
    for &m in v {
        let p = pos(m);
        value += p - offset;
        let pair = kind(m) == LOW && after_high == Some(p);
        if byte <= value {
            if pair && byte == value {
                return None;
            }
            return Some(prefix.units + p - (value - byte));
        }
        value += match kind(m) {
            LF => 1,
            TWO => 2,
            LOW if pair => 1,
            _ => 3,
        };
        if byte < value {
            return None;
        }
        after_high = (kind(m) == HIGH).then_some(p + 1);
        offset = p + 1;
    }
    Some(prefix.units + offset + (byte - value))
}
