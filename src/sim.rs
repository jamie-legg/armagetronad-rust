//! Cycle movement, walls and collisions: a port of the 0.2.9 rules
//! (gCycleMovement.cpp, gWall.cpp), with plain line lists instead of the grid mesh.
use crate::math::*;
use crate::settings::Settings;
use std::collections::VecDeque;

pub const RIM: i32 = -1;

#[derive(Clone, Debug)]
pub struct Seg { pub a: V2, pub b: V2, pub d0: f64, pub d1: f64, pub t0: f64, pub t1: f64, pub net: u16 }

#[derive(Clone, Copy, Debug)]
pub struct Hole { pub d0: f64, pub d1: f64, pub time: f64 }

#[derive(Clone, Copy, Debug)]
pub struct Hit { pub t: f64, pub vec: V2, pub who: i32, pub dist: f64 }

pub enum Ev { Turn(usize), Crash(V2, [f32; 3]) }

#[derive(Clone)]
pub struct Cycle {
    pub id: u16, pub player: u16, pub team: u16, pub color: [f32; 3], pub name: String,
    pub pos: V2, pub dir: V2, pub wind: usize,
    pub vspeed: f64, pub accel: f64, pub last_ts: f64,
    pub time: f64, pub dist: f64,
    pub rubber: f64, pub malus: f64, pub rubber_speed: f64,
    /// the end of the step in which the rubber ran out, or 0 while there is some
    pub deplete: f64,
    pub brake_res: f64, pub brake_use: f64, pub braking: bool,
    pub alive: bool, pub death_time: f64, pub spawn_time: f64,
    pub turns: u16, pub turn_l: f64, pub turn_r: f64, pub turn_pos: V2,
    pub pending: VecDeque<i32>,
    pub segs: Vec<Seg>, pub holes: Vec<Hole>,
    pub tail: V2, pub tail_dist: f64, pub tail_time: f64,
    pub ping: f64,
    /// how old the news of this player is: now, and smoothed
    pub lag: (f64, f64),
    /// driven by syncs from a server: never dies from our own calculation
    pub remote: bool,
    pub wall_pull: f64,
    /// what ended the ride: RIM, a cycle's index, or -2 when unknown
    pub killer: i32,
    // presentation only
    pub offset: V2,
}
impl Cycle {
    pub fn new(pos: V2, dir: V2, time: f64, speed: f64) -> Cycle {
        Cycle {
            id: 0, player: 0, team: 0, color: [1.0; 3], name: String::new(), pos, dir, wind: 0,
            vspeed: speed.max(0.1), accel: 0.0, last_ts: 0.0, time, dist: 0.0,
            rubber: 0.0, malus: 0.0, rubber_speed: 1.0, brake_res: 1.0, brake_use: 0.0, braking: false,
            deplete: 0.0, alive: true, death_time: 0.0, spawn_time: time, turns: 1, turn_l: time - 10.0, turn_r: time - 10.0, turn_pos: pos,
            pending: VecDeque::new(), segs: vec![], holes: vec![], tail: pos, tail_dist: 0.0, tail_time: time,
            ping: 0.0, lag: (0.0, 0.0), remote: false, wall_pull: 0.0, killer: -2, offset: v2(0.0, 0.0),
        }
    }
    pub fn speed(&self) -> f64 { (self.vspeed + 0.5 * self.last_ts * self.accel).max(0.0) }
    fn discont(&mut self) { self.vspeed = self.speed(); self.last_ts = 0.0; }
    pub fn last_turn(&self) -> f64 { self.turn_l.max(self.turn_r) }
    pub fn close_seg(&mut self) {
        if self.dist > self.tail_dist + 1e-7 {
            self.segs.push(Seg { a: self.tail, b: self.pos, d0: self.tail_dist, d1: self.dist, t0: self.tail_time, t1: self.time, net: 0 });
        }
        self.tail = self.pos; self.tail_dist = self.dist; self.tail_time = self.time;
    }
    /// Distances outside this range are no longer (or not yet) a wall at time `t`.
    pub fn live_range(&self, s: &Settings, t: f64) -> (f64, f64) {
        if !self.alive && s.walls_stay >= 0.0 && t > self.death_time + s.walls_stay + 0.2 { return (1.0, 0.0); }
        let mut lo = f64::MIN;
        if s.walls_length > 0.0 {
            let mut len = s.walls_length - self.rubber * s.rubber_wall_shrink;
            len -= (s.dist_shrink_off - self.dist).max(0.0) * s.dist_shrink;
            let ahead = if self.alive { self.speed() * (t - self.time).clamp(-1.0, 1.0) } else { 0.0 };
            lo = self.dist + ahead - len.max(0.0);
        }
        (lo, f64::MAX)
    }
}

