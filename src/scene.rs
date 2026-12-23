//! The world as the original draws it: sky, floor, arena walls, cycle walls, cycles, zones, explosions.
use crate::{arena, cfg::Cfg, camera::*, math::*, net::Zone, render::*, sim::*, text::*};

/// What the picture needs to know about each player besides the simulation.
#[derive(Clone, Default)]
pub struct Body { pub id: u16, pub dir: V2, pub last_dir: V2, pub drive: V2, pub front: f64, pub rear: f64, pub skew: f64, pub skew_v: f64, pub trail: [f32; 3], pub chat: u8, pub lag: f64, pub spark: f64 }
#[derive(Clone, Copy)]
pub struct Bang { pub pos: V2, pub t0: f64, pub color: [f32; 3] }

pub struct Look<'a> {
    pub cfg: &'a Cfg, pub w: &'a World, pub now: f64, pub me: Option<usize>, pub hide: Option<usize>, pub view: &'a View, pub rims: &'a [f64], pub bodies: &'a [Body],
}
fn c4(c: [f32; 3], a: f32) -> C4 { [c[0], c[1], c[2], a] }
fn shade(d: V2) -> f32 { let (x, y) = (d.x.abs() as f32, d.y.abs() as f32); 0.7 + 0.3 * x / (x + y).max(1e-6) }

/// Lifts a colour that would vanish against the floor, exactly as se_MakeColorValid does.
pub fn valid(mut c: [f32; 3], f: f32) -> [f32; 3] {
    let floor = 0.2;
    while c.iter().all(|x| *x < 0.95) && (c.iter().map(|x| (floor - x * f).abs()).sum::<f32>() < 0.5 || c.iter().map(|x| (x * f).abs()).sum::<f32>() < 0.5) {
        let sum: f32 = c.iter().filter(|x| **x < 0.99).sum();
        c = c.map(|x| (x + if sum < 0.02 { 1.0 } else { x / sum } / 45.0).min(1.0));
    }
    c
}

impl Body {
    /// Wheels, leaning and the swing of the body into a new direction.
    pub fn step(&mut self, w: &World, i: usize, ts: f64, now: f64) {
        let c = &w.cyc[i];
        let ts = ts.clamp(0.0, 0.2);
        if self.id != c.id { *self = Body { id: c.id, dir: c.dir, drive: c.dir, last_dir: c.dir, chat: self.chat, ..Default::default() } }
        if (self.drive - c.dir).len() > 0.01 { self.skew_v += 4.0 * if self.drive.cross(c.dir) < 0.0 { 1.0 } else { -1.0 }; self.last_dir = self.drive; self.drive = c.dir }
        let v = c.speed();
        self.dir = self.dir + self.drive * (ts * v * 3.0);
        let d = self.dir - self.drive;
        if d.dot(d) > 0.8 { self.dir = self.drive + d * (0.8 / d.dot(d)).sqrt() }
        self.dir = self.dir.norm();
        self.front = (self.front + 2.0 * v * ts / 0.43) % std::f64::consts::TAU;
        self.rear = (self.rear + 2.0 * v * ts / 0.73) % std::f64::consts::TAU;
        if !c.alive { return }
        let ext = 0.25;
        let side = |s: f64| { let d = c.dir.turn(v2(1.0, s)); w.ray(i, c.pos, d, 4.0 * ext, now).map_or(ext, |h| (h.t).min(ext)) };
        let (l, r) = (side(1.0), side(-1.0));
        let lr = (l - r) / ext;
        self.skew_v = (self.skew_v - 128.0 * (self.skew + lr * 0.5) * ts) / (1.0 + 24.0 * ts);
        if self.skew * self.skew_v > 4.0 { self.skew_v = 4.0 / self.skew }
        self.skew += self.skew_v * ts;
        self.skew = hold(self.skew, -l * 0.5, r * 0.5);
        self.spark = if self.skew.abs() < (lr * 0.8).abs() { self.skew_v -= lr * 1000.0 * ts; 1.0 } else { 0.0 };
        if self.skew.abs() < (lr * 0.9).abs() { self.skew_v -= lr * 100.0 * ts }
        if self.skew.abs() > 0.5 { self.skew = self.skew.clamp(-0.5, 0.5); self.skew_v = 0.0 }
    }
}

