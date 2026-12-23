use std::ops::*;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V2 { pub x: f64, pub y: f64 }
pub const fn v2(x: f64, y: f64) -> V2 { V2 { x, y } }
impl Add for V2 { type Output = V2; fn add(self, o: V2) -> V2 { v2(self.x + o.x, self.y + o.y) } }
impl Sub for V2 { type Output = V2; fn sub(self, o: V2) -> V2 { v2(self.x - o.x, self.y - o.y) } }
impl Mul<f64> for V2 { type Output = V2; fn mul(self, k: f64) -> V2 { v2(self.x * k, self.y * k) } }
impl AddAssign for V2 { fn add_assign(&mut self, o: V2) { *self = *self + o } }
impl V2 {
    pub fn dot(self, o: V2) -> f64 { self.x * o.x + self.y * o.y }
    pub fn cross(self, o: V2) -> f64 { self.x * o.y - self.y * o.x }
    pub fn len(self) -> f64 { self.dot(self).sqrt() }
    pub fn norm(self) -> V2 { let l = self.len(); if l > 1e-12 { self * (1.0 / l) } else { v2(1.0, 0.0) } }
    /// complex multiplication: rotates and scales
    pub fn turn(self, o: V2) -> V2 { v2(self.x * o.x - self.y * o.y, self.x * o.y + self.y * o.x) }
}
/// `x` held between two bounds that came from a server. Unlike `clamp` it cannot panic: bad bounds give a bad number, not a crash.
pub fn hold(x: f64, lo: f64, hi: f64) -> f64 { x.min(hi).max(lo) }
/// Small xorshift generator; nothing here needs to be unpredictable.
pub struct Rng(pub u64);
impl Rng {
    pub fn new() -> Rng {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        Rng(t | 1)
    }
    pub fn u(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    pub fn f(&mut self) -> f64 { (self.u() >> 11) as f64 / (1u64 << 53) as f64 }
    pub fn r(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.f() }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn bad_bounds_do_not_crash() {
        assert_eq!([hold(5.0, 0.0, 3.0), hold(-1.0, 0.0, 3.0), hold(2.0, 0.0, 3.0), hold(2.0, 0.0, -3.0)], [3.0, 0.0, 2.0, 0.0]);
        for (x, lo, hi) in [(1.0, f64::NAN, 2.0), (1.0, 0.0, f64::NAN), (f64::NAN, 0.0, 1.0), (1.0, f64::INFINITY, f64::NEG_INFINITY)] { hold(x, lo, hi); }
    }
}
