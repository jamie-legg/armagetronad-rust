//! The 0.2.x wire format: everything is a list of 16 bit words.
use crate::math::*;

pub struct Rd<'a> { pub d: &'a [u16], pub i: usize, pub bad: bool }
impl<'a> Rd<'a> {
    pub fn new(d: &'a [u16]) -> Rd<'a> { Rd { d, i: 0, bad: false } }
    pub fn end(&self) -> bool { self.i >= self.d.len() }
    pub fn u(&mut self) -> u16 {
        match self.d.get(self.i) { Some(x) => { self.i += 1; *x } None => { self.bad = true; 0 } }
    }
    pub fn int(&mut self) -> i32 { let a = self.u() as i32; let b = self.u() as i16 as i32; (b << 16).wrapping_add(a) }
    pub fn real(&mut self) -> f64 {
        let t = self.u() as u32 | (self.u() as u32) << 16;
        let m = (t & 0x1ff_ffff) as f64 / (1u32 << 25) as f64;
        let v = m * 2f64.powi((t >> 26) as i32);
        if t & 0x200_0000 != 0 { -v } else { v }
    }
    pub fn coord(&mut self) -> V2 { let x = self.real(); v2(x, self.real()) }
    pub fn str(&mut self) -> String {
        let n = self.u() as usize;
        let mut b = Vec::with_capacity(n.min(2048));
        for i in 0..n {
            if i % 2 == 1 { continue }
            let w = self.u();
            if self.bad { break }
            let lo = w as u8 as i8;
            b.push(lo as u8);
            if i + 1 < n { b.push(((w as i16).wrapping_sub(lo as i16) >> 8) as u8) }
        }
        while b.last() == Some(&0) { b.pop(); }
        b.iter().filter(|c| **c >= 32 || **c == b'\n').map(|c| *c as char).collect() // Latin-1
    }
}

pub fn put_int(o: &mut Vec<u16>, v: i32) { o.push(v as u16); o.push((v >> 16) as u16) }
pub fn put_real(o: &mut Vec<u16>, v: f64) {
    let (mut y, neg, mut e) = (v.abs(), v < 0.0, 0u32);
    if !y.is_finite() { y = 0.0 }
    while y >= 64.0 && e < 57 { y /= 64.0; e += 6 }
    while y >= 1.0 && e < 63 { y /= 2.0; e += 1 }
    let m = ((y * (1u32 << 25) as f64) as u32).min(0x1ff_ffff);
    let t = m | (neg as u32) << 25 | e << 26;
    o.push(t as u16); o.push((t >> 16) as u16)
}
pub fn put_coord(o: &mut Vec<u16>, v: V2) { put_real(o, v.x); put_real(o, v.y) }
pub fn put_str(o: &mut Vec<u16>, s: &str) {
    if s.is_empty() { o.push(0); return }
    let mut b: Vec<u8> = s.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect();
    b.push(0);
    o.push(b.len() as u16);
    for p in b.chunks(2) {
        let lo = p[0] as i8 as i16;
        let hi = p.get(1).map_or(0, |c| *c as i8 as i16);
        o.push(lo.wrapping_add(hi << 8) as u16)
    }
}
/// Splits a packet into (descriptor, id, data) and the sender's number.
pub fn split(b: &[u8]) -> (Vec<(u16, u16, Vec<u16>)>, u16) {
    let w: Vec<u16> = b.chunks_exact(2).map(|p| u16::from_be_bytes([p[0], p[1]])).collect();
    let (mut i, mut v) = (0, vec![]);
    while i + 3 < w.len() {
        let n = w[i + 2] as usize;
        if i + 3 + n >= w.len() { break }
        v.push((w[i], w[i + 1], w[i + 3..i + 3 + n].to_vec()));
        i += 3 + n;
    }
    (v, w.last().copied().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reals() {
        for v in [0.0, 1.0, -1.0, 0.5, 30.0, -250.125, 1e6, 0.0123, 99999.5, 64.0, -63.99] {
            let mut o = vec![]; put_real(&mut o, v);
            let r = Rd::new(&o).real(); assert!((r - v).abs() <= v.abs() * 1e-7 + 1e-7, "{v} {r}");
        }
        for v in [f64::NAN, f64::INFINITY, 1e300] { let mut o = vec![]; put_real(&mut o, v); assert!(Rd::new(&o).real().is_finite()); }
    }
    #[test] fn strings_and_ints() {
        for s in ["", "a", "ab", "syn", "h\u{e9}llo \u{ff}", "0xff0000red"] { let mut o = vec![]; put_str(&mut o, s); assert_eq!(Rd::new(&o).str(), s); }
        for v in [0, 1, -1, 65536, -65537, i32::MAX, i32::MIN] { let mut o = vec![]; put_int(&mut o, v); assert_eq!(Rd::new(&o).int(), v); }
    }
    #[test] fn hostile_packets_do_not_panic() {
        let mut r = Rng(12345);
        for _ in 0..20000 {
            let b: Vec<u8> = (0..r.u() % 80).map(|_| r.u() as u8).collect();
            for (_, _, d) in split(&b).0 { let mut q = Rd::new(&d); q.str(); q.real(); q.int(); }
        }
        let mut q = Rd::new(&[65535, 1]); q.str(); assert!(q.bad);
    }
}