/// Standing wall parts without their holes: ends and distances. A dead player's keep the length they had.
pub fn pieces(w: &World, i: usize, now: f64) -> Vec<(V2, V2, f64, f64)> {
    let c = &w.cyc[i];
    let (lo, hi) = c.live_range(&w.set, if c.alive { now } else { c.death_time.min(now) });
    let mut v = vec![];
    if lo > hi { return v }
    // the line being drawn ends at the player and never leans: its start moves along sideways (gWall.cpp, real_Update)
    let (end, side) = (c.pos + c.offset, c.dir.turn(v2(0.0, 1.0)));
    let tail = c.tail + side * (end - c.tail).dot(side);
    for (a, b, d0, d1) in c.segs.iter().map(|s| (s.a, s.b, s.d0, s.d1)).chain([(tail, end, c.tail_dist, c.dist)]) {
        if d1 <= lo || d1 - d0 < 1e-6 { continue }
        let mut from = d0.max(lo);
        let at = |d: f64| a + (b - a) * ((d - d0) / (d1 - d0));
        let mut hs: Vec<_> = c.holes.iter().filter(|h| now >= h.time && h.d1 > from && h.d0 < d1).collect();
        hs.sort_by(|x, y| x.d0.total_cmp(&y.d0));
        for h in hs { if h.d0 > from { v.push((at(from), at(h.d0), from, h.d0)) } from = from.max(h.d1) }
        if from < d1 { v.push((at(from), b, from, d1)) }
    }
    v
}

/// Where a player can be after `lag` seconds of turning one way as fast as possible.
fn spiral(way: &dyn Fn(i32) -> V2, at: V2, n: i32, lag: f64, inc: i32, delay: f64, o: &mut Vec<V2>) -> bool {
    let side = way(1).y.signum() * inc as f64;
    let out = at + way(n) * lag;
    if out.y * side < -0.01 && n != 0 {
        let old = at + way(n - inc) * lag;
        let d = out - old;
        o.push(old + d * (-old.y / d.y));
        return true;
    }
    o.push(out);
    if lag > delay && o.len() < 64 { if spiral(way, at + way(n + inc) * delay, n + inc, lag - delay, inc, delay, o) { return true } }
    else { o.push(at + way(n + inc) * lag) }
    o.push(at);
    false
}

impl Renderer {
    pub fn world_view(&mut self, k: &Look, zones: &[Zone], bangs: &[Bang]) {
        self.ground(k);
        self.rim(k);
        // a plugin's shadows and mirrored walls lie under all walls
        for pass in if self.arena.as_ref().is_some_and(|a| a.shadow.is_some() || a.walls.is_some()) { 0..2 } else { 1..2 } {
            for i in 0..k.w.cyc.len() { if !(k.cfg.b("HIDE_CYCLES_WALLS") && Some(i) != k.me) { self.trail(k, i, pass == 0) } }
        }
        for i in 0..k.w.cyc.len() {
            if k.w.cyc[i].alive && Some(i) != k.hide && !(k.cfg.b("HIDE_CYCLES") && Some(i) != k.me) { self.cycle(k, i) }
        }
        self.zones(zones, k.now);
        if k.cfg.b("EXPLOSION") { for b in bangs { self.bang(b, k.now) } }
    }