pub struct World {
    pub set: Settings, pub axes: Vec<V2>, pub rim: Vec<(V2, V2)>, pub spawns: Vec<(V2, V2)>,
    pub cyc: Vec<Cycle>, pub ev: Vec<Ev>, pub lo: V2, pub hi: V2,
}

pub fn default_axes(n: usize) -> Vec<V2> {
    (0..n).map(|i| {
        let a = std::f64::consts::TAU * (n - i - 1) as f64 / n as f64;
        let z = |x: f64| if x.abs() < 1e-12 { 0.0 } else { x };
        v2(z(a.cos()), z(a.sin()))
    }).collect()
}

fn cut(o: V2, d: V2, a: V2, e: V2) -> Option<(f64, f64)> {
    let det = d.cross(e);
    if det.abs() < 1e-12 { return None; }
    let ao = a - o;
    let s = ao.cross(d) / det;
    if !(-1e-9..=1.0 + 1e-9).contains(&s) { return None; }
    Some((ao.cross(e) / det, s.clamp(0.0, 1.0)))
}

impl World {
    pub fn new(set: Settings) -> World {
        World { set, axes: default_axes(4), rim: vec![], spawns: vec![], cyc: vec![], ev: vec![], lo: v2(0.0, 0.0), hi: v2(1.0, 1.0) }
    }
    pub fn base_speed(&self) -> f64 { self.set.speed * self.set.speed_mult }
    pub fn winding(&self, d: V2) -> usize {
        let d = d.norm();
        (0..self.axes.len()).max_by(|&a, &b| self.axes[a].norm().dot(d).total_cmp(&self.axes[b].norm().dot(d))).unwrap_or(0)
    }
    pub fn turned(&self, w: usize, dir: i32) -> usize {
        let n = self.axes.len() as i32;
        (w as i32 + dir).rem_euclid(n) as usize
    }
    pub fn add(&mut self, mut c: Cycle) -> usize {
        c.wind = self.winding(c.dir); c.dir = self.axes[c.wind];
        self.cyc.push(c); self.cyc.len() - 1
    }

    /// First dangerous wall from `o` along `d`, at most `max` multiples of `d` away.
    pub fn ray(&self, me: usize, o: V2, d: V2, max: f64, time: f64) -> Option<Hit> {
        let mut best: Option<Hit> = None;
        let mut lim = max;
        for &(a, b) in &self.rim {
            if let Some((t, _)) = cut(o, d, a, b - a) {
                if t > 0.0 && t < lim { lim = t; best = Some(Hit { t, vec: b - a, who: RIM, dist: 0.0 }); }
            }
        }
        let e = o + d * max;
        let (x0, x1, y0, y1) = (o.x.min(e.x), o.x.max(e.x), o.y.min(e.y), o.y.max(e.y));
        for (i, c) in self.cyc.iter().enumerate() {
            let (lo, hi) = c.live_range(&self.set, time);
            if lo > hi { continue; }
            let mut test = |a: V2, b: V2, d0: f64, d1: f64| {
                if d1 < lo || a.x.max(b.x) < x0 || a.x.min(b.x) > x1 || a.y.max(b.y) < y0 || a.y.min(b.y) > y1 { return; }
                if let Some((t, s)) = cut(o, d, a, b - a) {
                    if t <= 0.0 || t >= lim { return; }
                    let p = d0 + (d1 - d0) * s;
                    // our own last corner touches us; rounding on the wire must not make it an obstacle
                    if i == me && p > c.tail_dist - if t < 0.05 { 1.0 } else { 0.01 } { return; }
                    if p < lo || c.holes.iter().any(|h| p > h.d0 && p < h.d1 && time >= h.time) { return; }
                    lim = t;
                    best = Some(Hit { t, vec: b - a, who: i as i32, dist: p });
                }
            };
            for s in &c.segs { test(s.a, s.b, s.d0, s.d1); }
            if i != me && c.dist > c.tail_dist { test(c.tail, c.pos, c.tail_dist, c.dist); }
        }
        best
    }
    fn dangerous(&self, h: &Hit, t: f64) -> bool {
        if h.who < 0 { return true; }
        let c = &self.cyc[h.who as usize];
        let (lo, hi) = c.live_range(&self.set, t);
        h.dist >= lo && h.dist <= hi && !c.holes.iter().any(|x| h.dist > x.d0 && h.dist < x.d1 && t >= x.time)
    }
    /// 0 rim, 1 own, 2 team, 3 enemy
    fn kind(&self, i: usize, who: i32) -> usize {
        if who < 0 { 0 } else if who as usize == i { 1 } else {
            let (a, b) = (self.cyc[i].team, self.cyc[who as usize].team);
            if a != 0 && a == b { 2 } else { 3 }
        }
    }

