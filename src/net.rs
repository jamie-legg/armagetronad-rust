//! A client for Armagetron Advanced 0.2.8/0.2.9 servers.
use crate::{cfg::say as tell, local::{blend, Say}, login::*, map, math::*, scene::valid, settings::*, sim::*, text::{hex, plain}, wire::*};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;

#[derive(PartialEq, Clone, Debug)]
pub enum Phase { Login, Play, Over(Why, String) }
/// How it ended, and what the server said about it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Why { Timeout, Denied, Late, Lost, Ended }

#[derive(Clone, Default)]
pub struct Player { pub name: String, pub rgb: [u16; 3], pub score: i32, pub ping: f64, pub team: u16, pub chat: bool, pub spectating: bool, pub gone: bool, pub ai: bool }
#[derive(Clone, Default)]
pub struct Team { pub name: String, pub rgb: [u16; 3], pub score: i32 }
#[derive(Clone, Copy, Default)]
pub struct Zone { pub id: u16, pub color: [f32; 3], pub t0: f64, pub x: (f64, f64), pub y: (f64, f64), pub r: (f64, f64), pub rot: (f64, f64) }
impl Zone {
    pub fn at(f: (f64, f64), t: f64) -> f64 { f.0 + f.1 * t }
    pub fn pos(&self, t: f64) -> V2 { v2(Self::at(self.x, t - self.t0), Self::at(self.y, t - self.t0)) }
    pub fn radius(&self, t: f64) -> f64 { Self::at(self.r, t - self.t0) }
}
#[derive(Clone, Copy)]
struct NetWall { cycle: u16, beg: V2, d0: f64, t0: f64, prelim: bool, end: V2, t1: f64, grid: bool, done: bool }
struct Dest { id: u16, pos: V2, time: f64, turn: i32, braking: bool, wind: usize }
/// A poll of the server; `gone` once it is decided.
pub struct Vote { pub id: u16, pub text: String, pub more: String, pub gone: bool, at: f64 }
/// The player's own settings that concern the server or the chat.
#[derive(Clone, PartialEq)]
pub struct Mine { pub user: String, pub auto: bool, pub stealth: bool, pub charity: u16, pub each: i32, pub name_team: bool, pub rate: u16, pub predict: bool, pub quiet: bool, pub bright: bool }
impl Default for Mine { fn default() -> Mine { Mine { user: String::new(), auto: false, stealth: false, charity: 100, each: 1, name_team: false, rate: 512, predict: true, quiet: false, bright: false } } }
impl Mine {
    pub fn read(c: &crate::cfg::Cfg) -> Mine {
        Mine { user: c.s("USER_1").into(), auto: c.b("AUTO_LOGIN_1"), stealth: c.b("STEALTH_1"), charity: c.i("PING_CHARITY").clamp(0, 300) as u16, each: c.i("FAV_NUM_PER_TEAM_PLAYER_1"), name_team: c.b("NAME_TEAM_AFTER_PLAYER_1"),
            rate: c.i("MAX_IN_RATE").clamp(3, 512) as u16, predict: c.b("PREDICT_OBJECTS"), quiet: c.b("SILENCE_ENEMIES"), bright: c.b("HIGHLIGHT_NAME") }
    }
}
struct Sent { id: u16, desc: u16, data: Vec<u16>, first: f64, wait: f64, again: f64, n: i32, packet: u32, twin: bool }

#[derive(Default, Clone, Copy, Debug)]
pub struct Stats { pub syncs: u32, pub worst_fix: f64, pub sum_fix: f64, pub turns: u32, pub walls: u32, pub rounds: u32, pub resent: u32, pub deaths: u32, pub holes: u32, pub foreseen: u32 }

pub struct Client {
    sock: UdpSocket, addr: SocketAddr, t0: Instant,
    pub phase: Phase, me: u16, next_id: u16, last_rx: f64, next_login: f64, start: f64, joined: f64, salt: [u16; 8],
    unacked: Vec<Sent>, acks: Vec<u16>, high: u16, recent: VecDeque<u16>, packet: Vec<u16>,
    pub ping: f64, pg: Ping,
    ids: VecDeque<u16>, asked: f64,
    state: u16, state_next: u16, clock: Option<(f64, f64)>, synced: Option<f64>, count: i32, fetching: Option<Receiver<Result<String, String>>>, remap: bool,
    pub players: BTreeMap<u16, Player>, pub teams: BTreeMap<u16, Team>, pub zones: Vec<Zone>,
    kinds: BTreeMap<u16, u16>, sync_ids: BTreeMap<u16, u32>, wide: Wide, walls: BTreeMap<u16, NetWall>, wall_holes: BTreeMap<u16, Vec<Hole>>, dests: VecDeque<Dest>,
    pub my_player: u16, pub name: String, pub color: [u16; 3],
    pub out: Vec<Say>, pub team_name: String, pub spectator: bool, pub chatting: bool, told: String, tail: String, ordered: BTreeMap<String, (u32, String)>, count_ids: u32, doubt: bool, traffic: ([u32; 2], [u32; 2], Option<f64>), /// when set, this is a call to a master server: the servers it names
    pub list: Option<Vec<(String, u16)>>,
    pub world: World, pub stats: Stats,
    pub my: Mine, version: i32, told_user: Option<String>, pub ask: Option<Request>, pub votes: Vec<Vote>, pub muted: BTreeSet<u16>, pub ended: bool,
    ticks: Avg, steady: Avg, base: f64, last_poll: f64, frame: f64, lag: Lag,
}

/// Weighted average that forgets.
#[derive(Default)]
struct Avg { w: f64, s: f64, q: f64, w2: f64 }
impl Avg {
    fn add(&mut self, v: f64, w: f64) { self.w += w; self.s += w * v; self.q += w * v * v; self.w2 += w * w }
    fn fade(&mut self, d: f64) { let f = 1.0 / (1.0 + d); self.w *= f; self.s *= f; self.q *= f; self.w2 *= f * f }
    fn mean(&self) -> f64 { if self.w > 0.0 { self.s / self.w } else { 0.0 } }
    /// How far the values are spread.
    fn var(&self) -> f64 { if self.w > 0.0 { let m = self.mean(); (self.q / self.w - m * m).max(0.0) } else { 0.0 } }
    /// How uncertain the average itself is.
    fn doubt(&self) -> f64 {
        if self.w <= 0.0 { return 0.0 }
        let d = self.w * self.w - self.w2;
        if d > 1e-9 * self.w * self.w { self.var() * self.w2 / d } else { 1e3 }
    }
}
/// How long a message takes there and back, seen over three spans of time, and how many get lost (nNetwork.cpp).
struct Ping { snail: Avg, slow: Avg, fast: Avg, loss: Avg }
impl Ping {
    fn new() -> Ping {
        let mut p = Ping { snail: Avg::default(), slow: Avg::default(), fast: Avg::default(), loss: Avg::default() };
        p.add(1.0, 1e-6); p.add(0.0, 1e-6); p.loss.add(0.1, 10.0);
        p
    }
    fn add(&mut self, v: f64, w: f64) { for a in [&mut self.snail, &mut self.slow, &mut self.fast] { a.add(v, w) } }
    fn step(&mut self, dt: f64) {
        for (a, most, k) in [(&mut self.snail, 100.0, 0.02), (&mut self.slow, 30.0, 0.2), (&mut self.fast, 10.0, 2.0)] { if a.w > most { a.fade(dt * k) } }
        self.loss.fade(dt * 0.02);
    }
    /// The steadiest average, unless a quicker one says something clearly different; rather a bit too much than too little.
    fn get(&self) -> f64 {
        if self.snail.w < 1e-5 { return 0.1 }
        let var = self.snail.var().min(self.slow.var()).min(self.fast.var()).min(1.0);
        let mut p = self.snail.mean();
        for a in [&self.slow, &self.fast] { let v = a.mean(); if (v - p) * (v - p) > var { p = v.min(p * 2.0) } }
        p + var.sqrt() * 1.5
    }
}
/// The server tells us when our turns arrive late; we then run a little ahead, as the original does.
#[derive(Default)]
struct Lag { last: f64, slow: f64, fast: f64, smooth: f64 }
impl Lag {
    fn report(&mut self, lag: f64, weight: f64, t: f64) {
        let lag = lag.min(0.1);
        if weight > 1.0 { self.last = t }
        self.fast = self.smooth + lag * weight.min(1.0);
        self.slow = self.slow.min(self.smooth) + lag * (weight * 0.2).min(1.0);
    }
    fn step(&mut self, dt: f64, t: f64) {
        self.fast = self.fast.max(self.slow);
        self.smooth = (self.smooth + 0.2 * dt.min(0.5)).min(self.fast);
        if t - self.last > 30.0 { self.slow *= 30.0 / (30.0 + dt) }
        if t - self.last > 2.0 { self.fast *= 2.0 / (2.0 + dt) }
    }
}

/// Every setting a server can order, its kind on the wire (F real, I int, B and U one word, S text) and the value before that.
const ORDERS: &str = include_str!("net.txt");
fn orders() -> impl Iterator<Item = (&'static str, u8, &'static str)> { ORDERS.lines().filter_map(|l| { let mut w = l.splitn(3, ' '); Some((w.next()?, w.next()?.as_bytes()[0], w.next()?)) }) }
/// A number as C++ prints it: six digits at most.
pub fn six(x: f64) -> String {
    if x == 0.0 || !x.is_finite() { return "0".into() }
    let s = format!("{x:.5e}");
    let (m, e) = s.split_once('e').unwrap();
    let e: i32 = e.parse().unwrap_or(0);
    let cut = |s: &str| if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() };
    if (-4..6).contains(&e) { cut(&format!("{x:.*}", (5 - e) as usize)) } else { format!("{}e{}{:02}", cut(m), if e < 0 { '-' } else { '+' }, e.abs()) }
}
/// The settings an arena is made from.
const ARENA: [&str; 5] = ["MAP_FILE", "MAP_URI", "RESOURCE_REPOSITORY_SERVER", "REAL_ARENA_SIZE_FACTOR", "ARENA_AXES"];
fn after(a: u16, b: u16) -> bool { let d = a.wrapping_sub(b); d > 0 && d < 10000 }

