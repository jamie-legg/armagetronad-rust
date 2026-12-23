//! Text fields: a port of rFont.cpp and rTextField. Every letter fills a cell of the same width.
use crate::render::*;

pub const CW: f32 = 16.0 / 640.0;
pub const CH: f32 = 32.0 / 480.0;

/// Reads `0xrrggbb` (small letters only, as the original's strict check) or `0xRESETT`; None when it is not a colour.
pub fn code(c: &[char]) -> Option<Option<[f32; 3]>> {
    if c.len() < 8 || c[0] != '0' || c[1] != 'x' { return None }
    if c[2..8] == ['R', 'E', 'S', 'E', 'T', 'T'] { return Some(None) }
    let mut n = 0;
    for x in &c[2..8] { if x.is_ascii_uppercase() { return None } n = n * 16 + x.to_digit(16)? }
    Some(Some([(n >> 16 & 255) as f32 / 255.0, (n >> 8 & 255) as f32 / 255.0, (n & 255) as f32 / 255.0]))
}
/// The text without its colour codes.
pub fn plain(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let (mut i, mut o) = (0, String::new());
    while i < c.len() { if code(&c[i..]).is_some() { i += 8 } else { o.push(c[i]); i += 1 } }
    o
}
pub fn len(s: &str) -> usize { plain(s).chars().count() }
pub fn hex(c: [f32; 3]) -> String { let k = c.map(|x| (x.clamp(0.0, 1.0) * 255.0) as u32); format!("0x{:02x}{:02x}{:02x}", k[0], k[1], k[2]) }
/// A name in its player's colour.
pub fn tinted(name: &str, c: [f32; 3]) -> String { format!("{}{}0xRESETT", hex(c), name) }

pub fn aspect_w(size: (i32, i32)) -> f32 { (4.0 / 3.0 * size.1 as f32 / size.0 as f32).min(1.0) }
/// Moves a place to the middle of a screen dot.
pub fn pixelize(x: f32, n: i32) -> f32 { 2.0 * ((0.5 * x * n as f32) as i32 as f32 + 0.5) / n as f32 }

#[derive(Clone, Copy, PartialEq)]
pub enum Codes { Use, Show, Ignore }

pub struct Field {
    pub left: f32, pub top: f32, pub cw: f32, pub ch: f32, pub width: i32, pub indent: i32,
    pub base: [f32; 3], pub alpha: f32, col: [f32; 3], small: bool, x: i32, pub line: i32,
    pub cursor: Option<(u8, usize)>,
}
impl Field {
    pub fn new(size: (i32, i32), left: f32, top: f32, cw: f32, ch: f32) -> Field {
        let (w, h) = (size.0 as f32, size.1 as f32);
        let mut f = Field { left, top, cw, ch, width: 0, indent: 0, base: [1.0; 3], alpha: 1.0, col: [1.0; 3], small: cw * w < 20.0 || ch * h < 40.0, x: 0, line: 0, cursor: None };
        if cw * w <= 10.0001 { f.cw = 10.0 / w; f.left = pixelize(left, size.0) }
        if ch * h <= 16.0001 { f.ch = 16.0 / h; f.top = pixelize(top, size.1) }
        f.width = ((1.0 - left) / f.cw) as i32;
        f
    }
    pub fn color(mut self, c: [f32; 3], a: f32) -> Field { self.base = c; self.col = c; self.alpha = a; self }
    pub fn bottom(&self) -> f32 { self.top - self.line as f32 * self.ch }
}