    fn rubber_values(&self, c: &Cycle) -> (f64, f64) {
        let s = &self.set;
        let mut max = s.rubber;
        let mut eff = 1.0;
        if max > 0.0 { eff = (max + c.ping * s.ping_rubber) / max } else { max += c.ping * s.ping_rubber }
        eff *= (c.vspeed / self.base_speed()).powf(s.rubber_timebased);
        (max, eff)
    }

    fn space_ahead(&self, i: usize, look: f64) -> (f64, Option<Hit>) {
        let (c, s) = (&self.cyc[i], &self.set);
        let mut mind = s.mind;
        let (max, _) = self.rubber_values(c);
        if max > 0.0 {
            mind += s.mind_reservoir * (1.0 - (c.rubber / max).min(1.0));
        }
        if s.mind_preparation > 0.0 {
            mind += s.mind_unprepared * s.mind_preparation / (s.mind_preparation + (c.time - c.last_turn()));
        }
        let Some(h) = self.ray(i, c.pos, c.dir, look + mind * 2.0 + 0.5, c.time) else { return (1e30, None) };
        let mut stop = mind + s.mind_ratio * h.vec.len();
        let room = (c.dist - c.tail_dist).max(0.0) + h.t;
        stop = stop.min(room * (1.0 - s.minadjust));
        stop += (c.pos.x.abs() + c.pos.y.abs()) * 2e-9;
        (h.t - stop, Some(h))
    }

    fn calc_accel(&mut self, i: usize) {
        let s = &self.set;
        let c = &self.cyc[i];
        let (m, base) = (s.speed_mult, self.base_speed());
        let (mut a, mut usage, mut res) = (0.0, 0.0, c.brake_res);
        if c.braking {
            if res > 0.0 { usage = s.brake_deplete; a -= s.brake * m } else { res = 0.0 }
        } else if res < 1.0 { usage = -s.brake_refill } else { res = 1.0 }
        a += (base - c.vspeed) * if c.vspeed <= base { s.decay_below } else { s.decay_above };
        let (mut wall, mut sling, mut own) = (0.0, true, false);
        for d in [1.0, -1.0] {
            let hit = self.ray(i, c.pos, c.dir.turn(v2(-1.0, d)), s.wall_near, c.time);
            match hit {
                Some(h) if h.vec.dot(c.dir).abs() > 0.9 * c.dir.dot(c.dir) => {
                    let mut w = m * s.accel * (1.0 / (h.t + s.accel_offset) - 1.0 / (s.wall_near + s.accel_offset));
                    let k = self.kind(i, h.who);
                    w *= [s.accel_rim, s.accel_self, s.accel_team, s.accel_enemy][k];
                    own |= k == 1;
                    wall += w;
                }
                _ => sling = false,
            }
        }
        if sling { wall *= if own { s.accel_slingshot } else { s.accel_tunnel } }
        let most = m * s.accel * (1.0 / s.accel_offset - 1.0 / (s.wall_near + s.accel_offset));
        let c = &mut self.cyc[i];
        c.wall_pull = if most > 0.0 { (wall / most).clamp(0.0, 1.0) } else { 0.0 };
        c.accel = a + wall; c.brake_use = usage; c.brake_res = res;
    }

    fn apply_accel(&mut self, i: usize, dt: f64) {
        let base0 = self.base_speed();
        let s = &self.set;
        let c = &mut self.cyc[i];
        let vt = 0.5 * (dt + c.last_ts);
        c.last_ts = dt;
        let decay = if c.vspeed < base0 { s.decay_below } else { s.decay_above };
        if decay * vt.max(dt) > 0.1 && dt > 1e-6 {
            let ext = c.accel - (base0 - c.vspeed) * decay;
            let base = base0 + ext / decay;
            c.vspeed = base + (c.vspeed - base) * (-decay * vt).exp();
            c.accel = (base - c.vspeed) * (1.0 - (-decay * dt * 0.5).exp()) / (0.5 * dt);
        } else { c.vspeed += c.accel * vt }
        let min = base0 * s.speed_min;
        let max = if s.speed_max > 0.0 { base0 * s.speed_max } else { (100.0 + base0) * 1e5 };
        if c.vspeed < min || c.vspeed > max { c.vspeed = hold(c.vspeed, min, max); c.accel = 0.0 }
    }

