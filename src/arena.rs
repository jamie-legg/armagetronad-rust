//! What a plugin may say about the arena beyond its pictures: the colours of sky and ground, solid walls, shadows, the rim
//! as a line, bikes of another shape. Without a plugin nothing in here is used: scene.rs draws the original.
use crate::{math::*, plug::{json::Json, pack::color}, render::*};
use std::f32::consts::TAU;

type C3 = [f32; 3];
/// `arena.json`. An empty list or None leaves that part to the original.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Arena {
    pub sky: Vec<(f32, C3)>, pub ground: Vec<(f32, C3)>, pub sun: Option<Sun>, pub walls: Option<Walls>, pub shadow: Option<(C3, f32, f32)>, pub rim: Option<C3>,
    /// text over the arena turned dark, for a pale ground
    pub ink: bool, pub zones: Option<(f32, f32)>,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Sun { pub at: V3, pub color: C3, pub glow: f32, pub size: f32, pub ground: f32 }
/// Half the width; how bright a face turned away is; how bright the foot is; how far the top goes to white; colours as paint; how much the ground mirrors.
#[derive(Clone, PartialEq, Debug)]
pub struct Walls { pub half: f32, pub shade: f32, pub foot: f32, pub top: f32, pub paint: bool, pub mirror: f32 }
type V3 = [f32; 3];

/// Reads arena.json; every number has its bounds, and a name with a slip in it is an error.
pub fn read(b: &[u8]) -> Result<Arena, String> {
    let Some(Json::Obj(all)) = Json::parse(b) else { return Err("cannot be read".into()) };
    let num = |j: &Json, k: &str, or: f64, lo: f64, hi: f64| match j.get(k) { Json::Null => Ok(or as f32), Json::Num(n) if (lo..=hi).contains(n) => Ok(*n as f32), _ => Err(format!("{k} is a number from {lo} to {hi}")) };
    let hue = |j: &Json, k: &str, or: &str| match j.get(k) { Json::Null => color(or), Json::Str(s) => color(s), _ => None }.ok_or(format!("{k} is a colour, \"#RRGGBB\""));
    let flag = |j: &Json, k: &str| match j.get(k) { Json::Null => Ok(false), Json::Bool(b) => Ok(*b), _ => Err(format!("{k} is true or false")) };
    let only = |j: &Json, names: &[&str]| match j { Json::Obj(v) => v.iter().find(|x| !names.contains(&&*x.0)).map_or(Ok(()), |x| Err(format!("there is no {}", crate::plug::pack::plain(&x.0, 40)))), _ => Err("a part in { } is not one".to_string()) };
    let steps = |j: &Json, k: &str, lo: f64, hi: f64| {
        let Json::List(v) = j else { return Err(format!("{k} is a list")) };
        let mut o: Vec<(f32, C3)> = vec![];
        for s in v {
            let Json::List(s) = s else { return Err(format!("{k} is a list of [number, colour]")) };
            let [Json::Num(n), Json::Str(c)] = &s[..] else { return Err(format!("{k} is a list of [number, colour]")) };
            if !(lo..=hi).contains(n) || o.last().is_some_and(|l| l.0 >= *n as f32) { return Err(format!("the numbers of {k} grow, from {lo} to {hi}")) }
            o.push((*n as f32, color(c).ok_or("a colour is \"#RRGGBB\"")?));
        }
        if !(2..=20).contains(&o.len()) { return Err(format!("{k} has 2 to 20 steps")) }
        Ok(o)
    };
    let mut o = Arena::default();
    for (k, j) in &all { match &**k {
        "sky" => o.sky = steps(j, k, -5.0, 90.0)?,
        "ground" => o.ground = steps(j, k, 0.0, 3000.0)?,
        "sun" => {
            only(j, &["from", "up", "colour", "glow", "size", "on_ground"])?;
            let (a, u) = (num(j, "from", 143.0, 0.0, 360.0)?.to_radians(), num(j, "up", 17.0, 3.0, 85.0)?.to_radians());
            o.sun = Some(Sun { at: [a.cos() * u.cos(), a.sin() * u.cos(), u.sin()], color: hue(j, "colour", "#FFDABA")?, glow: num(j, "glow", 0.6, 0.0, 1.0)?, size: num(j, "size", 32.0, 2.0, 60.0)?, ground: num(j, "on_ground", 0.0, 0.0, 1.0)? })
        }
        "walls" => {
            only(j, &["width", "shade", "foot", "top", "paint", "mirror"])?;
            o.walls = Some(Walls { half: num(j, "width", 0.14, 0.02, 0.2)? * 0.5, shade: num(j, "shade", 0.7, 0.3, 1.0)?, foot: num(j, "foot", 0.9, 0.3, 1.0)?, top: num(j, "top", 0.1, 0.0, 1.0)?, paint: flag(j, "paint")?, mirror: num(j, "mirror", 0.0, 0.0, 0.6)? })
        }
        "shadows" => { only(j, &["colour", "strength", "length"])?; o.shadow = Some((hue(j, "colour", "#000000")?, num(j, "strength", 0.2, 0.0, 1.0)?, num(j, "length", 3.2, 0.0, 6.0)?)) }
        "rim" => { only(j, &["colour"])?; o.rim = Some(hue(j, "colour", "#FFFFFF")?) }
        "zones" => { only(j, &["strength", "height"])?; o.zones = Some((num(j, "strength", 0.7, 0.2, 1.0)?, num(j, "height", 5.0, 0.5, 20.0)?)) }
        "ink" => o.ink = match j { Json::Bool(b) => *b, _ => return Err("ink is true or false".into()) },
        _ => return Err(format!("there is no {}", crate::plug::pack::plain(k, 40))),
    } }
    Ok(o)
}