impl Renderer {
    fn glyph(&mut self, c: u8, l: f32, t: f32, w: f32, h: f32, small: bool, col: C4) {
        let (n, tw, th, px, tex) = if small { ((c as i32 - 32) & 255, 5.0 / 128.0, 9.0 / 128.0, 0.5 / 128.0, T::FontS) }
            else if c < 128 { (c as i32, 1.0 / 16.0, 1.0 / 8.0, 0.5 / 256.0, T::Font) } else { (c as i32 - 128, 1.0 / 16.0, 1.0 / 8.0, 0.5 / 256.0, T::FontX) };
        let (x, y) = ((n % 16) as f32, (n / 16) as f32);
        let (u0, u1, v0, v1) = (x * tw + px, (x + 1.0) * tw - px, y * th + px, (y + 1.0) * th - px);
        self.flat(tex);
        self.quad([[l, t - h, 0.0, u0, v1], [l + w, t - h, 0.0, u1, v1], [l + w, t, 0.0, u1, v0], [l, t, 0.0, u0, v0]], col);
    }
    /// Writes into a field: line breaks, word wrap, indent, colours and the cursor work as in the original.
    pub fn write(&mut self, f: &mut Field, s: &str, codes: Codes) {
        let c: Vec<char> = s.chars().collect();
        let mut i = 0;
        let mut mark = None;
        loop {
            if f.cursor.is_some_and(|k| k.1 == i) { mark = Some((f.left + f.x as f32 * f.cw, f.top - f.line as f32 * f.ch)) }
            let Some(&k) = c.get(i) else { break };
            if k == '\n' { f.line += 1; f.x = 0; i += 1; continue }
            if k == ' ' || k == '\t' {
                let (mut j, mut n) = (i + 1, 0);
                while j < c.len() && !" \t\n".contains(c[j]) { if codes != Codes::Ignore && c[j] == '0' && c.get(j + 1) == Some(&'x') && c.len() - j >= 8 { j += 8 } else { j += 1; n += 1 } }
                if n + f.x + 1 >= f.width { f.line += 1; f.x = f.indent; i += 1; continue }
            }
            if f.x >= f.width { f.line += 1; f.x = 0 }
            if codes != Codes::Ignore {
                if let Some(q) = code(&c[i..]) {
                    if codes == Codes::Show { for q in &c[i..i + 8] { self.put(f, *q); } }
                    f.col = q.unwrap_or(f.base);
                    if codes == Codes::Show { if let Some(k) = f.cursor { if k.1 > i && k.1 < i + 8 { mark = Some((f.left + (f.x - 8 + (k.1 - i) as i32) as f32 * f.cw, f.top - f.line as f32 * f.ch)) } } }
                    i += 8;
                    continue;
                }
            }
            self.put(f, k);
            i += 1;
        }
        if let (Some((x, y)), Some((k, _))) = (mark, f.cursor) {
            self.flat(T::None);
            let c = if k == 2 { [1.0, 1.0, 1.0, 0.5] } else { [1.0, 1.0, 0.0, 1.0] };
            self.line([x, y, 0.0], [x, y - f.ch, 0.0], c, c, false);
        }
    }
    fn put(&mut self, f: &mut Field, k: char) {
        let c = if (k as u32) < 256 { k as u8 } else { b'?' };
        let (l, t) = (f.left + f.x as f32 * f.cw, f.top - f.line as f32 * f.ch);
        f.x += 1;
        if c == 32 { return }
        let q = f.col;
        // dark letters stand on a white copy of themselves
        if (q[0] < 0.5 && q[1] < 0.5 && q[2] < 0.5) || q[0] + q[1] + q[2] < 0.7 { self.glyph(c, l + 0.0025, t - 0.0025, f.cw, f.ch, f.small, [1.0, 1.0, 1.0, f.alpha]) }
        self.glyph(c, l, t, f.cw, f.ch, f.small, [q[0], q[1], q[2], f.alpha]);
    }
    /// Letters as they are, without colour codes: from the left, `h` high and half as wide.
    pub fn letters(&mut self, x: f32, top: f32, w: f32, h: f32, s: &str, c: C4) {
        let small = w * (self.size.0 as f32) < 20.0 || h * (self.size.1 as f32) < 40.0;
        for (i, k) in s.chars().enumerate() { if k != ' ' { self.glyph(if (k as u32) < 256 { k as u8 } else { b'?' }, x + i as f32 * w, top, w, h, small, c) } }
    }
    /// One line around `x`: -1 starts there, 0 centres, 1 ends there. It shrinks when it does not fit.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, x: f32, y: f32, mut w: f32, mut h: f32, s: &str, center: i32, c: C4, cursor: Option<(u8, usize)>, codes: Codes) {
        let n = if codes == Codes::Use { len(s) } else { s.chars().count() } as f32;
        let room = match center { -1 => 0.9 - x, 0 => 1.9, _ => x + 0.9 };
        let top = y + h * 0.5;
        if n * w > room { h *= room / (n * w); w = room / n }
        let mut f = Field::new(self.size, x - (center + 1) as f32 * n * 0.5 * w, y + h * 0.5, w, h).color([c[0], c[1], c[2]], c[3]);
        f.width = if center == -1 { ((0.95 - x) / f.cw) as i32 } else { 10000 };
        if (f.width as f32) < n { f.top = top }
        f.indent = 5; f.cursor = cursor;
        self.write(&mut f, s, codes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn colour_codes() {
        assert_eq!(plain("0xff0000a0xRESETTb0xZZ0xFF0000"), "ab0xZZ0xFF0000");
        assert_eq!(len("0x00ff00hi there"), 8);
        assert_eq!(hex([1.0, 0.5, 0.0]), "0xff7f00");
        assert_eq!(code(&"0xRESETT".chars().collect::<Vec<_>>()), Some(None));
    }
}