    fn ground(&mut self, k: &Look) {
        let (w, eye, d) = (k.w, k.view.eye, k.view.dir);
        let flat = |r: &mut Self, t, add| { r.world(t); r.mode.test = false; r.mode.write = false; r.mode.add = add };
        let own = self.arena.clone().map_or((false, false), |a| { self.eye = eye; self.arena_ground(&a, eye, k.view.z) });
        let mut corners = [w.lo, v2(w.hi.x, w.lo.y), w.hi, v2(w.lo.x, w.hi.y)];
        if k.cfg.b("INFINITY_PLANE") || k.cfg.b("UPPER_SKY") || k.cfg.b("LOWER_SKY") {
            let e = 5000.0;
            let far = [v2(eye.x - e, eye.y - e), v2(eye.x + e, eye.y - e), v2(eye.x + e, eye.y + e), v2(eye.x - e, eye.y + e)];
            if k.cfg.b("UPPER_SKY") && !own.0 { flat(self, T::Floor, false); let q = far.map(|p| [p.x as f32, p.y as f32, 100.0, (p.x * 0.01) as f32, (p.y * 0.01) as f32]); self.quad(q, [0.5, 0.5, 1.0, 1.0]) }
            if k.cfg.b("LOWER_SKY") && !own.0 {
                flat(self, T::Sky, false);
                let t = if k.cfg.b("SKY_WOBBLE") { k.now } else { 0.0 };
                let (sx, sy) = (1.0 + 0.2 * t.sin(), 1.0 + 0.1 * t.cos());
                let q = far.map(|p| [p.x as f32, p.y as f32, 50.0, (((p.x - 300.0) * sx + t * 0.1) * 0.005) as f32, (((p.y - 200.0) * sy + t * 0.07145) * 0.005) as f32]);
                self.quad(q, [1.0; 4])
            }
            if k.cfg.b("INFINITY_PLANE") { corners = far }
        }
        if own.1 { return }
        let g = 1.0 / k.cfg.f("GRID_SIZE").max(0.01);
        let col = [k.cfg.f("FLOOR_RED") as f32, k.cfg.f("FLOOR_GREEN") as f32, k.cfg.f("FLOOR_BLUE") as f32, 1.0];
        // a fan around the place below the camera keeps the texture exact
        let mid = eye - d;
        let layer = |r: &mut Self, t, add, su: f64, sv: f64| {
            flat(r, t, add);
            let (ou, ov) = ((mid.x * g * su).floor(), (mid.y * g * sv).floor());
            let p = |q: V2| [q.x as f32, q.y as f32, 0.0, (q.x * g * su - ou) as f32, (q.y * g * sv - ov) as f32];
            for i in 0..4 { r.tri([p(mid), p(corners[i]), p(corners[(i + 1) % 4])], [col; 3]) }
        };
        match k.cfg.i("FLOOR_DETAIL") {
            0 => {}
            1 => {
                flat(self, T::None, false);
                let (cx, cy) = (eye.x.round(), eye.y.round());
                for i in -50..=50 {
                    let i = i as f64;
                    let fade = |j: f64| { let a = (1.0 - (i * i + j * j).sqrt() / 50.0).max(0.0) as f32; [col[0], col[1], col[2], a] };
                    for j in -10..10 {
                        let (a, b) = (j as f64 * 5.0, j as f64 * 5.0 + 5.0);
                        self.line([(cx + i) as f32, (cy + a) as f32, 0.0], [(cx + i) as f32, (cy + b) as f32, 0.0], fade(a), fade(b), false);
                        self.line([(cx + a) as f32, (cy + i) as f32, 0.0], [(cx + b) as f32, (cy + i) as f32, 0.0], fade(a), fade(b), false);
                    }
                }
            }
            2 => layer(self, T::Floor, false, 1.0, 1.0),
            _ => { layer(self, T::FloorA, false, 0.01, 1.0); layer(self, T::FloorB, true, 1.0, 0.01) }
        }
    }

    fn rim(&mut self, k: &Look) {
        if let Some(c) = self.arena.as_ref().and_then(|a| a.rim) { for r in &k.w.rim { self.arena_rim(c, r.0, r.1) } return }
        let (sx, sy) = (k.cfg.f("RIM_WALL_STRETCH_X"), k.cfg.f("RIM_WALL_STRETCH_Y"));
        let (eye, dir) = (k.view.eye, k.view.dir);
        let mut run = 0.0;
        for (i, r) in k.w.rim.iter().enumerate() {
            let (a, b) = (r.0, r.1);
            let d = b - a;
            if d.len() < 1e-6 { continue }
            let h = k.rims.get(i).copied().unwrap_or(4.0);
            // the shadow at the wall's foot when we come close
            let n = (a - b).turn(v2(0.0, 1.0)).norm();
            let from = a - eye;
            let side = n.dot(from);
            let me = k.me.and_then(|m| k.w.cyc.get(m)).map_or(side, |c| n.dot(a - c.pos));
            let mut sign = side.signum();
            let mut dist = side.abs();
            if me * side < 0.0 { sign = 0.0 } else if me.abs() < dist { dist = me.abs() }
            let (c1, c2) = (dir.cross(a - eye), dir.cross(b - eye));
            if c1 * c2 > 0.0 { dist += c1.abs().min(c2.abs()) * 10.0 / 30.0 }
            if dist < 10.0 && sign != 0.0 {
                let e = (k.view.z + 10.0).min(4.0 * h) * 0.1 * sign / (1.0 + dist) * (1.0 - dist * 0.1);
                self.world(T::None); self.mode.write = false; self.mode.near = true;
                let (p, q) = (a - n * e, b - n * e);
                self.quad([[a.x as f32, a.y as f32, 0.0, 0.0, 0.0], [b.x as f32, b.y as f32, 0.0, 0.0, 0.0], [q.x as f32, q.y as f32, 0.0, 0.0, 0.0], [p.x as f32, p.y as f32, 0.0, 0.0, 0.0]], [0.0, 0.0, 0.0, 1.0]);
            }
            let s = shade(d);
            let base = (run / sx).floor();
            let (u0, u1) = ((run / sx - base) as f32, ((run + d.x.abs() + d.y.abs()) / sx - base) as f32);
            run += d.x.abs() + d.y.abs();
            self.world(T::Rim);
            let top = (1.0 - h / sy) as f32;
            let h = h as f32;
            self.quad([[a.x as f32, a.y as f32, 0.0, u0, 1.0], [b.x as f32, b.y as f32, 0.0, u1, 1.0], [b.x as f32, b.y as f32, h, u1, top], [a.x as f32, a.y as f32, h, u0, top]], [s, s, s, 1.0]);
        }
    }