// ---- bikes of another shape ----
pub const MODELS: [&str; 3] = ["cycle_body", "cycle_rear", "cycle_front"];
const MOST: usize = 1000;
pub type Model = Vec<[[f32; 8]; 3]>;
/// A plugin's model: `.obj` as Blender and others write it, or the original's `.mod`. Nothing in it is trusted.
/// A bike stays between half and double the original's size, so nobody rides something unseen or hides behind it.
pub fn shape(part: usize, name: &str, b: &[u8]) -> Result<Model, String> {
    if b.len() > 1_000_000 { return Err("a model may be 1 MB at most".into()) }
    let t = String::from_utf8_lossy(b);
    let m = if name.ends_with(".mod") { crate::render::model(&t).ok_or("a face or a corner in it is not one")? } else { obj(&t)? };
    if m.len() > MOST { return Err(format!("a model may have {MOST} triangles at most")) }
    if m.is_empty() { return if part == 0 { Err("the body has no faces".into()) } else { Ok(m) } }
    let ext = |k: usize| m.iter().flatten().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p[k]), a.1.max(p[k])));
    let e = [ext(0), ext(1), ext(2)];
    if m.iter().flatten().flatten().any(|x| !x.is_finite()) { return Err("a number in it is not one".into()) }
    let long = |k: usize| e[k].1 - e[k].0;
    let ok = if part == 0 { long(0) >= 1.28 && long(1) >= 0.39 && long(2) >= 0.66 && e[0].0 >= -1.8 && e[0].1 <= 3.35 && e[1].0 >= -0.79 && e[1].1 <= 0.79 && e[2].0 >= -0.05 && e[2].1 <= 3.1 }
        else { let r = [0.88, 1.48][(part == 1) as usize]; e[0].0.min(e[2].0) >= -r && e[0].1.max(e[2].1) <= r && e[1].0 >= -0.6 && e[1].1 <= 0.6 };
    if ok { Ok(m) } else { Err(format!("its size is not between half and double the original's: it goes from {:.2} {:.2} {:.2} to {:.2} {:.2} {:.2}", e[0].0, e[1].0, e[2].0, e[0].1, e[1].1, e[2].1)) }
}
fn obj(t: &str) -> Result<Model, String> {
    let (mut v, mut vt, mut vn, mut o): (Vec<V3>, Vec<V3>, Vec<V3>, Model) = (vec![], vec![], vec![], vec![]);
    for (i, l) in t.lines().enumerate() {
        let bad = || format!("line {} cannot be read", i + 1);
        let mut w = l.split_whitespace();
        let k = w.next().unwrap_or("");
        match k {
            "v" | "vt" | "vn" => {
                let n: Vec<f32> = w.take(3).map(|x| x.parse::<f32>().ok().filter(|x| x.abs() < 1e4)).collect::<Option<_>>().ok_or_else(bad)?;
                if n.len() < if k == "vt" { 2 } else { 3 } { return Err(bad()) }
                let to = match k { "v" => &mut v, "vt" => &mut vt, _ => &mut vn };
                to.push([n[0], n[1], n.get(2).copied().unwrap_or(0.0)]);
                if to.len() > MOST * 3 { return Err("it has too many corners".into()) }
            }
            "f" => {
                // a corner is place/picture/normal, counted from 1, or back from the last one
                let at = |s: Option<&str>, n: usize| match s { None | Some("") => Ok(None), Some(s) => { let k: i64 = s.parse().map_err(|_| bad())?; let k = if k < 0 { n as i64 + k } else { k - 1 }; if (0..n as i64).contains(&k) { Ok(Some(k as usize)) } else { Err(bad()) } } };
                let mut c = vec![];
                for x in w { if c.len() == 64 { return Err(bad()) } let mut p = x.split('/'); c.push((at(p.next(), v.len())?.ok_or_else(bad)?, at(p.next(), vt.len())?, at(p.next(), vn.len())?)) }
                if c.len() < 3 { return Err(bad()) }
                let d = |a: usize, b: usize| [v[b][0] - v[a][0], v[b][1] - v[a][1], v[b][2] - v[a][2]];
                for j in 1..c.len() - 1 {
                    let t = [c[0], c[j], c[j + 1]];
                    // without normals every face is flat
                    let flat = unit(cross(d(t[0].0, t[1].0), d(t[0].0, t[2].0)));
                    o.push(t.map(|(p, u, n)| { let (p, u, n) = (v[p], u.map_or([0.5; 3], |u| vt[u]), n.map_or(flat, |n| unit(vn[n]))); [p[0], p[1], p[2], u[0], 1.0 - u[1], n[0], n[1], n[2]] }));
                    if o.len() > MOST { return Err(format!("a model may have {MOST} triangles at most")) }
                }
            }
            _ => {}
        }
    }
    Ok(o)
}