    pub fn turn_delay(&self, c: &Cycle) -> f64 {
        self.set.delay / self.set.speed_mult * (c.vspeed / self.base_speed()).powf(self.set.delay_timebased - 1.0)
    }
    pub fn next_turn(&self, i: usize, dir: i32) -> f64 {
        let c = &self.cyc[i];
        let d = self.turn_delay(c);
        let (same, other) = if dir > 0 { (c.turn_r, c.turn_l) } else { (c.turn_l, c.turn_r) };
        (same + d * self.set.delay_db).max(other + d)
    }

    fn vulnerable(&self, c: &Cycle) -> bool { !c.remote && c.time >= c.spawn_time + self.set.invulnerable }

    /// Advances one cycle to time `t`; true when it died. `rec` bits stop the
    /// step splitting from recursing more than once per cause.
    fn core(&mut self, i: usize, t: f64, calc: bool, rec: u8) -> bool {
        let ts = (t - self.cyc[i].time).clamp(-10.0, 10.0);
        if calc { self.calc_accel(i) }
        let (v0, a0, ts0, t0) = { let c = &self.cyc[i]; (c.vspeed, c.accel, c.last_ts, c.time) };
        {
            let c = &mut self.cyc[i];
            if rec & 1 == 0 && c.brake_res > 0.0 && c.brake_use > 0.0 && c.brake_res - ts * c.brake_use < 0.0 {
                let bt = t0 + c.brake_res / c.brake_use;
                if self.core(i, bt, false, rec | 1) { return true }
                let c = &mut self.cyc[i];
                c.discont(); c.brake_res = -1e-6;
                return self.core(i, t, true, rec | 1);
            }
        }
        self.apply_accel(i, ts);
        let split = |w: &mut World, at: f64, bit: u8| {
            let c = &mut w.cyc[i];
            c.vspeed = v0; c.accel = a0; c.last_ts = ts0;
            w.core(i, at, false, rec | bit) || w.core(i, t, true, rec | bit)
        };
        let s = &self.set;
        let c = &self.cyc[i];
        let mut step = c.vspeed * ts;
        let (granted, mut eff) = self.rubber_values(c);
        eff /= 1.0 + c.malus;
        if s.rubber_delay > 0.0 {
            let until = c.last_turn() + self.turn_delay(c) * s.rubber_delay;
            if t0 < until {
                eff *= s.rubber_delay_bonus;
                if t > until && rec & 2 == 0 { return split(self, until, 2) }
            }
        }
        let vuln = self.vulnerable(c);
        let mut rspeed = 1.0;
        let mut spent = 0.0;
        if (granted > c.rubber || !vuln) && s.rubber_speed > 0.0 && step > -1e-6 {
            if eff <= 0.0 { eff = 1e20 }
            let beta = ts * s.rubber_speed;
            let (f, need) = if beta > 0.001 { let f = 1.0 - (-beta).exp(); (f, step / f) } else { (beta, c.vspeed / s.rubber_speed) };
            let f = f.min(0.999);
            let need = need.max(step * 3.0);
            let (space, hit) = self.space_ahead(i, need);
            if let (true, Some(h)) = (space < need, hit) {
                let start = c.vspeed / s.rubber_speed;
                if space > start && rec & 4 == 0 {
                    let r = (space - start) / step;
                    if r > 1e-6 && r < 1.0 - 1e-6 { return split(self, t0 + (t - t0) * r, 4) }
                }
                if h.who >= 0 && t > t0 + 0.001 && rec & 8 == 0 && !self.dangerous(&h, t) {
                    let off = space.max(0.0) / c.speed().max(1e-6);
                    let (mut lo, mut hi) = (t0 + off, t + off);
                    while lo + 0.001 < hi { let m = 0.5 * (lo + hi); if self.dangerous(&h, m) { lo = m } else { hi = m } }
                    if hi - off > t0 && hi - off < t { return split(self, hi - off, 8) }
                }
                let rstep = (space * f).min(step);
                step = step.max(0.0);
                let mut needed = (step - rstep).max(0.0);
                let avail = (granted - c.rubber) * eff;
                if needed > avail && vuln {
                    let r = avail / needed;
                    if r > 0.01 && r < 0.99 && t - t0 > 0.001 && rec & 16 == 0 { return split(self, t0 + (t - t0) * r, 16) }
                    needed = avail;
                }
                if [s.dep_rim, s.dep_self, s.dep_team, s.dep_enemy][self.kind(i, h.who)] { spent = needed / eff }
                rspeed = if step > 0.0 { (1.0 - needed / step).max(0.0) } else { (space / need).max(0.0) };
                step = (step - needed).max(0.0);
            }
        }
        if step < 0.0 { step = step.max(-(c.dist - c.tail_dist)) }
        // crossing a wall now means there was no rubber left to stop
        let mut died = false;
        if step > 0.0 && c.alive {
            if let Some(h) = self.ray(i, c.pos, c.dir, step + 1e-9, t) {
                step = (h.t - 1e-4).max(0.0);
                died = vuln;
            }
        }
        let (rt, mt) = (s.rubber_time, s.malus_time);
        let c = &mut self.cyc[i];
        c.rubber_speed = rspeed;
        let mut empty = c.rubber + spent > granted;
        c.rubber = if c.remote { (c.rubber + spent).min(granted.max(0.0)) } else { c.rubber + spent };
        c.pos += c.dir * step;
        c.dist += step;
        c.time = t;
        if rt > 0.0 { c.rubber /= 1.0 + ts.max(0.0) / rt }
        empty |= c.rubber >= granted;
        c.deplete = if !empty { 0.0 } else if c.deplete > 0.0 { c.deplete } else { t };
        if mt > 0.0 { c.malus /= 1.0 + ts.max(0.0) / mt }
        c.brake_res = (c.brake_res - c.brake_use * ts).clamp(0.0, 1.0);
        died
    }