    fn trail(&mut self, k: &Look, i: usize, under: bool) {
        let c = &k.w.cyc[i];
        let b = &k.bodies[i];
        let mut time = c.dist / 2.5;
        let (mut col, mut hf) = (b.trail, 1.0f32);
        if !c.alive {
            let since = k.now - c.death_time;
            time += since;
            let stay = k.w.set.walls_stay;
            if stay >= 0.0 && since > stay {
                let dt = ((since - stay) * 2.0) as f32;
                if dt > 1.0 { return }
                let ca = 0.5 / (dt + 0.5);
                col = col.map(|x| x + ca); hf = 1.0 - dt;
            }
        }
        let front = c.pos + c.offset - c.dir * 1.5;
        let lean = v2(b.dir.y, -b.dir.x);
        let mut quads: Vec<([[f32; 5]; 4], [C4; 4])> = vec![];
        let mut edge: Vec<([f32; 3], [f32; 3], C4, C4)> = vec![];
        let own = self.arena.clone();
        let own = own.as_deref().filter(|a| under || a.walls.is_some());
        for (p, q, d0, d1) in pieces(k.w, i, k.now) {
            let s = shade(q - p);
            let tint = col.map(|x| x * s);
            let (t0, t1) = (d0 / 2.5, d1 / 2.5);
            let base = t0.floor();
            let mut put = |p: V2, q: V2, ta: f64, tb: f64, r0: f32, r1: f32| {
                if let Some(a) = own {
                    let (h, wide) = ([r0, r1].map(|r| hf * (1.0 - r * r * 0.5)), [r0, r1].map(|r| 1.0 - r * 0.6));
                    return match &a.walls { _ if under => { self.arena_shadow(a, p, q, h, [ta - t0 < 1e-6, t1 - tb < 1e-6]); if let Some(w) = &a.walls { self.arena_mirror(a, w, p, q, h, wide, col) } } Some(w) => self.arena_wall(a, w, p, q, h, wide, col), None => {} };
                }
                let v = |p: V2, t: f64, r: f32, up: bool| {
                    let h = hf * (1.0 - r * r * 0.5);
                    let o = if up { lean * (b.skew * (h * r * r) as f64) } else { v2(0.0, 0.0) };
                    [(p.x + o.x) as f32, (p.y + o.y) as f32, if up { h } else { 0.0 }, (t - base) as f32, if up { 0.0 } else { hf }]
                };
                let g = |r: f32| [tint[0] + r * r, tint[1] + r * r, tint[2] + r * r, 1.0 - r * r];
                quads.push(([v(p, ta, r0, false), v(q, tb, r1, false), v(q, tb, r1, true), v(p, ta, r0, true)], [g(r0), g(r1), g(r1), g(r0)]));
                let (x, y) = (v(p, ta, r0, true), v(q, tb, r1, true));
                let l = |r: f32| [col[0] + r * r, col[1] + r * r, col[2] + r * r, 1.0 - r * r];
                edge.push(([x[0], x[1], x[2]], [y[0], y[1], y[2]], l(r0), l(r1)));
            };
            let at = |t: f64| p + (q - p) * ((t - t0) / (t1 - t0));
            // the last two units before the cycle rise out of its tail
            let cut = time - 2.0;
            if t0 < cut { put(p, at(t1.min(cut)), t0, t1.min(cut), 0.0, 0.0) }
            if t1 > cut {
                let ra = (1.0 + (t0.max(cut) - time) / 2.0).max(0.0); let rb = (1.0 + (t1 - time) / 2.0).min(1.0);
                let pt = |r: f64| { let x = (0.2 * r + r * r) / 2.0; let g = at(hold(time + (r - 1.0) * 2.0, t0, t1)); (g * (1.0 - x) + front * x, time + (r - 1.0) * 2.0) };
                for n in 0..5 {
                    let (r0, r1) = (ra + (rb - ra) * n as f64 / 5.0, ra + (rb - ra) * (n + 1) as f64 / 5.0);
                    let ((p, ta), (q, tb)) = (pt(r0), pt(r1));
                    put(p, q, ta, tb, r0 as f32, r1 as f32);
                }
            }
        }
        self.world(T::None);
        self.mode.near = true;
        for (a, b, c, d) in edge { self.line(a, b, c, d, false) }
        self.world(T::Wall);
        for (p, c) in quads { self.quad4(p, c) }
    }