// ---- drawing ----
impl Arena {
    /// How bright a face is: it either catches the low sun or it does not.
    fn lit(&self, w: &Walls, n: V2) -> f32 {
        let s = self.sun.as_ref().map_or([-0.8, 0.6, 0.3], |s| s.at);
        let l = (s[0] * s[0] + s[1] * s[1]).sqrt().max(1e-4) as f64;
        w.shade + (1.0 - w.shade) * (((n.x * s[0] as f64 + n.y * s[1] as f64) / l + 0.05) / 0.3).clamp(0.0, 1.0) as f32
    }
}
fn a4(c: C3, a: f32) -> C4 { [c[0], c[1], c[2], a] }
/// Colours as paint in daylight: no fuller and no brighter than that gets.
fn paint(c: C3) -> C3 {
    let c = c.map(|x| x.clamp(0.0, 1.0));
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let k = if hi > 0.0 && hi - lo > 0.66 * hi { 0.66 * hi / (hi - lo) } else { 1.0 };
    c.map(|x| (hi - (hi - x) * k) * 0.77)
}
/// Light letters as dark ones, white the darkest.
pub fn ink(c: C3) -> C3 {
    let light = 0.30 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    let want = 0.24 + (1.0 - light) * 0.16;
    if light <= want { return c }
    let c = c.map(|x| x * want / light);
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    if hi - lo < 0.04 { [c[0] * 0.86, c[1], c[2] * 1.14] } else { c }
}
const FAR: f32 = 20000.0;
impl Renderer {
    /// Rings of colour around the eye: the sky by degrees over the horizon, the ground by distances in eye heights.
    fn rings(&mut self, eye: V2, z: f32, all: &[(f32, C3)], sky: bool) {
        self.world(T::None); self.mode.test = false; self.mode.write = false;
        let at = |k: f32, i: usize| {
            let (s, c) = (i as f32 * TAU / 48.0).sin_cos();
            let (r, h) = if sky { let e = k.to_radians(); (e.cos() * FAR, z + e.sin() * FAR) } else { (k * z.max(4.0), 0.0) };
            [eye.x as f32 + c * r, eye.y as f32 + s * r, h, 0.0, 0.0]
        };
        for p in all.windows(2) { for i in 0..48 {
            let (a, b) = (a4(p[0].1, 1.0), a4(p[1].1, 1.0));
            self.quad4([at(p[0].0, i), at(p[0].0, i + 1), at(p[1].0, i + 1), at(p[1].0, i)], [a, a, b, b]);
        } }
    }
    /// A glow around a direction, by rings of (degrees, strength).
    fn glow(&mut self, eye: V2, z: f32, d: V3, c: C3, all: &[(f32, f32)]) {
        self.world(T::None); self.mode.test = false; self.mode.write = false;
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-4);
        let u = [d[1] / l, -d[0] / l, 0.0];
        let v = cross(u, d);
        let at = |k: f32, i: usize| {
            let ((s, c), (sr, cr)) = ((i as f32 * TAU / 40.0).sin_cos(), k.to_radians().sin_cos());
            let q = |j: usize| (d[j] * cr + (u[j] * c + v[j] * s) * sr) * FAR;
            [eye.x as f32 + q(0), eye.y as f32 + q(1), z + q(2), 0.0, 0.0]
        };
        for p in all.windows(2) { for i in 0..40 {
            let (a, b) = (a4(c, p[0].1), a4(c, p[1].1));
            self.quad4([at(p[0].0, i), at(p[0].0, i + 1), at(p[1].0, i + 1), at(p[1].0, i)], [a, a, b, b]);
        } }
    }
    /// The plugin's sky and ground. Says which of the two it drew.
    pub fn arena_ground(&mut self, a: &Arena, eye: V2, z: f64) -> (bool, bool) {
        let z = z as f32;
        const HALO: [(f32, f32); 9] = [(0.0, 1.0), (0.075, 0.94), (0.125, 0.84), (0.22, 0.73), (0.31, 0.65), (0.44, 0.45), (0.56, 0.19), (0.75, 0.05), (1.0, 0.0)];
        if !a.sky.is_empty() {
            self.rings(eye, z, &a.sky, true);
            if let Some(s) = &a.sun {
                self.glow(eye, z, s.at, s.color, &HALO.map(|(r, k)| (r * s.size, k * s.glow)));
                self.glow(eye, z, s.at, s.color.map(|x| 1.0 - (1.0 - x) * 0.3), &[(0.0, s.glow.sqrt()), (s.size * 0.044, s.glow.sqrt()), (s.size * 0.0625, 0.0)]);
            }
        }
        if !a.ground.is_empty() {
            self.rings(eye, z, &a.ground, false);
            if let Some(s) = a.sun.as_ref().filter(|s| s.ground > 0.0) { self.glow(eye, z, [s.at[0], s.at[1], -s.at[2]], s.color, &HALO.map(|(r, k)| (r * s.size * 0.62, k * s.ground))) }
        }
        (!a.sky.is_empty(), !a.ground.is_empty())
    }
    /// The arena's end as a fine line with bold dashes on the ground.
    pub fn arena_rim(&mut self, c: C3, a: V2, b: V2) {
        let d = b - a;
        let l = d.len();
        if l < 1e-6 { return }
        let (al, ac) = (d * (1.0 / l), v2(-d.y / l, d.x / l));
        self.world(T::None); self.mode.write = false; self.mode.near = true;
        let mut bar = |f: f64, t: f64, w: f64, k: f32| { let p = |x: f64, s: f64| { let q = a + al * x + ac * (s * w); [q.x as f32, q.y as f32, 0.02, 0.0, 0.0] }; self.quad([p(f, -1.0), p(t, -1.0), p(t, 1.0), p(f, 1.0)], a4(c, k)) };
        bar(0.0, l, 0.06, 0.55);
        let n = (l / 28.0).round().clamp(1.0, 500.0);
        for i in 0..n as i32 { bar((i as f64 + 0.25) * l / n, (i as f64 + 0.75) * l / n, 0.36, 1.0) }
    }
    /// The shadow of a stretch of wall, thinning out to nothing, and the darker foot on both sides.
    pub fn arena_shadow(&mut self, a: &Arena, p: V2, q: V2, h: [f32; 2], ends: [bool; 2]) {
        let Some((c, k, reach)) = a.shadow else { return };
        let l = (q - p).len();
        if l < 1e-6 { return }
        let s = a.sun.as_ref().map_or([-0.8, 0.6], |s| { let l = (s.at[0] * s.at[0] + s.at[1] * s.at[1]).sqrt().max(1e-4); [s.at[0] / l, s.at[1] / l] });
        let (al, ac) = ((q - p) * (1.0 / l), v2(-(q - p).y / l, (q - p).x / l));
        let away = v2(-s[0] as f64, -s[1] as f64) * reach as f64;
        self.world(T::None); self.mode.write = false; self.mode.near = true;
        let v = |x: V2| [x.x as f32, x.y as f32, 0.012, 0.0, 0.0];
        let (h0, h1) = (h[0] as f64, h[1] as f64);
        let (a0, a1, a2) = (a4(c, (k * 1.3).min(1.0)), a4(c, k * 0.65), a4(c, 0.0));
        let (m, e) = ([p + away * (h0 * 0.36), q + away * (h1 * 0.36)], [p + away * h0, q + away * h1]);
        self.quad4([v(p), v(q), v(m[1]), v(m[0])], [a0, a0, a1, a1]);
        self.quad4([v(m[0]), v(m[1]), v(e[1]), v(e[0])], [a1, a1, a2, a2]);
        for (i, (x, h)) in [(p, h0), (q, h1)].into_iter().enumerate() {
            // soft only where the wall really ends, not between two pieces of it
            if !ends[i] { continue }
            let u = al * (if i == 0 { -0.55 } else { 0.55 } * h);
            self.quad4([v(x), v(m[i]), v(m[i] + u), v(x + u)], [a0, a1, a2, a2]);
            self.quad4([v(m[i]), v(e[i]), v(e[i] + u), v(m[i] + u)], [a1, a2, a2, a2]);
        }
        let f = a4(c, k * 1.04);
        for s in [-0.34, 0.34] { self.quad4([v(p), v(q), v(q + ac * (s * h1)), v(p + ac * (s * h0))], [f, f, a2, a2]) }
    }
    /// What the ground mirrors of a wall: the side that is seen, under the ground, fading with the depth.
    #[allow(clippy::too_many_arguments)]
    pub fn arena_mirror(&mut self, a: &Arena, w: &Walls, p: V2, q: V2, h: [f32; 2], wide: [f32; 2], c: C3) {
        let l = (q - p).len();
        if l < 1e-6 || w.mirror <= 0.0 || a.ground.is_empty() { return }
        let c = if w.paint { paint(c) } else { c.map(|x| x.clamp(0.0, 1.0)) };
        let n = v2(-(q - p).y / l, (q - p).x / l) * if (self.eye - p).dot(v2(-(q - p).y, (q - p).x)) > 0.0 { 1.0 } else { -1.0 };
        let k = a.lit(w, n);
        let v = |x: V2, i: usize, z: f32| { let x = x + n * (wide[i] * w.half) as f64; [x.x as f32, x.y as f32, z, 0.0, 0.0] };
        let (x, y) = (a4(c.map(|x| x * k * w.foot), w.mirror), a4(c.map(|x| x * k), 0.0));
        self.world(T::None); self.mode.write = false; self.mode.test = false;
        self.quad4([v(p, 0, 0.0), v(q, 1, 0.0), v(q, 1, -h[1] * 0.8), v(p, 0, -h[0] * 0.8)], [x, x, y, y]);
    }
    /// A stretch of wall as a solid: two faces, two ends and the top. It always has the player's colour and never lets light through.
    #[allow(clippy::too_many_arguments)]
    pub fn arena_wall(&mut self, a: &Arena, w: &Walls, p: V2, q: V2, h: [f32; 2], wide: [f32; 2], c: C3) {
        let l = (q - p).len();
        if l < 1e-6 { return }
        let c = if w.paint { paint(c) } else { c.map(|x| x.clamp(0.0, 1.0)) };
        let (al, ac) = ((q - p) * (1.0 / l), v2(-(q - p).y / l, (q - p).x / l));
        let r = [(wide[0] * w.half) as f64, (wide[1] * w.half) as f64];
        let (p, q) = (p - al * r[0], q + al * r[1]);
        let v = |x: V2, z: f32| [x.x as f32, x.y as f32, z, 0.0, 0.0];
        self.world(T::None);
        let mut face = |x: V2, y: V2, h: [f32; 2], n: V2| { let k = a.lit(w, n); let (f, t) = (a4(c.map(|x| x * k * w.foot), 1.0), a4(c.map(|x| x * k), 1.0)); self.quad4([v(x, 0.0), v(y, 0.0), v(y, h[1]), v(x, h[0])], [f, f, t, t]) };
        for s in [-1.0, 1.0] { face(p + ac * (s * r[0]), q + ac * (s * r[1]), h, ac * s) }
        face(p - ac * r[0], p + ac * r[0], [h[0]; 2], al * -1.0);
        face(q - ac * r[1], q + ac * r[1], [h[1]; 2], al);
        let t = a4(c.map(|x| x + (1.0 - x) * w.top), 1.0);
        self.quad4([v(p - ac * r[0], h[0]), v(q - ac * r[1], h[1]), v(q + ac * r[1], h[1]), v(p + ac * r[0], h[0])], [t; 4]);
    }
}
/// The colour a bike shows beside such walls.
pub fn bike(a: Option<&Arena>, c: C3) -> C3 { if a.and_then(|a| a.walls.as_ref()).is_some_and(|w| w.paint) { paint(c) } else { c } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn arenas_are_read_or_refused() {
        let a = read(br##"{"sky": [[0, "#D4D3D5"], [90, "#A6C1D2"]], "sun": {"from": 143}, "walls": {"paint": true}, "shadows": {}, "rim": {}, "ink": true}"##).unwrap();
        assert!(a.sky.len() == 2 && a.ground.is_empty() && a.ink && a.walls.unwrap().paint && a.sun.unwrap().at[2] > 0.2);
        assert_eq!(read(b"{}").unwrap(), Arena::default());
        for b in ["", "[]", r#"{"sky": []}"#, r##"{"sky": [[0, "#D4D3D5"]]}"##, r##"{"sky": [[5, "#D4D3D5"], [5, "#D4D3D5"]]}"##, r#"{"sky": [[0, "red"], [1, "red"]]}"#, r##"{"ground": [[0, "#D4D3D5"], [1e9, "#D4D3D5"]]}"##,
            r#"{"walls": {"width": 9}}"#, r#"{"walls": {"alpha": 0.5}}"#, r#"{"walls": 1}"#, r#"{"sun": {"up": "x"}}"#, r#"{"rim": {"colour": 1}}"#, r#"{"ink": 1}"#, r#"{"fog": {}}"#] { assert!(read(b.as_bytes()).is_err(), "{b}") }
    }
    const BOX: &str = "v -0.5 -0.4 0\nv 2 -0.4 0\nv 2 0.4 0\nv 0 0 1.5\nvt 0 1\n";
    #[test] fn models_are_read_or_refused() {
        let m = |f: &str| shape(0, "a.obj", format!("{BOX}{f}\n").as_bytes());
        assert_eq!(m("f 1 2 3 4").unwrap().len(), 2);
        assert_eq!(m("f 1/1 -1/1/ 2//").unwrap()[0][0][3..5], [0.0, 0.0]);
        for f in ["", "f 1 2", "f 1 2 5", "f 0 1 2", "f 1 2 -9", "f 1 2 x", "f 1/2 2 3", "f 1//1 2 3", "v 1 2", "v nan 0 0\nf 1 2 5", "v inf 0 0", "v 1e9 0 0", "v 9 0 0\nf 1 2 3 4 5", "f 1 2 3 99999999999999999999"] { assert!(m(f).is_err(), "{f}") }
        assert!(m(&"f 1 2 3 4\n".repeat(501)).is_err());
        assert!(shape(0, "a.obj", b"v 0 0 0\nv 0.1 0 0\nv 0 0.1 0.1\nf 1 2 3").is_err(), "too small");
        assert!(shape(1, "a.obj", b"").unwrap().is_empty() && shape(0, "a.obj", b"").is_err());
        for f in ["v 1 0 0 0\nf 1 2 3", "v 1 0 0\n", "v 1 x 0 0\nf 1 1 1", "f 0 0 0"] { assert!(shape(0, "a.mod", f.as_bytes()).is_err(), "{f}") }
        for (i, n) in MODELS.iter().enumerate() { let b = std::fs::read(format!("src/models/{n}.mod")).unwrap(); assert!(shape(i, "a.mod", &b).unwrap() == crate::render::model(&String::from_utf8_lossy(&b)).unwrap(), "{n}") }
    }
    #[test] fn ink_is_dark_and_paint_is_soft() {
        assert!(ink([1.0; 3])[1] < 0.3 && ink([0.1; 3]) == [0.1; 3]);
        assert!(paint([1.0, 0.0, 0.0]).iter().all(|x| (0.2..=0.78).contains(x)));
    }
}