    /// Turns now. The caller makes sure the turn delay has passed.
    pub fn do_turn(&mut self, i: usize, dir: i32) {
        let wind = self.turned(self.cyc[i].wind, dir);
        let nd = self.axes[wind];
        let (m, base) = (self.set.speed_mult, self.set.wall_near);
        let s = &self.set;
        let mut boost = (1.0, 0.0);
        if [s.boost_rim, s.boost_self, s.boost_team, s.boost_enemy].iter().any(|x| *x != 0.0)
            || [s.boostf_rim, s.boostf_self, s.boostf_team, s.boostf_enemy].iter().any(|x| *x != 1.0) {
            let c = &self.cyc[i];
            if let Some(h) = self.ray(i, c.pos, nd * -1.0, base, c.time) {
                let near = 1.0 / (base + s.accel_offset);
                let f = (1.0 / (h.t + s.accel_offset) - near) / (1.0 / s.accel_offset - near);
                let k = self.kind(i, h.who);
                boost = (1.0 + ([s.boostf_rim, s.boostf_self, s.boostf_team, s.boostf_enemy][k] - 1.0) * f,
                         [s.boost_rim, s.boost_self, s.boost_team, s.boost_enemy][k] * m * f);
            }
        }
        let (tf, mal) = (s.turn_factor, s.malus_turn);
        let c = &mut self.cyc[i];
        c.close_seg();
        c.turns = c.turns.max(1).wrapping_add(1);
        c.discont();
        c.vspeed = c.vspeed * tf * boost.0 + boost.1;
        c.malus += mal;
        c.rubber_speed = 1.0;
        c.wind = wind; c.dir = nd; c.turn_pos = c.pos;
        if dir > 0 { c.turn_r = c.time } else { c.turn_l = c.time }
    }

    /// A key press: turn at once if the delay allows, else remember it.
    pub fn press(&mut self, i: usize, dir: i32) {
        let mem = self.set.turn_memory.max(0) as usize + 1;
        let Some(c) = self.cyc.get(i).filter(|c| c.alive) else { return };
        // the turn that happens right away does not take up memory
        let free = c.pending.front().is_some_and(|d| self.next_turn(i, *d) <= c.time) as usize;
        let c = &mut self.cyc[i];
        // opposite turns cancel each other only when the memory is full; before that both are ridden
        if c.pending.len() >= mem + free && c.pending.back() == Some(&-dir) { c.pending.pop_back(); } else { c.pending.push_back(dir); }
    }
    pub fn set_brake(&mut self, i: usize, b: bool) { let c = &mut self.cyc[i]; if c.braking != b { c.discont(); c.braking = b } }

    fn steps(&mut self, i: usize, t: f64) -> bool {
        let t0 = self.cyc[i].time;
        let n = (((t - t0).abs() / 0.1) as i32).clamp(0, 20) + 1;
        for k in 1..=n { if self.core(i, t0 + (t - t0) * k as f64 / n as f64, true, 0) { return true } }
        false
    }