    fn cycle(&mut self, k: &Look, i: usize) {
        let (c, b) = (&k.w.cyc[i], &k.bodies[i]);
        let blink = c.alive && k.w.set.invulnerable > 0.0 && k.now < c.spawn_time + k.w.set.invulnerable && k.now > 0.0;
        if blink && (k.now * k.cfg.f("CYCLE_BLINK_FREQUENCY")).rem_euclid(1.0) < 0.5 { return }
        let (p, d) = (c.pos + c.offset, b.dir);
        let col = arena::bike(self.arena.as_deref(), c.color);
        // local place (after the -1.5 shift, half size) to world
        let l = (1.0 + b.skew * b.skew).sqrt();
        let (sx, sy) = ((1.0 / l) as f32, (b.skew / l) as f32);
        let (dx, dy, px, py) = (d.x as f32, d.y as f32, p.x as f32, p.y as f32);
        let spin = |v: [f32; 3]| [v[0], v[1] * sx + v[2] * -sy, v[1] * sy + v[2] * sx];
        let rot = |v: [f32; 3]| [v[0] * dx - v[1] * dy, v[0] * dy + v[1] * dx, v[2]];
        let place = |v: [f32; 3]| { let q = rot(spin([v[0] - 1.5, v[1], v[2]])); [px + q[0] * 0.5, py + q[1] * 0.5, q[2] * 0.5] };
        const L: [([f32; 3], [f32; 3]); 2] = [([320.0, 240.0, 200.0], [1.0, 0.7, 0.7]), ([-240.0, -100.0, 200.0], [0.7, 0.7, 1.0])];
        let sun = L.map(|(d, c)| (unit(d), c));
        let art = if self.off(2) { [self.t(T::None); 2] } else { self.cycle_art(col) };
        self.world(T::None);
        for (part, turn, at, tex) in [(0, 0.0, [0.0; 3], art[0]), (1, b.rear, [0.0, 0.0, 0.73], art[1]), (2, b.front, [1.84, 0.0, 0.43], art[1])] {
            self.mode.tex = tex;
            let (s, co) = (turn.sin() as f32, turn.cos() as f32);
            let r = |v: [f32; 3]| if part == 0 { v } else { [v[0] * co + v[2] * s, v[1], v[2] * co - v[0] * s] };
            // the whole way of this part into the world as one step, and eye and suns the other way round
            let way = |v: [f32; 3]| { let g = r(v); place([g[0] + at[0], g[1] + at[1], g[2] + at[2]]) };
            let o = way([0.0; 3]);
            let ax = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|e| { let q = way(e); [q[0] - o[0], q[1] - o[1], q[2] - o[2]] });
            let back = |v: [f32; 3]| ax.map(|a| 4.0 * (a[0] * v[0] + a[1] * v[1] + a[2] * v[2]));
            let eye = back([k.view.eye.x as f32 - o[0], k.view.eye.y as f32 - o[1], k.view.z as f32 - o[2]]);
            let sun = sun.map(|(d, c)| (back(d).map(|x| x * 0.5), c));
            let light = |n: [f32; 3]| {
                let mut o = [0.04f32; 3];
                for (d, c) in &sun { let k = 2.0 * (n[0] * d[0] + n[1] * d[1] + n[2] * d[2]); if k > 0.0 { for j in 0..3 { o[j] += c[j] * (k + 1.0) } } }
                [o[0].min(1.0), o[1].min(1.0), o[2].min(1.0), 1.0]
            };
            let m = std::mem::take(&mut self.models[part]);
            for t in &m {
                // faces that look away are left out
                let [a, b, c] = t;
                let f = cross([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
                if f[0] * (eye[0] - a[0]) + f[1] * (eye[1] - a[1]) + f[2] * (eye[2] - a[2]) <= 0.0 { continue }
                let v = t.map(|q| { let p: [f32; 3] = std::array::from_fn(|j| o[j] + ax[0][j] * q[0] + ax[1][j] * q[1] + ax[2][j] * q[2]); [p[0], p[1], p[2], q[3], q[4]] });
                self.tri(v, t.map(|q| light([q[5], q[6], q[7]])));
            }
            self.models[part] = m;
        }
        // shadow
        self.world(T::Shadow); self.mode.write = false; self.mode.near = true;
        let g = |x: f32, y: f32, u: f32, v: f32| { let q = rot([x - 1.5, y, 0.0]); [px + q[0] * 0.5, py + q[1] * 0.5, 0.0, u, v] };
        self.quad([g(-0.6, 0.4, 0.0, 1.0), g(2.1, 0.4, 1.0, 1.0), g(2.1, -0.4, 1.0, 0.0), g(-0.6, -0.4, 0.0, 0.0)], [0.0, 0.0, 0.0, 1.0]);
        // the mark over someone who types or is away
        let mark = match b.chat { 1 => Some([1.0, 1.0, 0.0, 1.0]), 2 => Some([1.0, 0.0, 0.0, 1.0]), _ => None };
        if let Some(c) = mark {
            self.world(T::None);
            let (s, co) = ((k.now as f32).sin(), (k.now as f32).cos());
            let q = |x: f32, y: f32, z: f32| [px + (x * co - y * s) * 0.5, py + (x * s + y * co) * 0.5, 1.0 + z * 0.5, 0.0, 0.0];
            self.tri([q(0.0, 0.0, 3.0), q(0.0, 1.0, 4.5), q(0.0, -1.0, 4.5)], [c; 3]);
            let e = [c[0] * 0.7, c[1] * 0.7, c[2] * 0.7, 1.0];
            self.tri([q(0.0, 0.0, 3.0), q(1.0, 0.0, 4.5), q(-1.0, 0.0, 4.5)], [e; 3]);
        }
        self.lag(k, i);
    }
    /// The lag-o-meter, or the axes indicator when there is no lag to show.
    fn lag(&mut self, k: &Look, i: usize) {
        let (c, b) = (&k.w.cyc[i], &k.bodies[i]);
        let col = c4([0, 1, 2].map(|j| c.color[j] * 0.5 + 0.5), 1.0);
        let z = ((k.view.z * 0.005 + 0.03) * 0.5) as f32;
        let (p, v) = (c.pos + c.offset, c.speed());
        let back = c.dir.turn(v2(1.0, 0.0));
        let shift = if k.cfg.b("PREDICT_OBJECTS") { b.lag } else { 0.0 };
        let put = |q: V2| { let q = p + back.turn(v2((q.x - shift) * v, q.y * v)); [q.x as f32, q.y as f32, z] };
        // directions as seen from the player
        let way = |n: i32| { let w = (0..n.abs()).fold(c.wind, |w, _| k.w.turned(w, n.signum())); k.w.axes[w].turn(v2(c.dir.x, -c.dir.y)) };
        self.world(T::None); self.mode.near = true;
        if v * 2.0 * b.lag > 0.5 {
            if !k.cfg.b("LAG_O_METER") { return }
            let delay = k.w.turn_delay(c).max(0.005);
            for inc in [1, -1] {
                let mut line = vec![];
                spiral(&way, v2(0.0, 0.0), 0, b.lag, inc, delay, &mut line);
                for q in line.windows(2) { self.line(put(q[0]), put(q[1]), col, col, false) }
            }
        } else if k.cfg.b("AXES_INDICATOR") {
            for t in [-1, 0, 1] {
                let m = way(t) * 0.1;
                self.line(put(m * 0.5), put(m), col, col, false);
                self.line(put(m), put(m + way(2 * t) * 0.05), col, [0.0, 0.0, 0.0, 1.0], false);
            }
        }
    }

    fn zones(&mut self, z: &[Zone], now: f64) {
        let (most, high) = self.arena.as_ref().and_then(|a| a.zones).unwrap_or((0.7, 5.0));
        // on a pale ground added light is not seen
        self.world(T::None); self.mode.write = false; self.mode.add = !self.arena.as_ref().is_some_and(|a| a.ink);
        for z in z {
            let a = ((now - z.t0) * 0.2).clamp(0.0, 1.0).min(most as f64) as f32;
            let (p, r) = (z.pos(now), z.radius(now));
            if a <= 0.0 || r <= 0.0 || !r.is_finite() { continue }
            let t = now - z.t0;
            let turn = z.rot.0 * t + z.rot.1 * t * t * 0.5;
            const S: f64 = std::f64::consts::TAU / 11.0;
            for i in 0..11 {
                let at = |a: f64| { let q = p + v2(a.sin(), a.cos()) * r; [q.x as f32, q.y as f32] };
                let (s, e) = (at(i as f64 * S + turn), at(i as f64 * S + S * 0.5 + turn));
                self.quad([[s[0], s[1], 0.0, 0.0, 0.0], [e[0], e[1], 0.0, 0.0, 0.0], [e[0], e[1], high, 0.0, 0.0], [s[0], s[1], high, 0.0, 0.0]], c4(z.color, a));
            }
        }
    }
    fn bang(&mut self, b: &Bang, now: f64) {
        let a1 = (now - b.t0 + 0.01) as f32;
        if !(0.0..2.0).contains(&a1) { return }
        let (e, f) = ((a1 - 1.0).max(0.0), (2.0 - a1).clamp(0.0, 1.0));
        self.world(T::None); self.mode.write = false;
        let mut r = Rng(b.t0.to_bits() as _);
        let c = [b.color[0], b.color[1], b.color[2], f];
        for i in 0..40 {
            let d = if i < 9 { [(i % 3) as f32 - 1.0, (i / 3) as f32 - 1.0, 1.0] } else { [7.0 * (r.f() as f32 - 0.5), 7.0 * (r.f() as f32 - 0.5), 1.0] };
            let d = unit(d);
            let p = |k: f32| [b.pos.x as f32 + d[0] * k, b.pos.y as f32 + d[1] * k, d[2] * k];
            self.line(p(a1 * 100.0), p(e * 100.0), c, c, false);
        }
    }
    /// Names over the others, for some seconds after they come into view.
    pub fn names(&mut self, k: &Look, dt: f64, seen: &mut [f64]) {
        let delay = k.cfg.f("FADEOUT_NAME_DELAY");
        if delay == 0.0 { return }
        for (i, c) in k.w.cyc.iter().enumerate() {
            if !c.alive || (Some(i) == k.me && !k.cfg.b("SHOW_OWN_NAME")) { continue }
            let q = c.pos + c.offset + k.bodies[i].dir * -0.35;
            let (p, m) = ([q.x as f32, q.y as f32, 1.0, 1.0], &k.view.m);
            let t = |r: usize| (0..4).map(|c| m[c * 4 + r] * p[c]).sum::<f32>();
            let w = t(3);
            let (x, y) = (t(0) / w, t(1) / w);
            if w <= 0.0 || x.abs() > 1.0 || y.abs() > 1.0 { seen[i] = 0.0; continue }
            seen[i] += dt;
            let mut a = 0.75;
            if delay > 0.0 { if seen[i] > delay { continue } if seen[i] > delay - 1.0 { a *= delay - seen[i] } }
            let s = tinted(&c.name, c.color);
            let cw = CW * aspect_w(self.size);
            self.text(x, y + CH, cw, CH, &s, 0, [1.0, 1.0, 1.0, a as f32], None, Codes::Use);
        }
    }
}