/// Message numbers are 16 bits and wrap every 65536 messages, minutes on a full server. What must be
/// told apart for longer, which update of a player is the newest, needs the wraps counted: each quarter
/// of the numbers moves the next one on (nMessageIDExpander).
struct Wide([u32; 4]);
impl Wide {
    fn new() -> Self { Wide([0, 1 << 14, 2 << 14, 3 << 14]) }
    fn grow(&mut self, id: u16) -> u32 {
        let q = (id >> 14) as usize;
        self.0[(q + 1) & 3] = self.0[q].wrapping_add(1 << 14);
        self.0[q] | id as u32
    }
}
/// sn_Update: is this newer than the last one? 0 is "none yet".
fn newer(old: &mut u32, n: u32) -> bool {
    let new = *old == 0 || (old.wrapping_sub(n) as i32) < 0;
    if new { *old = n }
    new
}

impl Client {
    pub fn address(&self) -> String { self.addr.to_string() }
    pub fn connect(server: &str, name: &str, color: [u16; 3]) -> Result<Client, String> {
        let s = server.trim();
        let full = if s.contains(':') { s.to_string() } else { format!("{s}:4534") };
        let addr = full.to_socket_addrs().map_err(|e| format!("cannot find {s}: {e}"))?.find(|a| a.is_ipv4()).ok_or("no IPv4 address")?;
        let sock = UdpSocket::bind(if addr.ip().is_loopback() { "127.0.0.1:0" } else { "0.0.0.0:0" }).map_err(|e| e.to_string())?;
        sock.set_nonblocking(true).map_err(|e| e.to_string())?;
        let mut r = Rng::new();
        // what a server does not mention stays as the original starts with, not as a game of our own does
        let mut set = Settings::default();
        for (n, _, v) in orders() { match set.slot(n) { Some(Slot::F(f)) => *f = v.parse().unwrap_or(*f), Some(Slot::I(f)) => *f = v.parse().unwrap_or(*f), Some(Slot::B(f)) => *f = v == "1", _ => {} } }
        Ok(Client {
            sock, addr, t0: Instant::now(), phase: Phase::Login, me: 0, next_id: 17, last_rx: 0.0, next_login: 0.0, start: 0.0, joined: 0.0,
            salt: std::array::from_fn(|_| r.u() as u16),
            unacked: vec![], acks: vec![], high: 0, recent: VecDeque::new(), packet: vec![], ping: 0.1, pg: Ping::new(),
            ids: VecDeque::new(), asked: -9.0, state: 0, state_next: 0, clock: None, synced: None, count: 0, fetching: None, remap: false,
            players: BTreeMap::new(), teams: BTreeMap::new(), zones: vec![], kinds: BTreeMap::new(), sync_ids: BTreeMap::new(), wide: Wide::new(), walls: BTreeMap::new(),
            wall_holes: BTreeMap::new(), dests: VecDeque::new(), my_player: 0, name: name.into(), color,
            out: vec![], team_name: String::new(), spectator: false, chatting: false, told: String::new(), tail: String::new(), list: None, world: World::new(set), ordered: BTreeMap::new(), count_ids: 0, doubt: false, traffic: ([0; 2], [0; 2], None), stats: Stats::default(),
            ticks: Avg::default(), steady: Avg::default(), base: 0.0, last_poll: 0.0, frame: 0.0, lag: Lag::default(),
            my: Mine::default(), version: 0, told_user: None, ask: None, votes: vec![], muted: BTreeSet::new(), ended: false,
        })
    }
    pub fn me(&self) -> u16 { self.me }
    /// Where every player and the end of the wall behind them is drawn, for tests.
    pub fn trace(&self, o: &mut impl std::io::Write) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
        for (i, c) in self.world.cyc.iter().enumerate().filter(|c| c.1.alive) {
            let (p, side) = (c.pos + c.offset, c.dir.turn(v2(0.0, 1.0)));
            let b = c.tail + side * (p - c.tail).dot(side);
            let _ = writeln!(o, "{t:.5} {:.4} {} {} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.4} {:.4}", self.now(), c.id, (Some(i) == self.mine()) as u8, p.x, p.y, c.dir.x, c.dir.y, b.x, b.y, p.x, p.y, self.ping, c.lag.1);
        }
    }
    /// The server has told us of its game.
    pub fn riding(&self) -> bool { self.state == 50 }
    /// The server has numbered the things we may make: the first half of the way in.
    pub fn known(&self) -> bool { self.count_ids > 0 }
    pub fn seen(&self) -> bool { self.state_next != 0 }
    pub fn real(&self) -> f64 { self.t0.elapsed().as_secs_f64() }
    /// Current game time; negative while the round counts down.
    pub fn now(&self) -> f64 { self.clock.map_or(-5.0, |(off, sp)| self.real() * sp + off + self.lag.smooth + self.world.set.lag_offset) }
    /// Our cycle: the newest. After a respawn the wreck of the last one is still in the list.
    pub fn mine(&self) -> Option<usize> { if self.my_player == 0 { None } else { self.world.cyc.iter().rposition(|c| c.player == self.my_player) } }

    fn raw(&mut self, desc: u16, id: u16, data: &[u16]) {
        if self.packet.len() + data.len() + 4 > 150 { self.flush() }
        self.packet.extend([desc, id, data.len() as u16]);
        self.packet.extend(data);
    }
    fn flush(&mut self) {
        if self.packet.is_empty() { return }
        self.packet.push(self.me);
        let b: Vec<u8> = self.packet.iter().flat_map(|w| w.to_be_bytes()).collect();
        let _ = self.sock.send_to(&b, self.addr);
        self.traffic.0[0] += 1; self.traffic.0[1] += b.len() as u32 + 32;
        self.packet.clear();
    }
    fn send(&mut self, desc: u16, data: Vec<u16>) -> u16 {
        let id = self.next_id;
        self.next_id = if id >= 65000 { 17 } else { id + 1 };
        self.raw(desc, id, &data);
        let t = self.real();
        let wait = (self.ping + self.pg.snail.doubt().sqrt()).clamp(0.01, 1.0);
        self.unacked.push(Sent { id, desc, data, first: t, wait, again: t + wait * (1.0 + 0.2 * 0.003 / (self.lost() + 0.003)) + 0.01, n: 0, packet: self.traffic.0[0], twin: false });
        id
    }
    /// The part of our messages that gets lost.
    fn lost(&self) -> f64 { self.pg.loss.mean().max(0.0) }
    fn flush_acks(&mut self) {
        let a = std::mem::take(&mut self.acks);
        for c in a.chunks(100) { self.raw(1, 0, c) }
    }
    pub fn chat(&mut self, s: &str) {
        if self.my_player == 0 { return }
        let mut d = vec![self.my_player]; put_str(&mut d, &s.chars().take(1000).collect::<String>());
        self.send(200, d);
    }
    pub fn quit(&mut self) {
        for _ in 0..3 { self.raw(7, 0, &[self.me]); self.flush() }
    }

    fn login(&mut self) {
        let mut d = vec![self.my.rate, 0];
        put_int(&mut d, 0); put_int(&mut d, 18);
        put_str(&mut d, ", md5, bmd5, sha1");
        d.extend(self.salt);
        self.raw(11, 0, &d);
    }

    pub fn poll(&mut self) {
        if let Phase::Over(..) = self.phase { return }
        let t = self.real();
        self.pace(t - self.last_poll); self.last_poll = t;
        if self.phase == Phase::Login && t >= self.next_login { self.next_login = t + if self.next_login == 0.0 { 0.05 } else { 0.25 }; self.login() }
        let mut b = [0u8; 4096];
        for _ in 0..500 {
            let (n, from) = match self.sock.recv_from(&mut b) {
                Ok(x) => x,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => continue, // Windows reports ICMP "port unreachable" here
            };
            if from != self.addr { continue }
            self.last_rx = t;
            self.traffic.1[0] += 1; self.traffic.1[1] += n as u32 + 32;
            let (msgs, _) = split(&b[..n]);
            for (desc, id, data) in msgs { self.message(desc, id, &data) }
        }
        let quiet = t - self.last_rx.max(self.start);
        if self.phase == Phase::Login { if t > 5.0 { self.phase = Phase::Over(Why::Timeout, String::new()) } }
        else if quiet > 30.0 { self.phase = Phase::Over(Why::Lost, String::new()) }
        else if t > 35.0 && self.list.is_none() && !self.seen() { self.phase = Phase::Over(Why::Late, String::new()) }
        if self.phase == Phase::Play { self.run() }
        self.flush_acks();
        // what was not confirmed in time goes out again; on a bad line everything is sent more than once (nWaitForAck::Resend)
        let mut again = vec![];
        let (lost, busy, packet) = (self.lost(), !self.packet.is_empty(), self.traffic.0[0]);
        for s in self.unacked.iter_mut().rev() {
            if again.len() == 20 { break }
            // a copy in the same packet would be lost with it, so unlike the original's these wait for the next one;
            // and a turn always gets one, within 15 ms: waiting for the answer first takes longer than the way itself
            let (sent, next) = (s.n + s.twin as i32, s.packet != packet);
            if s.desc == 321 && s.n == 0 && !s.twin && next && (busy || t - s.first > 0.015) {
                s.twin = true; s.packet = packet;
                again.push((s.desc, s.id, s.data.clone()));
            }
            else if s.again + s.wait * 0.1 <= t || (busy || !again.is_empty()) && (s.again <= t || next && sent < 3 && lost.powi(sent + 1) > 0.01) {
                s.packet = packet;
                s.n += 1; s.again = t + s.wait * (0.95 + 0.1 * s.n as f64);
                again.push((s.desc, s.id, s.data.clone()));
            }
        }
        self.stats.resent += again.len() as u32;
        for (d, i, x) in again { self.pg.loss.add(1.0, 1.0); self.raw(d, i, &x) }
        self.flush();
    }

    fn message(&mut self, desc: u16, id: u16, data: &[u16]) {
        if id != 0 && !(desc == 4 && self.me == 0) {
            self.acks.push(id);
            if self.me != 0 {
                let new = after(id, self.high) || self.high == 0;
                if !new && (self.recent.contains(&id)) { return }
                if new { self.high = id }
                self.recent.push_back(id);
                if self.recent.len() > 1000 { self.recent.pop_front(); }
            }
        }
        let long = self.wide.grow(id);
        let mut r = Rd::new(data);
        match desc {
            1 => {
                let t = self.real();
                for a in data {
                    if let Some(p) = self.unacked.iter().position(|s| s.id == *a) {
                        let s = self.unacked.remove(p);
                        self.pg.loss.add(1.0, 1.0);
                        // while joining, answers wait for other things; they hardly count (nPingAverager::SetWeight)
                        let soon = s.first < self.joined + 1.0;
                        // a single hiccup of the line must not put the clock off for half a minute, as it does in the original
                        self.pg.add((t - s.first).min(self.ping * 2.0 + 0.05), if soon { 0.0001 } else { 1.0 } / (1 + 10 * s.n * s.n * s.n) as f64);
                    }
                    self.pg.loss.add(-1.0, 1.0);
                }
            }
            3 => { let s = r.str(); self.phase = Phase::Over(if self.me == 0 { Why::Denied } else { Why::Ended }, if s.is_empty() { tell("network_kill_unknown", &[]) } else { s }) }
            5 if self.phase == Phase::Login && !data.is_empty() => {
                self.me = r.u();
                r.int(); self.version = r.int();
                self.phase = Phase::Play; self.joined = self.real();
                self.high = id; self.recent.clear(); self.recent.push_back(id);
                if self.list.is_some() { self.send(52, vec![]); return }
                self.ask_ids();
                self.send(25, vec![]);
            }
            7 if self.me != 0 => self.phase = Phase::Over(Why::Ended, String::new()),
            8 => { let s = r.str(); self.say(&s) }
            9 => { let s = r.str(); if !s.is_empty() { self.out.push(Say::Center(s, 2.0)) } }
            20 => while !r.end() {
                let (id, n) = (r.u(), r.u());
                self.count_ids += n as u32;
                for k in 0..n.min(200) { if self.ids.len() < 500 { self.ids.push_back(id.wrapping_add(k)) } }
            },
            22 => for id in data { self.destroy(*id) },
            24 => { let o = r.u(); self.sync(o, long, &mut r) }
            26 => { self.clear_objects(); self.ids.clear(); self.ask_ids() }
            28 => { r.real(); r.u(); let k = r.u(); self.flush_acks(); self.send(27, vec![k]); }
            40 => if let Some(q) = Request::read(&mut r) { if self.ask.is_none() { self.ask = Some(q) } },
            50 => { let (p, n) = (r.int(), r.str()); if let Some(l) = &mut self.list { if !r.bad && l.len() < 2000 { l.push((n, p as u16)) } } }
            60 => {
                let name = r.str();
                self.order(name, long, &mut r);
            }
            201 | 330 | 210 | 220 | 331 | 300 | 310 | 320 | 340 => {
                let (o, _owner) = (r.u(), r.u());
                self.create(desc, o, &mut r);
                self.sync_ids.insert(o, long);
            }
            202 => { let o = r.u(); if o != self.my_player { self.players.remove(&o); } }
            203 => { let o = r.u(); let s = r.str(); self.heard(o, s.trim_end_matches('\n')) }
            231 | 232 => {
                let (mut text, mut more) = (String::new(), String::new());
                if desc == 232 { text = r.str(); more = r.str() }
                else { let o = r.u(); let n = self.players.get(&o).map_or("?".into(), |p| plain(&p.name)); text += &tell("kick_player_text", &[&n]); more += &tell("kick_player_details_text", &[&n]) }
                let id = r.u();
                if !r.bad && self.votes.len() < 50 {
                    self.say(&tell("vote_new", &[&text]));
                    let at = self.real();
                    self.votes.retain(|v| v.id != id); self.votes.push(Vote { id, text, more, gone: false, at });
                }
            }
            233 => {
                let (id, gone, text, more) = (r.u(), r.u() != 0, r.str(), r.str());
                if let (false, Some(v)) = (r.bad, self.votes.iter_mut().find(|v| v.id == id)) {
                    let k = |s: String| if gone { tell("vote_expired", &[&s]) } else { s };
                    v.gone = gone; v.text = k(text); v.more = k(more);
                }
            }
            240 => { let (l, w) = (r.real(), r.real()); if !r.bad { let t = self.real(); self.lag.report(l, w, t) } }
            312 => { let (a, b) = (r.str(), r.str()); let t = r.real(); if !r.bad { self.out.push(Say::Page(a, b, t)) } }
            _ => {}
        }
    }

    fn say(&mut self, s: &str) {
        // what follows the last line break waits for the rest of its line
        let s = std::mem::take(&mut self.tail) + s;
        let (lines, rest) = s.rsplit_once('\n').map_or((None, &*s), |(a, b)| (Some(a), b));
        self.tail = rest.chars().take(1000).collect();
        for l in lines.into_iter().flat_map(|l| l.split('\n')) { self.out.push(Say::Con(l.chars().take(1000).collect())) }
        let n = self.out.len();
        if n > 300 { self.out.drain(..n - 200); }
    }
    /// A line of chat, with the original's marks for those who do not ride.
    fn heard(&mut self, o: u16, s: &str) {
        if self.muted.contains(&o) { return }
        let up = |id: u16| self.world.cyc.iter().any(|c| c.player == id && c.alive);
        let team = |id: u16| self.players.get(&id).map_or(0, |p| p.team);
        if self.my.quiet && up(self.my_player) && team(o) != team(self.my_player) { return }
        let mut s = s.to_string();
        if let Some(p) = self.players.get(&o) {
            let n = plain(&p.name);
            if self.my.bright && !n.is_empty() { s = s.replace(&n, &format!("{}{n}0xffff7f", hex(p.rgb.map(|x| (x as f32 / 15.0).min(1.0))))) }
            if p.team == 0 { s = tell("spectator_console_decoration", &[]) + " " + &s } else if !up(o) { s = tell("dead_console_decoration", &[]) + " " + &s }
        }
        let from = self.out.len();
        self.say(&(s + "\n"));
        // plugins may have a say in chat, and in nothing else
        let n = self.players.get(&o).map_or(String::new(), |p| plain(&p.name));
        for x in self.out.iter_mut().skip(from) { if let Say::Con(l) = x { *x = Say::Chat(n.clone(), std::mem::take(l)) } }
    }
    /// Can this server log players in at all?
    pub fn can_log_in(&self) -> bool { self.version >= 15 }
    /// Names our account to the server, and asks to be logged in with it.
    pub fn identify(&mut self, wanted: bool) {
        if !self.can_log_in() || self.my_player == 0 { return }
        let mut d = vec![self.my_player, wanted as u16];
        put_str(&mut d, &self.my.user);
        self.send(204, d);
        self.told_user = Some(self.my.user.clone());
    }
    pub fn answer(&mut self, q: &Request, hash: &Hash, user: &str, aborted: bool, automatic: bool) { let d = q.answer(hash, user, aborted, automatic, &self.addr.to_string()); self.send(41, d); }
    /// The polls still open.
    pub fn polls(&mut self) -> &[Vote] {
        let (s, now) = (&self.world.set, self.real());
        let most = s.vote_time + s.vote_time_each * (self.players.len() + 32) as f64;
        self.votes.retain(|v| !v.gone && now - v.at < most);
        &self.votes
    }
    pub fn vote(&mut self, id: u16, yes: bool) { self.votes.retain(|v| v.id != id); self.send(230, vec![id, yes as u16]); }
    pub fn kick(&mut self, id: u16) { self.send(231, vec![id]); }
    fn ask_ids(&mut self) { self.asked = self.real(); self.send(21, vec![40]); }
    fn clear_objects(&mut self) {
        self.players.clear(); self.teams.clear(); self.sync_ids.clear(); self.kinds.clear(); self.my_player = 0; self.told_user = None; self.muted.clear(); self.clock = None; self.synced = None;
        self.state = 0; self.state_next = 0; self.clear_round();
    }
    /// The server sets a setting; the console says so if that changes anything (nConfig.cpp).
    fn order(&mut self, name: String, id: u32, r: &mut Rd) {
        let row = orders().find(|o| o.0 == name);
        let old = self.ordered.get(&name);
        if old.is_some_and(|o| !newer(&mut o.0.clone(), id)) { return }
        let was = old.map_or(row.map_or("", |o| o.2), |o| &o.1).to_string();
        let slot = self.world.set.slot(&name);
        let kind = match (&slot, row) { (_, Some(o)) => o.1, (Some(Slot::F(_)), _) => b'F', (Some(Slot::I(_)), _) => b'I', (Some(Slot::B(_)), _) => b'B', (Some(Slot::S(_)), _) => b'S', _ => {
            if !self.doubt { self.doubt = true; self.say(&tell("nconfig_error_unknown", &[&name])) }
            return;
        } };
        let (x, now) = match kind { b'F' => { let x = r.real(); (x, six(x)) } b'S' => (0.0, r.str()), b'I' => { let x = r.int(); (x as f64, x.to_string()) } _ => { let x = r.u() as i16; (x as f64, x.to_string()) } };
        if r.bad { return }
        match slot { Some(Slot::F(f)) => *f = x, Some(Slot::I(f)) => *f = x as i32, Some(Slot::B(f)) => *f = x != 0.0, Some(Slot::S(f)) => *f = now.clone(), None => {} }
        let far = |a: f64, b: f64| 1000.0 * (a - b).abs() > a.abs() + b.abs();
        if row.is_some() && (if kind == b'F' { far(x, was.parse().unwrap_or(0.0)) } else { now != was }) { self.say(&format!("0xff4c4c{}", tell("nconfig_value_changed", &[&name, &was, &now]))) }
        self.remap |= now != was && ARENA.contains(&&*name);
        self.ordered.insert(name, (id, now));
    }
    /// What went over the line since the last time, said when an arena is made (sn_Statistics).
    fn statistics(&mut self) {
        let t = self.real();
        let dt = t - self.traffic.2.replace(t).unwrap_or(0.0);
        let (o, i) = (std::mem::take(&mut self.traffic.0), std::mem::take(&mut self.traffic.1));
        if dt <= 0.0 || o[0] == 0 { return }
        let v = [six(dt), o[1].to_string(), o[0].to_string(), six(o[1] as f64 / dt), i[1].to_string(), i[0].to_string(), six(i[1] as f64 / dt)];
        let v: Vec<&str> = v.iter().map(|s| &**s).collect();
        for k in ["network_statistics1", "network_statistics2", "network_statistics3"] { self.say(&tell(k, &v)) }
    }
    fn clear_round(&mut self) { self.world.cyc.clear(); self.zones.clear(); self.walls.clear(); self.wall_holes.clear(); self.dests.clear() }

    fn create(&mut self, desc: u16, o: u16, r: &mut Rd) {
        if o == 0 { return }
        match desc {
            201 | 330 => { self.players.entry(o).or_default().ai = desc == 330; self.player_sync(o, r) }
            220 | 331 => { self.teams.entry(o).or_default(); self.team_sync(o, r) }
            210 => self.timer_sync(r),
            310 => self.state_next = r.u(),
            300 => {
                let (cycle, beg, _dir, d0, t0, prelim) = (r.u(), r.coord(), r.coord(), r.real(), r.real(), r.int() != 0);
                if r.bad { return }
                self.walls.insert(o, NetWall { cycle, beg, d0, t0, prelim, end: beg, t1: t0, grid: false, done: false });
                self.wall_sync(o, r);
            }
            320 => {
                let (player, _auto) = (r.u(), r.u());
                let col = [r.real() as f32, r.real() as f32, r.real() as f32];
                let base = self.world.base_speed();
                let mut c = Cycle::new(v2(0.0, 0.0), v2(1.0, 0.0), -1e6, base);
                c.id = o; c.player = player; c.color = valid(col.map(|x| if x.is_finite() { x.clamp(0.0, 1.0) } else { 1.0 }), 1.0); c.remote = true; c.turns = 0;
                // one cycle for one number, however often a server creates it
                self.world.cyc.retain(|c| c.id != o);
                let i = self.world.add(c);
                if player == self.my_player && player != 0 { self.dests.clear() }
                self.cycle_sync(i, r);
                if r.bad { self.world.cyc.pop(); }
            }
            340 => { r.u(); r.u(); r.real(); self.zones.retain(|z| z.id != o); self.zones.push(Zone { id: o, ..Default::default() }); self.zone_sync(o, r) }
            _ => {}
        }
        // remember what kind of object this is
        self.kinds.insert(o, desc);
    }
    fn sync(&mut self, o: u16, msg: u32, r: &mut Rd) {
        let Some(kind) = self.kinds.get(&o).copied() else { return };
        if !newer(self.sync_ids.entry(o).or_default(), msg) { return }
        match kind {
            201 | 330 => self.player_sync(o, r),
            220 | 331 => self.team_sync(o, r),
            210 => self.timer_sync(r),
            310 => self.state_next = r.u(),
            300 => self.wall_sync(o, r),
            320 => if let Some(i) = self.world.cyc.iter().position(|c| c.id == o) { self.cycle_sync(i, r) },
            340 => self.zone_sync(o, r),
            _ => {}
        }
    }
    fn destroy(&mut self, o: u16) {
        self.players.remove(&o); self.teams.remove(&o); self.zones.retain(|z| z.id != o);
        self.world.cyc.retain(|c| c.id != o);
        if self.walls.remove(&o).is_some() { for c in &mut self.world.cyc { c.segs.retain(|s| s.net != o) } }
        self.wall_holes.remove(&o); self.sync_ids.remove(&o);
        self.kinds.remove(&o);
    }

    fn player_sync(&mut self, o: u16, r: &mut Rd) {
        let c = [r.u(), r.u(), r.u()];
        r.u();
        let name = r.str();
        let ping = r.real();
        let flags = r.u();
        let score = r.int();
        let gone = r.u() != 0;
        let (_next, team) = (r.u(), r.u());
        if r.bad { return }
        let p = self.players.entry(o).or_default();
        p.rgb = c; p.name = name; p.ping = ping; p.score = score; p.team = team;
        // about ourselves we know better: the server's word on that is old, and it need not repeat it (ePlayerNetID::ReadSync)
        if o != self.my_player { p.chat = flags & 1 != 0; p.spectating = flags & 2 != 0; p.gone = gone }
    }
    fn team_sync(&mut self, o: u16, r: &mut Rd) {
        let rgb = [r.u(), r.u(), r.u()];
        let name = r.str();
        let (_most, _off, score) = (r.int(), r.int(), r.int());
        if name.is_empty() && r.bad { return }
        self.teams.insert(o, Team { name, rgb, score });
    }
    /// Up to how much of the others' ping everybody takes over; the server says so.
    fn charity(&self) -> f64 { self.world.set.charity.max(0) as f64 * 0.001 }
    fn timer_sync(&mut self, r: &mut Rd) {
        let (t, sp) = (r.real(), r.real());
        if r.bad { return }
        // the message has waited for this frame, and for the server's
        self.ping = self.pg.get();
        let target = t + self.frame + (self.ping * sp * 0.5).max(self.ping * sp - self.charity()) - self.real() * sp;
        if !self.clock.is_some_and(|(off, s)| s == sp && (target - off).abs() < 0.5) {
            self.clock = Some((target, sp)); self.base = target; self.ticks = Avg::default(); self.steady = Avg::default();
        }
        // late packets count less, and the clock glides instead of jumping (eTimer.cpp)
        let v = target - self.base;
        if t < 0.0 { self.ticks.fade(0.2); self.steady.fade(0.2) }
        self.steady.add(v, 1.0);
        let jitter = self.pg.fast.doubt();
        let mut bad = jitter + 0.00001 + 4.0 * self.steady.doubt();
        let late = self.ticks.mean() - v;
        if late > 0.0 && self.ticks.w > 0.0 {
            let k = late * late / (0.000001 + jitter + 0.01 * self.ping * self.ping);
            bad *= 1.0 + ((3.0 - t).max(0.0) * 3.0 + 9.0) * if k > 1.0 { k.powf(0.25) } else { k };
        }
        self.ticks.add(v, 1.0 / bad);
    }
    /// Whether our clock is good enough to be shown; after ten seconds it has to be (eTimer.cpp).
    pub fn synced(&mut self) -> bool {
        let (t, Some((off, _))) = (self.real(), self.clock) else { return false };
        let from = *self.synced.get_or_insert(t);
        if t - from > 10.0 || self.ticks.doubt() < 0.01 && (self.base + self.ticks.mean() - off).abs() < 0.01 { self.synced = Some(f64::MIN) }
        self.synced == Some(f64::MIN)
    }
    /// Moves our clock towards the server's, a little every frame.
    fn pace(&mut self, dt: f64) {
        let t = self.real();
        self.pg.step(dt); self.ping = self.pg.get();
        self.lag.step(dt, t); self.frame += (dt.min(0.1) - self.frame) * 0.05;
        let now = self.now();
        self.ticks.fade(dt * 0.1); self.steady.fade(dt * 0.3);
        if let Some((off, _)) = &mut self.clock {
            let aim = self.base + self.ticks.mean();
            let d = aim - *off;
            let k = dt * (0.5 + d * d / (self.ticks.doubt() + 0.0001) + (-4.0 * now).max(0.0));
            *off += d * k / (1.0 + k);
        }
    }
    fn zone_sync(&mut self, o: u16, r: &mut Rd) {
        r.real(); r.coord(); r.coord();
        let color = [r.real() as f32, r.real() as f32, r.real() as f32];
        let t0 = r.real();
        let mut f = || { r.u(); let a = r.real(); (a, r.real()) };
        let (x, y, rad, rot) = (f(), f(), f(), f());
        if r.bad { return }
        if let Some(z) = self.zones.iter_mut().find(|z| z.id == o) { *z = Zone { id: o, color, t0, x, y, r: rad, rot } }
    }
    fn wall_sync(&mut self, o: u16, r: &mut Rd) {
        let (end, t1, grid) = (r.coord(), r.real(), r.u() != 0);
        if r.bad { return }
        let mut holes = vec![];
        if !r.end() {
            let n = (r.u() as usize).min(200);
            let mut p = vec![(false, 0.0, 0.0); n];
            for i in (0..n).rev() { p[i] = (r.u() != 0, r.real(), r.real()) }
            if !r.bad { for w in p.windows(2) { if !w[0].0 { holes.push(Hole { d0: w[0].1, d1: w[1].1, time: w[0].2.min(w[1].2) }) } } }
        }
        if let Some(w) = self.walls.get_mut(&o) { w.end = end; w.t1 = t1; w.grid = grid; w.done = false }
        if !holes.is_empty() { self.wall_holes.insert(o, holes); }
    }
    /// Moves finished server walls into their cycles, replacing our own guesses.
    fn commit_walls(&mut self) {
        let mut fresh = 0;
        for (&id, w) in self.walls.iter_mut() {
            if w.done || w.prelim || !w.grid { continue }
            let Some(c) = self.world.cyc.iter_mut().find(|c| c.id == w.cycle) else { continue };
            w.done = true; fresh += 1;
            let new = !c.segs.iter().any(|s| s.net == id);
            let d1 = w.d0 + (w.end - w.beg).len();
            let mut keep = Vec::with_capacity(c.segs.len() + 1);
            for s in c.segs.drain(..) {
                if s.net != 0 { if s.net != id { keep.push(s) } continue }
                if s.d1 <= w.d0 || s.d0 >= d1 { keep.push(s); continue }
                let at = |d: f64| { let k = (d - s.d0) / (s.d1 - s.d0); (s.a + (s.b - s.a) * k, s.t0 + (s.t1 - s.t0) * k) };
                if w.d0 - s.d0 > 0.3 { let (p, t) = at(w.d0); keep.push(Seg { b: p, d1: w.d0, t1: t, ..s.clone() }) }
                if s.d1 - d1 > 0.3 { let (p, t) = at(d1); keep.push(Seg { a: p, d0: d1, t0: t, ..s.clone() }) }
            }
            keep.push(Seg { a: w.beg, b: w.end, d0: w.d0, d1, t0: w.t0, t1: w.t1, net: id });
            c.segs = keep;
            if let Some(h) = self.wall_holes.get(&id) {
                // holes a wall already has when it is finished are those we had to make ourselves
                let early = |h: &&Hole| new && h.d1 - h.d0 > 0.1;
                self.stats.holes += h.iter().filter(early).count() as u32;
                self.stats.foreseen += h.iter().filter(early).filter(|h| { let m = 0.5 * (h.d0 + h.d1); c.holes.iter().any(|x| x.d0 <= m && m <= x.d1) }).count() as u32;
                // of the holes known so far only what lies in this wall is replaced: one that reaches its corner is the next wall's
                let old = std::mem::take(&mut c.holes);
                for x in old {
                    if x.d0 < w.d0 - 0.01 { c.holes.push(Hole { d1: x.d1.min(w.d0), ..x }) }
                    if x.d1 > d1 + 0.01 { c.holes.push(Hole { d0: x.d0.max(d1), ..x }) }
                }
                c.holes.extend(h);
            }
        }
        self.stats.walls += fresh;
    }

    fn cycle_sync(&mut self, i: usize, r: &mut Rd) {
        let (time, dir, pos, speed) = (r.real(), r.coord(), r.coord(), r.real());
        let alive = r.u() != 0;
        let dist = r.real();
        let _wall = r.u();
        let (turns, braking) = (r.u(), r.u() != 0);
        let tpos = r.coord();
        let rub = r.u() as f64 / 65535.0 * (self.world.set.rubber + 0.1);
        let malus = 65535.0 / (r.u().max(1) as f64) - 1.0;
        let last = r.u();
        let brake = r.u() as f64 / 65535.0;
        if r.bad { return }
        self.stats.syncs += 1;
        let mine = self.mine() == Some(i);
        let wind = self.world.winding(dir);
        let nd = self.world.axes[wind];
        let was = self.world.cyc[i].clone();
        let first = was.turns == 0;
        let now = self.now();
        {
            let c = &mut self.world.cyc[i];
            let run = (pos - tpos).len();
            if !mine && !first && turns != was.turns && was.alive {
                // it turned since we last heard: finish the old line at the turning point
                let gap = (tpos - c.tail).dot(c.dir);
                if (tpos - c.tail - c.dir * gap).len() < 0.5 && gap > 0.0 {
                    let d1 = dist - run;
                    if d1 > c.tail_dist { c.segs.push(Seg { a: c.tail, b: tpos, d0: c.tail_dist, d1, t0: c.tail_time, t1: time, net: 0 }) }
                }
            }
            if mine { c.segs.retain(|s| s.net != 0 || s.d1 <= dist - run + 0.5) }
            c.pos = pos; c.dir = nd; c.wind = wind; c.vspeed = speed.max(0.01); c.accel = 0.0; c.last_ts = 0.0;
            c.time = time; c.dist = dist; c.turns = turns.max(1); c.braking = braking; c.brake_res = brake;
            c.rubber = rub; c.malus = malus; c.rubber_speed = 1.0; c.deplete = 0.0;
            c.turn_pos = tpos; c.tail = tpos; c.tail_dist = dist - run; c.tail_time = time - run / speed.max(1.0);
            // turns we made after this moment have not happened yet; they are ridden again below
            c.turn_l = was.turn_l.min(c.tail_time); c.turn_r = was.turn_r.min(c.tail_time);
            if first { c.spawn_time = time; c.turn_l = time - 10.0; c.turn_r = time - 10.0; c.tail = pos; c.tail_dist = dist; c.tail_time = time }
        }
        if !alive {
            if was.alive {
                let c = &mut self.world.cyc[i];
                c.alive = true;
                self.world.die(i);
                self.world.cyc[i].death_time = time;
                if mine { self.stats.deaths += 1 }
            }
            self.world.cyc[i].alive = false;
            return;
        }
        self.world.cyc[i].alive = true;
        if !mine {
            // how old the news of the others is; it must not jump unless they turned
            let (lag, c) = ((now - time).max(0.0), &mut self.world.cyc[i]);
            if turns != was.turns { c.lag = (lag, lag) } else { c.lag.0 = lag.min(c.lag.0 * 1.2).max(c.lag.0 * 0.8) }
        }
        let until = if first { time } else { was.time.max(time).min(time + 3.0) };
        if mine {
            // forget what the server has already seen, ride the rest again
            while self.dests.front().is_some_and(|d| d.id == last || after(last, d.id)) { self.dests.pop_front(); }
            for k in 0..self.dests.len() {
                let (dp, dt, turn, br, dw) = { let d = &self.dests[k]; (d.pos, d.time, d.turn, d.braking, d.wind) };
                // turn at the same place as before; while rubber holds us at a wall, the time decides
                for _ in 0..200 {
                    let c = &self.world.cyc[i];
                    let left = (dp - c.pos).dot(c.dir);
                    let slack = 0.1 * c.rubber_speed.clamp(0.0, 1.0);
                    let near = left < 0.01;
                    if c.time >= until || c.time >= dt + slack || near && c.time >= dt - slack { break }
                    let v = (c.speed() * c.rubber_speed).max(0.05);
                    let to = if near { dt - slack } else { (c.time + left / v).min(dt + slack) };
                    let to = hold(to, c.time + 1e-5, c.time + 0.02).min(until);
                    self.world.coast_finely(i, to);
                }
                if turn != 0 && self.world.turned(self.world.cyc[i].wind, turn) == dw { self.world.do_turn(i, turn) }
                self.world.set_brake(i, br);
            }
            self.world.coast_finely(i, until);
            let c = &mut self.world.cyc[i];
            c.turn_l = was.turn_l; c.turn_r = was.turn_r;
            // riding it again leaves alone when we last noted that the rubber was gone (gCycleMovement::CopyFrom)
            c.deplete = was.deplete;
            if !first {
                let fix = (was.pos - c.pos).len();
                self.stats.worst_fix = self.stats.worst_fix.max(fix); self.stats.sum_fix += fix;
            }
        } else { self.world.coast(i, until.max(now.min(time + 1.0))) }
        // our own player glides to the corrected place, the others are simply put there (gCycle::ReadSync, SyncEnemy)
        let c = &mut self.world.cyc[i];
        if mine && !first {
            c.offset = was.offset + was.pos - c.pos;
            if c.offset.len() > 12.0 { c.offset = v2(0.0, 0.0) }
        }
    }

    fn report(&mut self, i: usize, turn: i32) {
        let c = &self.world.cyc[i];
        let mut d = vec![];
        put_coord(&mut d, c.pos); put_coord(&mut d, c.dir); put_real(&mut d, c.dist);
        // a turn made after the rubber ran out is dated to the end of the step in which it did (gDestination::CopyFrom;
        // Move has set lastTime by then). The server allows about half a millisecond, so it saves some, as in the original
        let time = if c.deplete > 0.0 { c.deplete } else { c.time };
        d.push(c.braking as u16 | (self.chatting as u16) << 1); d.push(c.id); put_real(&mut d, time); d.push(c.turns);
        let (pos, braking, wind) = (c.pos, c.braking, c.wind);
        let id = self.send(321, d);
        self.dests.push_back(Dest { id, pos, time, turn, braking, wind });
        if self.dests.len() > 60 { self.dests.pop_front(); }
        if turn != 0 { self.stats.turns += 1 }
    }
    /// The clock stands still between two rounds; keys pressed then are not meant for the next one (gCycle::Act).
    fn runs(&self) -> bool { self.clock.is_some_and(|c| c.1 > 0.0) }
    pub fn press(&mut self, dir: i32) { if self.runs() && self.now() > -1.0 { if let Some(i) = self.mine() { self.world.press(i, dir) } } }
    pub fn brake(&mut self, b: bool) {
        if let Some(i) = self.mine() {
            if self.world.cyc[i].alive && self.world.cyc[i].braking != b && self.runs() && self.now() > 0.0 { self.world.set_brake(i, b); self.report(i, 0) }
        }
    }

    /// Our entry in the server's player list.
    fn describe(&self) -> Vec<u16> {
        let mut d = self.color.to_vec();
        let team = self.players.get(&self.my_player).map_or(0, |p| p.team);
        // spectators do not take over anybody's ping
        d.push(if team == 0 { 1000 } else { self.my.charity });
        put_str(&mut d, &self.name);
        put_real(&mut d, self.ping); d.push(self.chatting as u16 | (self.spectator as u16) << 1 | (self.my.stealth as u16) << 2); put_int(&mut d, 0);
        d.extend([0, team, team]);
        put_int(&mut d, self.my.each); d.push(self.my.name_team as u16); put_str(&mut d, &self.team_name);
        d
    }
    /// Asks to join a team, or to make a new one.
    pub fn team(&mut self, id: Option<u16>) { if self.my_player != 0 { let me = self.my_player; self.send(23, match id { Some(t) => vec![me, 0, t], None => vec![me, 1] }); } }
    /// The colour a player's cycle gets.
    pub fn paint(&self, p: &Player) -> [f32; 3] {
        match self.teams.get(&p.team) {
            Some(t) if !p.ai && self.players.values().any(|q| q.team == p.team && !q.ai) => {
                let many = self.players.values().filter(|q| q.team == p.team).count() > 1;
                blend(if many { p.rgb.map(|x| x.min(15)) } else { p.rgb }, t.rgb)
            }
            _ => p.rgb.map(|x| x as f32 / 15.0),
        }.map(|x| x.clamp(0.0, 1.0))
    }
    /// The part of a frame that runs while connected.
    fn run(&mut self) {
        if self.my_player == 0 {
            if let Some(id) = self.ids.pop_front() {
                self.my_player = id;
                let mut d = vec![id, self.me];
                d.extend(self.describe());
                self.send(201, d);
                self.players.insert(id, Player { name: self.name.clone(), rgb: self.color, ..Default::default() });
                self.kinds.insert(id, 201);
            } else if self.real() - self.asked > 3.0 { self.ask_ids() }
        } else {
            if let Some(p) = self.players.get_mut(&self.my_player) { p.chat = self.chatting }
            // tell the server when something about us changed
            let now = format!("{}\n{}\n{}{}{:?}{:?}", self.name, self.team_name, self.spectator, self.chatting, self.color, (self.my.stealth, self.my.each, self.my.name_team, self.my.charity, self.players.get(&self.my_player).map_or(0, |p| p.team) == 0));
            if self.told != now { if !self.told.is_empty() { let mut d = vec![self.my_player]; d.extend(self.describe()); self.send(24, d); } self.told = now }
            // the account's name follows once the server knows us
            if !self.chatting && self.told_user.as_ref() != Some(&self.my.user) && !self.unacked.iter().any(|s| s.desc == 201) { let first = self.told_user.is_none(); self.identify(first && self.my.auto) }
        }
        if self.list.is_some() { return }
        self.game_states();
        self.commit_walls();
        for c in &mut self.world.cyc {
            // rubber goes by the ping the server has for a player, not by the one we measure
            c.ping = self.players.get(&c.player).map_or(0.0, |p| p.ping);
            if let Some(p) = self.players.get(&c.player) { c.team = p.team; if c.name != p.name { c.name = p.name.clone() } }
        }
        let now = self.now();
        if self.state != 50 || self.clock.is_none() { return }
        // the seconds before the start (gGame.cpp, GameLoop)
        let cd = (-now).floor() as i32 + 1;
        if (0..4).contains(&cd) && cd != self.count && self.synced() { self.count = cd; self.out.push(Say::Center(cd.to_string(), 0.0)) }
        let mine = self.mine();
        for i in 0..self.world.cyc.len() {
            if Some(i) == mine {
                // turns are reported at the moment they happen, so step from turn to turn
                while let Some(&d) = self.world.cyc[i].pending.front() {
                    let at = self.world.next_turn(i, d).max(self.world.cyc[i].time);
                    if at > now || !self.world.cyc[i].alive { break }
                    self.world.coast(i, at);
                    self.world.cyc[i].pending.pop_front();
                    self.world.do_turn(i, d);
                    self.world.ev.push(Ev::Turn(i));
                    self.report(i, d);
                }
            }
            // without prediction the others are shown where they were when the server told us
            let my = self.ping;
            let far = if Some(i) == mine { 0.0 } else { hold(self.players.get(&self.world.cyc[i].player).map_or(my * 0.5, |p| (p.ping + my) * 0.5), my - self.charity(), my + self.charity()) };
            let c = &mut self.world.cyc[i];
            if Some(i) == mine || c.lag.0 <= 0.0 { c.lag.0 = far }
            let ts = (now - c.time).clamp(0.0, 1.0);
            c.lag.1 = (c.lag.1 + c.lag.0 * ts) / (1.0 + ts);
            let late = if Some(i) == mine || self.my.predict { 0.0 } else { c.lag.1 };
            if now - c.time < 30.0 { self.world.coast(i, now - late) }
        }
    }

    /// Makes the arena the server asks for. False while its map is on the way.
    fn arena(&mut self) -> bool {
        if self.fetching.is_none() {
            let s = &self.world.set;
            let (f, u, r) = (s.map_file.clone(), s.map_uri.clone(), s.repo.clone());
            let near = match self.addr.ip() { std::net::IpAddr::V4(a) => a.is_private() || a.is_loopback(), _ => false };
            let (tx, rx) = channel();
            std::thread::spawn(move || { let _ = tx.send(map::find(&f, &u, &r, near)); });
            self.fetching = Some(rx); self.remap = false;
        }
        match self.fetching.as_ref().unwrap().try_recv() {
            Ok(Ok(t)) if map::load(&mut self.world, &t) => {}
            Ok(e) => {
                self.say(&format!("0xff7777Map not loaded: {}", e.err().unwrap_or("it has no walls".into())));
                self.world.rim.clear(); self.world.bounds();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(_) => {}
        }
        self.fetching = None;
        true
    }
    /// Walks through the server's round states, one confirmation per state.
    fn game_states(&mut self) {
        const ORDER: [u16; 9] = [7, 10, 20, 30, 35, 40, 50, 60, 70];
        // a server does not wait until spectators know the next map: one that comes late still replaces the old one
        if (self.remap || self.fetching.is_some()) && self.state == self.state_next && (20..=50).contains(&self.state) { self.arena(); }
        for _ in 0..12 {
            if self.state == self.state_next { return }
            let next = ORDER.iter().position(|s| *s == self.state).map_or(7, |i| ORDER[(i + 1) % ORDER.len()]);
            match next {
                10 => {
                    // who joins in the middle of a round hears of the round before the map; the original waits for
                    // all settings (sn_Connect), and servers too old to name a map do not send these at all
                    if self.real() < self.joined + 5.0 && !ARENA.iter().all(|n| self.ordered.contains_key(*n)) || !self.arena() { return }
                    self.statistics();
                }
                50 => self.stats.rounds += 1,
                60 => { self.clear_round(); self.ended = true }
                _ => {}
            }
            self.state = next;
            self.send(311, vec![next]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cycle(c: &mut Client, o: u16, player: u16, alive: bool) {
        let mut d = vec![player, 0];
        for _ in 0..3 { put_real(&mut d, 1.0) }
        put_real(&mut d, 1.0); put_real(&mut d, 1.0); put_real(&mut d, 0.0); put_real(&mut d, 50.0); put_real(&mut d, 50.0); put_real(&mut d, 20.0);
        d.push(alive as u16); put_real(&mut d, 0.0); d.extend([0, 1, 0]); put_real(&mut d, 50.0); put_real(&mut d, 50.0); d.extend([0, 65535, 0, 0]);
        let mut r = Rd::new(&d);
        c.create(320, o, &mut r);
        assert!(!r.bad);
    }
    #[test]
    fn a_respawn_gives_us_the_new_cycle() {
        let mut c = Client::connect("127.0.0.1:9", "player", [1, 2, 3]).unwrap();
        c.my_player = 7;
        cycle(&mut c, 100, 7, false); cycle(&mut c, 101, 8, true);
        assert_eq!(c.mine(), Some(0));
        cycle(&mut c, 102, 7, true);
        let me = c.mine().unwrap();
        assert!(me == 2 && c.world.cyc[me].alive);
        c.destroy(100);
        assert_eq!(c.world.cyc[c.mine().unwrap()].id, 102);
        for _ in 0..50 { cycle(&mut c, 101, 8, true) }
        assert_eq!(c.world.cyc.len(), 2, "the same cycle over and over is one cycle");
        assert_eq!(c.world.cyc[c.mine().unwrap()].id, 102);
    }
    /// As in the original, and not a moment earlier: the server would still grant such a turn.
    #[test]
    fn a_turn_after_the_rubber_ran_out_is_dated_to_the_end_of_that_step() {
        let mut c = Client::connect("127.0.0.1:9", "player", [1, 2, 3]).unwrap();
        c.my_player = 7;
        cycle(&mut c, 100, 7, true);
        c.world.rim.push((v2(60.0, -100.0), v2(60.0, 100.0))); c.world.bounds();
        c.players.insert(7, Player { ping: 0.25, ..Default::default() });
        c.phase = Phase::Play; c.poll();
        let i = c.mine().unwrap();
        assert_eq!(c.world.cyc[i].ping, 0.25, "rubber goes by the ping the server has for us");
        let sent = |c: &Client| { let s = c.unacked.iter().rev().find(|s| s.desc == 321).unwrap(); let mut r = Rd::new(&s.data); r.coord(); r.coord(); r.real(); r.u(); r.u(); r.real() };
        let mut t = 1.0;
        while c.world.cyc[i].deplete == 0.0 { assert!(t < 3.0); t += 0.004; c.world.coast(i, t) }
        let out = c.world.cyc[i].deplete;
        assert!((out - t).abs() < 1e-9 && out > 1.4);
        for _ in 0..30 { t += 0.004; c.world.coast(i, t) }
        c.report(i, 1);
        assert!((sent(&c) - out).abs() < 1e-4 && c.dests.back().unwrap().time == out);
        c.world.do_turn(i, 1);
        c.world.coast(i, t + 0.004);
        c.report(i, 1);
        assert!((sent(&c) - t - 0.004).abs() < 1e-4, "with rubber again, turns count from now");
    }
    /// The server's corrections while the rubber runs out must not move the moment it is gone: a late turn is dated to
    /// it, and the server allows half a millisecond.
    #[test]
    fn a_correction_does_not_move_the_moment_the_rubber_ran_out() {
        let ride = |told: &[(f64, f64)]| {
            let mut c = Client::connect("127.0.0.1:9", "player", [1, 2, 3]).unwrap();
            c.my_player = 7;
            cycle(&mut c, 100, 7, true);
            c.world.rim.push((v2(80.0, -100.0), v2(80.0, 100.0))); c.world.bounds();
            c.world.cyc[0].remote = true;
            // where the bike was, every half millisecond; the server tells us some of it, later
            let (mut then, mut n) = (vec![], 10);
            for k in 1..6000 {
                let t = 1.0 + k as f64 * 0.0005;
                c.world.coast(0, t);
                let q = &c.world.cyc[0];
                then.push((t, q.pos, q.speed(), q.dist, q.rubber, q.malus, q.deplete));
                for &(at, heard) in told {
                    if (heard - t).abs() > 0.0002 { continue }
                    let (t, p, v, d, r, m, _) = then[((at - 1.0) / 0.0005).round() as usize - 1];
                    let mut o = vec![100]; put_real(&mut o, t); put_coord(&mut o, v2(1.0, 0.0)); put_coord(&mut o, p); put_real(&mut o, v); o.push(1); put_real(&mut o, d); o.extend([0, 1, 0]);
                    put_coord(&mut o, v2(50.0, 50.0)); o.extend([(r / (c.world.set.rubber + 0.1) * 65535.0).round() as u16, (65535.0 / (1.0 + m)).round() as u16, 0, 65535]);
                    n += 1; c.message(24, n, &o);
                }
                if q_empty(&c) && then.last().unwrap().6 > 0.0 && t > then.iter().find(|x| x.6 > 0.0).unwrap().0 + 0.2 { break }
            }
            c.world.cyc[0].deplete
        };
        fn q_empty(c: &Client) -> bool { c.world.cyc[0].deplete > 0.0 }
        let alone = ride(&[]);
        assert!(alone > 1.5, "{alone}");
        // one before the rubber is gone and one after it, each heard a tenth of a second later
        let (a, b) = (((alone - 0.12) * 2000.0).round() / 2000.0, ((alone - 0.05) * 2000.0).round() / 2000.0);
        for told in [vec![(a, a + 0.1)], vec![(b, b + 0.1)], vec![(a, a + 0.1), (b, b + 0.1), (b + 0.02, b + 0.12)]] {
            let with = ride(&told);
            assert!((with - alone).abs() < 0.0006, "{:.2} ms later", (with - alone) * 1000.0);
        }
    }
    /// Who joins in the middle of a round must not ride in the built-in map until the next one.
    #[test]
    fn the_arena_waits_for_the_map_the_server_names() {
        let mut c = Client::connect("127.0.0.1:9", "player", [1, 2, 3]).unwrap();
        c.phase = Phase::Play; c.joined = c.real();
        let mut n = 0;
        let mut tell = |c: &mut Client, name: &str| {
            let mut d = vec![]; put_str(&mut d, name);
            match name { "ARENA_AXES" => put_int(&mut d, 4), "REAL_ARENA_SIZE_FACTOR" => put_real(&mut d, 0.25), "MAP_FILE" => put_str(&mut d, "a/square-1.0.1.aamap.xml"), _ => put_str(&mut d, "0") }
            n += 1; c.message(60, n, &d);
        };
        let wait = |c: &mut Client| for _ in 0..40 { c.game_states(); std::thread::sleep(std::time::Duration::from_millis(2)) };
        c.state_next = 50;
        for name in ARENA { wait(&mut c); assert_eq!((c.state, c.world.rim.len()), (7, 0), "no arena before {name}"); tell(&mut c, name) }
        wait(&mut c);
        assert_eq!((c.state, c.world.lo.x, c.world.hi.x), (50, 0.0, 125.0));
        // the next map comes after the round it is for has begun
        c.world.set.map_file = "a/no-square.aamap.xml".into(); c.ordered.get_mut("MAP_FILE").unwrap().1 = "a/no-square.aamap.xml".into(); c.world.rim.clear();
        tell(&mut c, "MAP_FILE"); wait(&mut c);
        assert_eq!((c.state, c.world.rim.len(), c.stats.rounds), (50, 4, 1));
    }
    /// A server's word that a player is somewhere else now.
    fn moved(c: &mut Client, o: u16, y: f64, turns: u16) {
        let mut d = vec![];
        for x in [1.05, 1.0, 0.0, 51.0, y, 20.0] { put_real(&mut d, x) }
        d.push(1); put_real(&mut d, 1.0); d.extend([0, turns, 0]); put_real(&mut d, 50.0); put_real(&mut d, y); d.extend([0, 65535, 0, 0]);
        let mut r = Rd::new(&d);
        let i = c.world.cyc.iter().position(|q| q.id == o).unwrap();
        c.cycle_sync(i, &mut r);
        assert!(!r.bad);
    }
    #[test]
    fn only_our_own_player_glides_after_a_correction() {
        let mut c = Client::connect("127.0.0.1:9", "player", [1, 2, 3]).unwrap();
        c.my_player = 7;
        cycle(&mut c, 100, 7, true); cycle(&mut c, 101, 8, true);
        for o in [100, 101] { moved(&mut c, o, 53.0, 1) }
        assert!(c.world.cyc[0].offset.len() > 1.0, "{:?}", c.world.cyc[0].offset);
        assert_eq!(c.world.cyc[1].offset.len(), 0.0);
    }
    /// We draw the others ahead of the server's word. Once it tells of a turn, nothing may stand past that corner,
    /// whether the word comes in time, twice, too late, or never.
    #[test]
    fn a_line_of_another_player_ends_at_its_corner() {
        let mut c = Client::connect("127.0.0.1:9", "player", [1, 2, 3]).unwrap();
        c.my_player = 7;
        cycle(&mut c, 101, 8, true);
        c.world.cyc[0].remote = true;
        // time, direction, place, distance, turns, last corner
        let word = |t: f64, d: V2, p: V2, dist: f64, n: u16, at: V2| {
            let mut o = vec![101]; put_real(&mut o, t); put_coord(&mut o, d); put_coord(&mut o, p); put_real(&mut o, 20.0); o.push(1); put_real(&mut o, dist); o.extend([0, n, 0]); put_coord(&mut o, at); o.extend([0, 65535, 0, 0]); o
        };
        let lines = |c: &Client| crate::scene::pieces(&c.world, 0, c.world.cyc[0].time);
        let past = |c: &Client, x: f64| lines(c).iter().map(|l| l.0.x.max(l.1.x) - x).fold(-9.0, f64::max);
        let (right, up) = (v2(1.0, 0.0), v2(0.0, 1.0));
        c.message(24, 10, &word(1.5, right, v2(60.0, 50.0), 10.0, 1, v2(50.0, 50.0)));
        c.world.coast(0, 2.2);
        assert!(past(&c, 70.0) > 3.0, "drawn ahead: {:?}", lines(&c));
        // it turned at 70 a while ago
        let turned = word(2.1, up, v2(70.0, 52.0), 22.0, 2, v2(70.0, 50.0));
        for n in [12, 13] {
            c.message(24, n, &turned); c.world.coast(0, 2.3);
            assert!(past(&c, 70.0).abs() < 0.02 && lines(&c).len() == 2, "{:?}", lines(&c));
        }
        // an older word arrives after it
        c.message(24, 11, &word(1.9, right, v2(68.0, 50.0), 18.0, 1, v2(50.0, 50.0)));
        assert!(past(&c, 70.0).abs() < 0.02 && c.world.cyc[0].turns == 2, "{:?}", lines(&c));
        // of the next two turns, at 58 and then at 76, the first is never told: the line up vanishes until its wall comes
        c.world.coast(0, 2.6);
        c.message(24, 15, &word(2.7, up, v2(76.0, 60.0), 36.0, 4, v2(76.0, 58.0)));
        let high = |c: &Client| lines(c).iter().filter(|l| (l.0.x - 70.0).abs() < 0.1 && (l.1.x - 70.0).abs() < 0.1).map(|l| l.0.y.max(l.1.y)).fold(0.0, f64::max);
        assert!(high(&c) < 58.02 && past(&c, 76.0).abs() < 0.02, "{:?}", lines(&c));
        // the server's own walls take the place of our guesses, without a rest of them
        for (id, a, b, d0, t0, t1) in [(300, v2(50.0, 50.0), v2(70.0, 50.0), 0.0, 1.0, 2.0), (301, v2(70.0, 50.0), v2(70.0, 58.0), 20.0, 2.0, 2.4), (302, v2(70.0, 58.0), v2(76.0, 58.0), 28.0, 2.4, 2.6)] {
            let mut o = vec![101]; put_coord(&mut o, a); put_coord(&mut o, (b - a) * (1.0 / (b - a).len())); put_real(&mut o, d0); put_real(&mut o, t0); put_int(&mut o, 0); put_coord(&mut o, b); put_real(&mut o, t1); o.push(1);
            let mut r = Rd::new(&o); c.create(300, id, &mut r); assert!(!r.bad);
            c.commit_walls();
        }
        assert!(c.world.cyc[0].segs.len() == 3 && c.world.cyc[0].segs.iter().all(|s| s.net >= 300), "{:?}", c.world.cyc[0].segs.len());
        assert!((high(&c) - 58.0).abs() < 0.02 && past(&c, 76.0).abs() < 0.02, "{:?}", lines(&c));
    }
    /// An explosion at a corner opens both walls that meet there, and one at the end of a line opens that end.
    #[test]
    fn a_hole_that_reaches_a_corner_stays_open() {
        // two walls that meet at 20, a hole in each up to the corner; whichever the server tells us last, both stay open
        for order in [[300, 301], [301, 300]] {
            let mut c = Client::connect("127.0.0.1:9", "player", [1, 2, 3]).unwrap();
            cycle(&mut c, 101, 8, true);
            let i = 0;
            c.world.cyc[i].holes.push(Hole { d0: 5.0, d1: 25.0, time: 0.0 });
            for id in order {
                let (a, b, d0, d1, h0, h1) = if id == 300 { (v2(50.0, 50.0), v2(70.0, 50.0), 0.0, 20.0, 18.0, 20.0) } else { (v2(70.0, 50.0), v2(70.0, 60.0), 20.0, 30.0, 20.0, 21.5) };
                let mut o = vec![101]; put_coord(&mut o, a); put_coord(&mut o, (b - a) * (1.0 / (b - a).len())); put_real(&mut o, d0); put_real(&mut o, 1.0); put_int(&mut o, 0);
                put_coord(&mut o, b); put_real(&mut o, 1.5); o.extend([1, 4]);
                for (solid, d) in [(1, d1), (1, h1), (0, h0), (1, d0)] { o.push(solid); put_real(&mut o, d); put_real(&mut o, 1.2) }
                let mut r = Rd::new(&o); c.create(300, id, &mut r); assert!(!r.bad);
                c.commit_walls();
            }
            let mut open: Vec<_> = c.world.cyc[i].holes.iter().map(|h| ((h.d0 * 100.0).round() / 100.0, (h.d1 * 100.0).round() / 100.0)).filter(|h| h.1 - h.0 > 0.01).collect();
            open.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert_eq!(open, [(18.0, 20.0), (20.0, 21.5)], "{order:?}");
        }
    }
    #[test]
    fn ping_is_steady_and_rather_too_long() {
        let mut p = Ping::new();
        assert_eq!(p.get(), 0.1);
        for i in 0..400 { p.add(if i % 2 == 0 { 0.1 } else { 0.11 }, 1.0); p.step(0.05) }
        assert!((p.get() - 0.1125).abs() < 0.001, "{}", p.get());
        // a lasting change is noticed within seconds
        for _ in 0..60 { p.add(0.2, 1.0); p.step(0.05) }
        assert!(p.get() > 0.18, "{}", p.get());
    }
    #[test]
    fn the_server_sets_the_ping_charity() {
        let mut c = Client::connect("127.0.0.1:9", "player", [1, 2, 3]).unwrap();
        assert_eq!(c.charity(), 0.0);
        let word = |n: &str, v: i32| { let mut d = vec![]; put_str(&mut d, n); put_int(&mut d, v); d };
        c.message(60, 20, &word("PING_CHARITY_SERVER", 300));
        assert_eq!(c.charity(), 0.3);
        assert!(matches!(&c.out[..], [Say::Con(s)] if s == "0xff4c4cPING_CHARITY_SERVER changed from 0 to 300 on server order."), "{:?}", c.out.len());
        // one that comes too late changes nothing
        c.message(60, 19, &word("PING_CHARITY_SERVER", 100));
        assert_eq!((c.charity(), c.out.len()), (0.3, 1));
    }
    #[test]
    fn the_newest_word_about_a_player_counts_however_long_the_last_one_is_ago() {
        let mut c = Client::connect("127.0.0.1:9", "player", [1, 2, 3]).unwrap();
        c.me = 1;
        let word = |typing: bool, score: i32| {
            let mut d = vec![9, 0, 15, 15, 15, 0];
            put_str(&mut d, "other"); put_real(&mut d, 0.1); d.push(typing as u16); put_int(&mut d, score); d.extend([0, 0, 0]);
            d
        };
        // the server counts on for everyone's messages; of those we get every tenth here
        let mut n = 60000u32;
        c.message(201, n as u16, &word(false, 0));
        for (i, gap) in [500, 9000, 11000, 30000, 40000, 64000, 70000, 200000].into_iter().enumerate() {
            let typing = i % 2 == 0;
            for k in (n + 10..n + gap).step_by(10) { if k as u16 != 0 { c.message(9, k as u16, &[0]) } }
            let mut d = word(typing, i as i32); d.remove(1);
            c.message(24, (n + gap) as u16, &d);
            assert_eq!((c.players[&9].chat, c.players[&9].score), (typing, i as i32), "{gap} messages later");
            // what was sent before that but arrives after it changes nothing
            let mut d = word(!typing, 99); d.remove(1);
            c.message(24, (n + gap - 5) as u16, &d);
            assert_eq!((c.players[&9].chat, c.players[&9].score), (typing, i as i32), "late");
            n += gap;
        }
    }
    #[test]
    fn a_turn_goes_out_twice_in_two_packets() {
        let server = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        server.set_nonblocking(true).unwrap();
        let mut c = Client::connect(&server.local_addr().unwrap().to_string(), "player", [1, 2, 3]).unwrap();
        c.phase = Phase::Play; c.me = 1; c.last_rx = c.real(); c.asked = c.real();
        c.poll();
        let turn = c.send(321, vec![7; 15]);
        let other = c.send(24, vec![7; 15]);
        let (from, mut seen, mut b) = (Instant::now(), vec![], [0u8; 4096]);
        while from.elapsed().as_millis() < 80 {
            c.poll();
            while let Ok((n, _)) = server.recv_from(&mut b) { seen.push(split(&b[..n]).0.iter().map(|m| m.1).filter(|i| *i == turn || *i == other).collect::<Vec<_>>()) }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        seen.retain(|p| !p.is_empty());
        assert_eq!(seen, [vec![turn, other], vec![turn]]);
    }
    #[test]
    fn keys_between_two_rounds_do_not_turn_the_new_bike() {
        let mut c = Client::connect("127.0.0.1:9", "player", [1, 2, 3]).unwrap();
        c.my_player = 7;
        cycle(&mut c, 100, 7, true);
        let t = c.real();
        c.clock = Some((0.0, 0.0)); c.press(1); c.brake(true);
        assert!(c.world.cyc[0].pending.is_empty() && !c.world.cyc[0].braking && c.unacked.is_empty());
        c.clock = Some((1.0 - t, 1.0)); c.press(1); c.brake(true);
        assert!(c.world.cyc[0].pending.len() == 1 && c.world.cyc[0].braking && c.unacked.len() == 1);
    }
    #[test]
    fn our_own_chat_mark_does_not_wait_for_the_server() {
        let mut c = Client::connect("127.0.0.1:9", "player", [1, 2, 3]).unwrap();
        c.phase = Phase::Play; c.me = 1; c.last_rx = c.real(); c.ids.push_back(9);
        c.poll();
        let from_server = |id: u16, chat: u16| { let mut d = vec![id, 15, 15, 15, 0]; put_str(&mut d, "player"); put_real(&mut d, 0.1); d.push(chat); put_int(&mut d, 0); d.extend([0, 0, 0]); d };
        c.chatting = true; c.poll();
        assert!(c.players[&9].chat);
        c.message(24, 50, &from_server(9, 1));
        c.chatting = false; c.poll();
        assert!(!c.players[&9].chat);
        // the server's old word about us arrives late
        c.message(24, 51, &from_server(9, 1));
        assert!(!c.players[&9].chat);
    }
    #[test]
    fn numbers_look_as_in_the_original() {
        for (x, s) in [(0.353553391, "0.353553"), (0.00000999868, "9.99868e-06"), (0.0001, "0.0001"), (30.0, "30"), (395.4781, "395.478"), (1168.637, "1168.64"), (1234567.0, "1.23457e+06"), (-0.7, "-0.7"), (0.0, "0")] { assert_eq!(six(x), s) }
    }
}