    /// Simulates a cycle up to `t`, performing remembered turns on the way.
    /// `on_turn` runs right after each turn, so the client can report it.
    pub fn advance(&mut self, i: usize, t: f64, on_turn: &mut dyn FnMut(&World, usize)) {
        if !self.cyc[i].alive { return }
        while let Some(&d) = self.cyc[i].pending.front() {
            let nt = self.next_turn(i, d);
            if nt > t { break }
            if nt > self.cyc[i].time && self.steps(i, nt) { self.die(i); return }
            self.cyc[i].pending.pop_front();
            self.do_turn(i, d);
            self.ev.push(Ev::Turn(i));
            on_turn(self, i);
        }
        if t > self.cyc[i].time && self.steps(i, t) { self.die(i) }
    }
    /// For syncs: simulate without remembered turns.
    pub fn coast(&mut self, i: usize, t: f64) { if self.cyc[i].alive && t > self.cyc[i].time { self.steps(i, t); } }
    /// The same in steps of 5 ms, for what we ride again after a correction: those are the original's at 2,000 frames
    /// a second (SYNC_FF). In long steps the rubber recovers too much, and we forget when it ran out.
    pub fn coast_finely(&mut self, i: usize, t: f64) {
        let from = self.cyc[i].time;
        // equal steps: a last one of no length would look like a moment without need for rubber
        let n = ((t - from) / 0.005).ceil();
        for k in 1..=n as i32 { if self.cyc[i].alive { self.steps(i, from + (t - from) * k as f64 / n); } }
    }

    pub fn die(&mut self, i: usize) {
        let r = self.set.explosion;
        if !self.cyc[i].alive { return }
        // look before the explosion removes the evidence
        let killer = { let c = &self.cyc[i]; self.ray(i, c.pos, c.dir, 0.5, c.time).map_or(-2, |h| h.who) };
        let c = &mut self.cyc[i];
        c.killer = killer;
        c.close_seg();
        c.alive = false; c.death_time = c.time;
        let (p, col, t) = (c.pos, c.color, c.time);
        self.ev.push(Ev::Crash(p, col));
        if r <= 0.0 { return }
        // the explosion eats the walls around it, growing for a moment (gExplosion.cpp). A server tells us
        // about the holes in finished walls only: those in a line still being drawn are ours to make
        for c in &mut self.cyc {
            let tail = Seg { a: c.tail, b: c.pos, d0: c.tail_dist, d1: c.dist, t0: c.tail_time, t1: c.time, net: 0 };
            for s in c.segs.iter().chain(std::iter::once(&tail)).filter(|s| s.net == 0) {
                let e = s.b - s.a;
                let l = e.len();
                if l < 1e-9 { continue }
                let u = e * (1.0 / l);
                let m = (p - s.a).dot(u);
                let off = ((p - s.a) - u * m).dot((p - s.a) - u * m);
                for n in 1..=5 {
                    let (q, t) = (r * r * n as f64 / 5.0 - off, t + 0.04 * (n - 1) as f64);
                    if q <= 0.0 { continue }
                    // what is built later stands
                    let old = if t < s.t1 { l * (t - s.t0) / (s.t1 - s.t0) } else { l };
                    let (a, b) = ((m - q.sqrt()).max(0.0), (m + q.sqrt()).min(old));
                    if a < b { let k = (s.d1 - s.d0) / l; c.holes.push(Hole { d0: s.d0 + a * k - 1e-6, d1: s.d0 + b * k + 1e-6, time: t }) }
                }
            }
        }
    }

    pub fn bounds(&mut self) {
        let (mut lo, mut hi) = (v2(1e9, 1e9), v2(-1e9, -1e9));
        for (a, b) in &self.rim { for p in [a, b] { lo = v2(lo.x.min(p.x), lo.y.min(p.y)); hi = v2(hi.x.max(p.x), hi.y.max(p.y)); } }
        if lo.x > hi.x { lo = v2(-100.0, -100.0); hi = v2(100.0, 100.0) }
        self.lo = lo; self.hi = hi;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world() -> World {
        let mut w = World::new(Settings::default());
        let p = [v2(0.0, 0.0), v2(0.0, 500.0), v2(500.0, 500.0), v2(500.0, 0.0), v2(0.0, 0.0)];
        w.rim = p.windows(2).map(|q| (q[0], q[1])).collect();
        w
    }
    fn run(w: &mut World, i: usize, to: f64, hz: f64) {
        while w.cyc[i].alive && w.cyc[i].time < to - 1e-9 { let t = (w.cyc[i].time + 1.0 / hz).min(to); w.advance(i, t, &mut |_, _| {}); }
    }
    #[test] fn axes_turn_right_is_clockwise() {
        let w = world();
        let up = w.winding(v2(0.0, 1.0));
        assert_eq!(w.axes[w.turned(up, 1)], v2(1.0, 0.0));
        assert_eq!(w.axes[w.turned(up, -1)], v2(-1.0, 0.0));
    }
    #[test] fn settles_at_base_speed() {
        let mut w = world(); let i = w.add(Cycle::new(v2(250.0, 10.0), v2(0.0, 1.0), 0.0, 20.0));
        run(&mut w, i, 4.0, 60.0);
        assert!((w.cyc[i].speed() - 30.0).abs() < 0.01, "{}", w.cyc[i].speed());
    }
    #[test] fn result_hardly_depends_on_frame_rate() {
        let mut out = vec![];
        for hz in [30.0, 60.0, 144.0, 500.0] {
            let mut w = world(); let i = w.add(Cycle::new(v2(250.0, 10.0), v2(0.0, 1.0), 0.0, 20.0));
            w.press(i, 1); w.press(i, 1); run(&mut w, i, 3.0, hz);
            out.push(w.cyc[i].pos.y);
        }
        for y in &out { assert!((y - out[3]).abs() < 0.15, "{out:?}"); }
    }
    #[test] fn rubber_delays_the_crash_by_about_its_length() {
        let mut w = world(); let i = w.add(Cycle::new(v2(250.0, 440.0), v2(0.0, 1.0), 0.0, 30.0));
        run(&mut w, i, 10.0, 60.0);
        let c = &w.cyc[i];
        assert!(!c.alive);
        // 60 m at 30 m/s is 2 s; one metre of rubber buys 1/30 s more (plus slack for the approach)
        assert!(c.death_time > 2.0 && c.death_time < 2.2, "{}", c.death_time);
        assert!(c.pos.y < 500.0);
    }
    #[test] fn turn_in_time_keeps_you_alive_and_grinding_speeds_you_up() {
        let mut w = world(); let i = w.add(Cycle::new(v2(250.0, 100.0), v2(0.0, 1.0), 0.0, 30.0));
        let j = w.add(Cycle::new(v2(100.0, 200.0), v2(1.0, 0.0), 0.0, 30.0));
        run(&mut w, j, 9.0, 60.0); // a wall along y=200
        run(&mut w, i, 3.33, 240.0);
        w.press(i, 1); run(&mut w, i, 6.0, 60.0);
        assert!(w.cyc[i].alive, "died at {}", w.cyc[i].death_time);
        assert!(w.cyc[i].speed() > 32.0, "{}", w.cyc[i].speed());
    }
    #[test] fn the_wall_owner_is_known_after_the_crash() {
        let mut w = world(); let i = w.add(Cycle::new(v2(250.0, 150.0), v2(0.0, 1.0), 0.0, 30.0));
        let j = w.add(Cycle::new(v2(200.0, 200.0), v2(1.0, 0.0), -5.0, 30.0));
        run(&mut w, j, 1.0, 60.0); run(&mut w, i, 4.0, 60.0);
        assert!(!w.cyc[i].alive); assert_eq!(w.cyc[i].killer, j as i32);
        assert!(!w.cyc[j].holes.is_empty());
    }
    #[test] fn a_corner_that_is_slightly_off_does_not_hold_us() {
        // what is left after a server update: our own last wall, a little displaced
        let mut w = world(); let i = w.add(Cycle::new(v2(250.0, 100.0), v2(1.0, 0.0), 0.0, 30.0));
        let c = &mut w.cyc[i]; c.dist = 50.03; c.tail_dist = 50.03; c.remote = true;
        c.segs.push(Seg { a: v2(250.00001, 50.0), b: v2(250.00001, 100.00001), d0: 0.0, d1: 50.0, t0: 0.0, t1: 0.0, net: 0 });
        w.coast(i, 1.0);
        assert!(w.cyc[i].pos.x > 278.0, "{}", w.cyc[i].pos.x);
    }
    #[test] fn double_turn_waits_for_the_delay() {
        let mut w = world(); let i = w.add(Cycle::new(v2(250.0, 100.0), v2(0.0, 1.0), 0.0, 30.0));
        w.press(i, 1); w.press(i, 1); run(&mut w, i, 0.05, 100.0);
        assert_eq!(w.cyc[i].turns, 2); run(&mut w, i, 0.2, 100.0);
        assert_eq!(w.cyc[i].turns, 3);
        assert!((w.cyc[i].turn_r - 0.1).abs() < 1e-6);
    }
    #[test] fn quick_left_right_rides_both_turns() {
        let mut w = world(); let i = w.add(Cycle::new(v2(250.0, 100.0), v2(0.0, 1.0), 0.0, 30.0));
        // left, right and left again within one frame: none is lost and the order stays
        for d in [-1, 1, -1] { w.press(i, d) }
        run(&mut w, i, 0.05, 100.0); assert_eq!((w.cyc[i].turns, w.cyc[i].dir), (2, v2(-1.0, 0.0)));
        run(&mut w, i, 0.15, 100.0); assert_eq!((w.cyc[i].turns, w.cyc[i].dir), (3, v2(0.0, 1.0)));
        run(&mut w, i, 0.35, 100.0); assert_eq!((w.cyc[i].turns, w.cyc[i].dir), (4, v2(-1.0, 0.0)));
        // memory full (three and one more): now an opposite press takes the last one back
        w.press(i, 1); run(&mut w, i, 0.36, 100.0);
        for _ in 0..4 { w.press(i, 1) }
        assert_eq!(w.cyc[i].pending.len(), 4); w.press(i, -1); assert_eq!(w.cyc[i].pending.len(), 3);
    }
    #[test] fn wall_length_and_holes_open_the_way() {
        let mut w = world(); w.set.walls_length = 50.0;
        let j = w.add(Cycle::new(v2(100.0, 200.0), v2(1.0, 0.0), 0.0, 30.0));
        run(&mut w, j, 5.0, 60.0);
        let t = w.cyc[j].time;
        assert!(w.ray(9, v2(110.0, 190.0), v2(0.0, 1.0), 20.0, t).is_none());
        assert!(w.ray(9, v2(230.0, 190.0), v2(0.0, 1.0), 20.0, t).is_some());
    }
    #[test] fn an_explosion_opens_a_line_still_being_drawn() {
        let mut w = world(); w.set.explosion = 2.0;
        // a server's players: one straight on, one that ends beside its line
        let (a, b) = (w.add(Cycle::new(v2(100.0, 200.0), v2(1.0, 0.0), 0.0, 30.0)), w.add(Cycle::new(v2(150.0, 100.0), v2(0.0, 1.0), 0.0, 30.0)));
        for i in [a, b] { w.cyc[i].remote = true }
        w.set.accel = 0.0; w.set.accel_enemy = 0.0;
        w.coast(a, 4.0); w.coast(b, 3.3);
        let at = w.cyc[b].pos;
        w.die(b);
        assert!((at.y - 199.0).abs() < 0.2, "{}", at.y);
        let open = |x: f64, t: f64| w.ray(9, v2(x, 195.0), v2(0.0, 1.0), 10.0, t).is_none();
        assert!(!open(150.0, 3.29) && open(150.0, 3.31) == false && open(150.0, 3.5) && open(151.5, 3.5) && !open(152.5, 3.5));
        // the same gap is there to be seen
        let gap = crate::scene::pieces(&w, a, 4.0);
        assert!(gap.len() == 2 && gap[1].2 - gap[0].3 > 3.0, "{gap:?}");
    }
    #[test] fn walls_grow_up_to_the_offset() {
        let mut c = Cycle::new(v2(0.0, 0.0), v2(1.0, 0.0), 0.0, 30.0);
        let mut s = Settings { walls_length: 400.0, dist_shrink: 1.0, dist_shrink_off: 300.0, ..Default::default() };
        c.dist = 500.0; assert_eq!(c.live_range(&s, 0.0).0, 100.0);
        c.dist = 200.0; assert_eq!(c.live_range(&s, 0.0).0, -100.0);
        s.dist_shrink = 0.0; assert_eq!(c.live_range(&s, 0.0).0, -200.0);
    }
    #[test] fn brake_runs_dry() {
        let mut w = world(); let i = w.add(Cycle::new(v2(250.0, 10.0), v2(0.0, 1.0), 0.0, 30.0));
        w.set_brake(i, true); run(&mut w, i, 0.9, 60.0);
        assert!(w.cyc[i].speed() < 26.0); run(&mut w, i, 3.0, 60.0);
        assert!(w.cyc[i].speed() > 29.0, "{}", w.cyc[i].speed());
    }
}
