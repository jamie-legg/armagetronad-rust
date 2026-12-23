//! The original server browser: asks a master server for the list, then every server for its details.
use crate::{cfg::*, hud::to, menu::*, net::{Client, Phase}, render::*, text::*, wire::*};
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;

const MASTERS: [&str; 4] = ["master1.armagetronad.org:4533", "master2.armagetronad.org:4533", "master3.armagetronad.net:4533", "master4.armagetronad.net:4533"];
/// The newest protocol version this client speaks.
const OURS: i32 = 18;

#[derive(Clone, Default)]
pub struct Server { pub addr: String, at: Option<SocketAddr>, pub name: String, users: i32, most: i32, low: i32, high: i32, release: String, names: String, options: String, url: String, ping: f64, sent: Option<f64>, tries: u8, known: bool, bias: i32, score: i32, kept: bool }
impl Server {
    fn dead(&self) -> bool { !self.known && self.tries >= 4 && self.sent.is_none() }
    fn polling(&self) -> bool { !self.known && !self.dead() }
    fn rate(&mut self) {
        let mut s = 100.0;
        if self.ping > 0.1 { s -= (self.ping - 0.1) * 300.0 }
        if let Some(n) = usize::try_from(self.users).ok().and_then(|u| [-100.0, 0.0, 100.0, 250.0, 300.0, 300.0, 250.0, 100.0].get(u)) { s += n }
        if self.users >= self.most { s -= 200.0 }
        if self.low > OURS || self.high < 0 { s -= 400.0 }
        s -= 10.0 * (self.high - OURS).abs() as f64;
        self.score = s as i32 + self.bias;
    }
    fn read(&mut self, r: &mut Rd) {
        self.name = r.str(); self.users = r.int();
        if !r.end() { self.low = r.int(); self.high = r.int(); self.release = r.str() }
        if !r.end() { self.most = r.int() }
        if !r.end() { self.names = r.str(); self.options = r.str().chars().take(240).collect(); self.url = r.str().chars().take(75).collect() }
        self.known = true; self.sent = None;
    }
}

pub struct Browser { ports: (u16, u16), rep: Option<(u32, char, f64, f64)>, pub m: Menu, all: Vec<Server>, show: Vec<usize>, sock: Option<UdpSocket>, t0: Instant, list: Option<Receiver<Vec<(String, u16)>>>, find: String, key: usize, sorted: f64, last_key: f64, last_refresh: f64, want: f32, seen: f64, lan: Option<String>, friends: bool }

/// Logs in to one master after the other until one hands out its list.
fn masters() -> Vec<(String, u16)> {
    let first = Instant::now().elapsed().subsec_nanos() as usize ^ std::process::id() as usize;
    for i in 0..4 {
        let Ok(mut c) = Client::connect(MASTERS[(first + i) % 4], "", [0; 3]) else { continue };
        c.list = Some(vec![]);
        let (mut n, mut quiet) = (0, Instant::now());
        while c.real() < 60.0 {
            c.poll();
            let k = c.list.as_ref().unwrap().len();
            if k != n { n = k; quiet = Instant::now() }
            if matches!(c.phase, Phase::Over(_)) || n > 0 && quiet.elapsed().as_secs_f32() > 4.0 { break }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        c.quit();
        let l = c.list.take().unwrap();
        if !l.is_empty() {
            // the few that come as names are looked up here, aside from the picture
            return l.into_iter().map(|(n, p)| if n.parse::<std::net::IpAddr>().is_ok() { (n, p) } else { ((n.as_str(), p).to_socket_addrs().ok().and_then(|mut a| a.find(|a| a.is_ipv4())).map_or(n, |a| a.ip().to_string()), p) }).collect()
        }
    }
    vec![]
}

impl Browser {
    pub fn new(cfg: &Cfg, lan: bool) -> Browser {
        let mut m = Menu::new("browser", "Server Browser".into());
        m.below = 0.1;
        let port = |k| cfg.i(k).clamp(1024, 65535) as u16;
        let mut b = Browser { ports: (port("PORT_MIN"), port("PORT_MAX").min(port("PORT_MIN").saturating_add(200))), rep: None, m, all: vec![], show: vec![], sock: UdpSocket::bind("0.0.0.0:0").ok(), t0: Instant::now(), list: None, find: String::new(), key: 3, sorted: -9.0, last_key: 0.0, last_refresh: -9.0, want: -0.9, seen: 0.0, lan: lan.then(|| cfg.s("LAN_ADDRESS").to_string()), friends: cfg.b("ENABLE_FRIENDS") };
        if let Some(s) = &b.sock { let _ = s.set_nonblocking(true); let _ = s.set_broadcast(true); }
        b.ask_list(); b.sort(cfg); b
    }
    fn now(&self) -> f64 { self.t0.elapsed().as_secs_f64() }
    fn ask_list(&mut self) {
        if self.lan.is_some() { self.call_lan(); return }
        let (tx, rx) = channel();
        std::thread::spawn(move || { let _ = tx.send(masters()); });
        self.list = Some(rx);
    }
    fn call_lan(&mut self) { if let (Some(s), Some(a)) = (&self.sock, &self.lan) { for p in self.ports.0..=self.ports.1.max(self.ports.0) { let _ = s.send_to(&packet(52), (a.as_str(), p)); } } }
    /// For tests: servers without asking anybody.
    pub fn give(&mut self, l: Vec<(String, u16)>) {
        for (n, p) in l {
            let addr = format!("{n}:{p}");
            if n.is_empty() || self.all.iter().any(|s| s.addr == addr) { continue }
            self.all.push(Server { name: addr.clone(), at: addr.parse().ok(), addr, ping: 10.0, ..Default::default() });
        }
    }
    fn poll(&mut self, cfg: &Cfg) {
        let now = self.now();
        if let Some(l) = self.list.as_ref().and_then(|r| r.try_recv().ok()) { self.list = None; self.give(l); self.sort(cfg) }
        let Some(sock) = &self.sock else { return };
        let mut b = [0u8; 4096];
        let mut fresh = vec![];
        for _ in 0..200 {
            let (n, from) = match sock.recv_from(&mut b) { Ok(x) => x, Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break, Err(_) => continue };
            for (desc, _, d) in split(&b[..n]).0 {
                let mut r = Rd::new(&d);
                if desc == 50 && self.lan.is_some() { fresh.push((from.ip().to_string(), from.port())) }
                if desc == 51 {
                    let _ = (r.int(), r.str());
                    if let Some(s) = self.all.iter_mut().find(|s| s.at == Some(from)) { if let Some(t) = s.sent { s.ping = now - t; s.read(&mut r); s.rate() } }
                }
            }
        }
        // no more than ten questions are on their way at once
        let mut open = self.all.iter().filter(|s| s.sent.is_some_and(|t| now - t < 1.0)).count();
        for s in &mut self.all {
            if s.sent.is_some_and(|t| now - t >= 1.0) { s.sent = None }
            let Some(a) = s.at else { s.tries = 4; continue };
            if s.known || s.sent.is_some() || s.tries >= 4 || open >= 10 { continue }
            s.tries += 1; s.sent = Some(now); open += 1;
            let _ = sock.send_to(&packet(53), a);
        }
        if !fresh.is_empty() { self.give(fresh); self.sort(cfg) }
    }
    fn sort(&mut self, cfg: &Cfg) {
        let keep = self.m.sel.checked_sub(2).and_then(|i| self.show.get(i)).copied();
        self.sorted = self.now();
        let find = self.find.to_lowercase();
        let pals: Vec<String> = (1..=10).map(|i| cfg.s(&format!("FRIEND_{i}")).to_string()).filter(|s| !s.is_empty()).collect();
        let case = cfg.b("ENABLE_FRIENDS_CASING");
        let low = |s: &str| if case { s.to_string() } else { s.to_lowercase() };
        for s in &mut self.all { s.kept = (1..=10).any(|i| { let a = cfg.s(&format!("BOOKMARK_{i}_ADDRESS")); !a.is_empty() && s.addr == format!("{a}:{}", cfg.i(&format!("BOOKMARK_{i}_PORT")).max(1)) }) }
        let with: Vec<usize> = (0..self.all.len()).filter(|i| { let s = &self.all[*i];
            if !find.is_empty() { plain(&s.name).to_lowercase().contains(&find) } else if self.friends && !pals.is_empty() { pals.iter().any(|p| low(&s.names).contains(&low(p))) } else { true } }).collect();
        self.show = if with.is_empty() && find.is_empty() { (0..self.all.len()).collect() } else { with };
        let a = &self.all;
        let key = self.key;
        self.show.sort_by(|x, y| { let (p, q) = (&a[*x], &a[*y]); let rank = |s: &Server| s.dead() as u8 * 2 + s.polling() as u8;
            rank(p).cmp(&rank(q)).then(match key { 0 => plain(&p.name).to_lowercase().cmp(&plain(&q.name).to_lowercase()), 1 => p.ping.total_cmp(&q.ping), 2 => q.users.cmp(&p.users), _ => q.score.cmp(&p.score) }) });
        while self.m.items.len() < self.show.len().max(1) + 2 { self.m.add(Kind::Note, String::new(), String::new()) }
        self.m.items.truncate(self.show.len().max(1) + 2);
        if let Some(k) = keep.and_then(|k| self.show.iter().position(|i| *i == k)) { self.m.sel = k + 2 }
        self.m.sel = self.m.sel.min(self.m.items.len() - 1);
    }
    pub fn up(&mut self) { self.rep = None }
    /// A held key acts again, faster and faster, as in the other menus.
    pub fn repeat(&mut self, cfg: &mut Cfg) {
        let now = self.now();
        if let Some((k, c, at, rate)) = self.rep { if now >= at { self.act(k, c, cfg); self.rep = Some((k, c, now + rate, (rate * 0.71).max(0.05))) } }
    }
    /// The answer is `connect ADDRESS`, `host`, or `close`.
    pub fn key(&mut self, k: u32, c: char, cfg: &mut Cfg) -> Option<String> {
        if k == 0 && self.m.sel == 0 || matches!(k, 8 | 0x21 | 0x22 | 0x25..=0x28 | 0x2E) { self.rep = Some((k, c, self.now() + 0.2, 0.2 * 0.71)) } else if k == 13 || k == 27 { self.rep = None }
        self.act(k, c, cfg)
    }
    fn act(&mut self, k: u32, c: char, cfg: &mut Cfg) -> Option<String> {
        self.last_key = self.now();
        let n = self.m.items.len();
        let on = self.m.sel.checked_sub(2).and_then(|i| self.show.get(i)).copied();
        let mut find: Vec<char> = self.find.chars().collect();
        let text = self.m.sel == 0;
        match k {
            27 if text && !find.is_empty() => { self.find.clear(); self.m.cur = 0; self.sort(cfg) }
            27 => return Some("close".into()),
            0x26 => self.m.sel = self.m.sel.saturating_sub(1),
            0x28 => self.m.sel = (self.m.sel + 1).min(n - 1),
            0x21 => self.m.sel = self.m.sel.saturating_sub(10),
            0x22 => self.m.sel = (self.m.sel + 10).min(n - 1),
            0x25 if text && !find.is_empty() => self.m.cur = self.m.cur.saturating_sub(1),
            0x27 if text && !find.is_empty() => self.m.cur = (self.m.cur + 1).min(find.len()),
            0x25 | 0x27 => { self.key = (self.key + if k == 0x25 { 3 } else { 1 }) % 4; self.sort(cfg) }
            0x24 => self.m.sel = 0,
            0x23 => self.m.sel = n - 1,
            13 => return match (self.m.sel, on) { (1, _) => Some("host".into()), (_, Some(i)) => Some(format!("connect {}", self.all[i].addr)), _ => None },
            8 if text => if self.m.cur > 0 { self.m.cur -= 1; find.remove(self.m.cur); self.find = find.iter().collect(); self.sort(cfg) },
            0x2E if text => if self.m.cur < find.len() { find.remove(self.m.cur); self.find = find.iter().collect(); self.sort(cfg) },
            _ if text => if c >= ' ' && (c as u32) < 256 && find.len() < 64 { find.insert(self.m.cur, c); self.m.cur += 1; self.find = find.iter().collect(); self.sort(cfg) },
            0x52 => if self.now() - self.last_refresh > 2.0 { self.last_refresh = self.now(); for s in &mut self.all { s.known = false; s.tries = 0; s.sent = None } if self.all.is_empty() || self.lan.is_some() { self.ask_list() } },
            0x4D => { self.friends = !self.friends; self.sort(cfg) }
            _ => if let Some(s) = on.map(|i| &mut self.all[i]) { match c {
                'p' => { s.known = false; s.tries = 0; s.sent = None }
                '+' => { s.bias += 10; s.rate() }
                '-' => { s.bias -= 10; s.rate() }
                'b' => {
                    let (a, p) = s.addr.rsplit_once(':').unwrap_or((&s.addr, "4534"));
                    if let Some(i) = (1..=10).find(|i| cfg.s(&format!("BOOKMARK_{i}_ADDRESS")) == a && cfg.s(&format!("BOOKMARK_{i}_PORT")) == p) { cfg.set(&format!("BOOKMARK_{i}_ADDRESS"), ""); cfg.set(&format!("BOOKMARK_{i}_NAME"), "") }
                    else if let Some(i) = (1..=10).find(|i| cfg.s(&format!("BOOKMARK_{i}_ADDRESS")).is_empty()) { for (k, v) in [("ADDRESS", a), ("PORT", p), ("NAME", &plain(&s.name))] { cfg.set(&format!("BOOKMARK_{i}_{k}"), v) } }
                    cfg.save(); self.sort(cfg)
                }
                _ => {}
            } },
        }
        None
    }
    pub fn draw(&mut self, r: &mut Renderer, cfg: &Cfg, clock: f64, ts: f32, frame: u32) {
        self.poll(cfg);
        if self.now() - self.sorted > 2.0 { self.sort(cfg); if self.lan.is_some() && self.now() - self.seen > 10.0 { self.seen = self.now(); self.call_lan() } }
        let bottom = (self.m.below - 1.0 - if self.m.below - 1.0 > self.want { ts } else { 0.0 }).max(self.want);
        self.m.below = bottom + 1.0;
        self.m.scroll(ts);
        let asp = aspect_w(r.size);
        r.text(0.0, 0.7 + 0.11 * 1.2, 0.05 * 1.2 * asp, 0.11 * 1.2, &self.m.title, 0, WHITE, None, Codes::Use);
        let k = |i: usize| if i == self.key { "0xffb2b2" } else { "0xb24c4c" };
        let head = t("network_master_servername") + &if self.friends { format!(" - {}", t("friends_enable")) } else { String::new() };
        row(r, 0.62, [0.8, 0.3, 0.3, 1.0], &format!("{}{head}", k(0)), &(k(3).to_string() + &t("network_master_score")), &(k(2).to_string() + &t("network_master_users")), &(k(1).to_string() + &t("network_master_ping")));
        let glow = 1.0 + 0.3 * (clock * 10.0).sin() as f32;
        for i in 0..self.m.items.len() {
            let (y, on) = (self.m.y(i), i == self.m.sel);
            let a = if on { 1.0 } else if y <= bottom || y >= 0.7 { continue } else { ((y - bottom) / 0.1).min((0.7 - y) / 0.1).min(1.0) };
            let c = if on { [0.8 * glow, 0.3 * glow, 0.3 * glow, 1.0] } else { [1.0, 1.0, 1.0, a] };
            let y = y * 0.6 + 0.15;
            match i {
                0 => {
                    let l = t("network_master_filter");
                    r.text(-0.9, y, 0.018 * asp, 0.05, &l, -1, c, None, Codes::Use);
                    let cur = on.then_some((if frame & 32 != 0 { 2 } else { 1 }, self.m.cur));
                    r.text((l.chars().count() + 1) as f32 * 0.018 - 0.9, y, 0.025 * asp, 0.05, &self.find.clone(), -1, c, cur, Codes::Use);
                }
                1 => row(r, y, c, &t("network_master_start"), "", "", ""),
                _ => match self.show.get(i - 2).map(|k| &self.all[*k]) {
                    None => row(r, y, c, &t(if self.list.is_some() { "network_master_polling" } else { "network_master_noserver" }), "", "", ""),
                    Some(s) => {
                        let (score, mut users, mut ping) = if s.polling() { (t("network_master_polling"), String::new(), String::new()) } else if s.dead() { (t("network_master_unreachable"), String::new(), String::new()) }
                            else if s.low > OURS { (t("network_master_upgrage"), String::new(), String::new()) } else if s.high < 0 { (t("network_master_downgrage"), String::new(), String::new()) }
                            else if s.users >= s.most { (format!("{} ({}/{})", t("network_master_full"), s.users, s.most), String::new(), String::new()) }
                            else { (format!("{}{}", if s.kept { "B " } else { "" }, s.score), format!("{}/{}", s.users, s.most), "x".into()) };
                        if ping == "x" { ping = ((s.ping * 1000.0) as i32).clamp(0, 10000).to_string() } else { users.clear() }
                        row(r, y, c, &s.name, &score, &users, &ping)
                    }
                },
            }
        }
        arrows(r, self.m.y(self.m.items.len() - 1) < bottom + 0.1, self.m.y(0) > 0.7, 0.7, bottom, clock);
        self.want = -0.9;
        if self.m.sel == 0 { return }
        let mut o = String::new();
        if let Some(s) = self.m.sel.checked_sub(2).and_then(|i| self.show.get(i)).map(|k| &self.all[*k]) {
            let names = s.names.split('\n').filter(|n| !n.is_empty()).collect::<Vec<_>>().join("0xffffff, ");
            o += &format!("{} {}\n0xffffff", t("network_master_players"), if names.is_empty() { t("network_master_players_empty") } else { names });
            o += &say("network_master_serverinfo", &[&s.release, &(s.url.clone() + "0xffffff"), &s.options]);
        }
        let mut f = Field::new(r.size, -0.9, bottom * 0.6 + 0.15 - 0.05, 0.025 * asp, 0.05);
        r.write(&mut f, &o, Codes::Use);
        let a = (self.now() - self.last_key).clamp(0.0, 1.0) as f32;
        if !o.is_empty() { r.write(&mut f, "0xRESETT\n", Codes::Use) }
        f.alpha = a;
        r.write(&mut f, &t(if self.m.sel == 1 { if self.lan.is_some() { "network_master_host_lan_help" } else { "network_master_host_inet_help" } } else { "network_master_browserhelp" }), Codes::Use);
        let space = f.top - f.bottom() + f.ch;
        self.want = ((-0.85 + space - 0.15) / 0.6).clamp(-0.9, 0.25);
    }
}
fn packet(desc: u16) -> Vec<u8> { [desc, 0, 0, 0].iter().flat_map(|w| w.to_be_bytes()).collect() }
/// One line of the list in the original's columns.
fn row(r: &mut Renderer, y: f32, c: C4, name: &str, score: &str, users: &str, ping: &str) {
    let asp = r.size.1 as f32 / r.size.0 as f32 * 1.15;
    let mut f = Field::new(r.size, -0.9, y + 0.025, 0.025 * asp, 0.05).color([c[0], c[1], c[2]], c[3]);
    f.width = 1000; f.indent = 5;
    let col = |w: f32| (w / f.cw) as usize;
    let mut l = if len(name) > 0 { format!("{name}0xRESETT") } else { t("network_master_unknown") };
    if len(ping) > 0 { to(&mut l, col(1.8 - 0.45 * asp).saturating_sub(len(ping) + 3)); l += &format!("0xRESETT {ping}") }
    if len(users) > 0 { to(&mut l, col(1.8 - 0.2 * asp).saturating_sub(len(users) + 2)); l += users }
    if len(score) > 0 { to(&mut l, col(1.8).saturating_sub(len(score) + 2)); l += score }
    r.write(&mut f, &l, Codes::Use);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_server_answer_is_read_and_rated() {
        let mut d = vec![];
        put_int(&mut d, 4534); put_str(&mut d, "");
        put_str(&mut d, "0xff0000Red"); put_int(&mut d, 3); put_int(&mut d, 0); put_int(&mut d, 18); put_str(&mut d, "0.2.9"); put_int(&mut d, 16); put_str(&mut d, "a\nb\nc\n"); put_str(&mut d, "o"); put_str(&mut d, "u");
        let mut r = Rd::new(&d); r.int(); r.str();
        let mut s = Server { ping: 0.2, ..Default::default() }; s.read(&mut r); s.rate();
        assert_eq!((plain(&s.name).as_str(), s.users, s.most, s.names.as_str(), s.score), ("Red", 3, 16, "a\nb\nc\n", 320));
    }
    #[test] fn typing_filters_the_list() {
        let mut c = Cfg::new(); let mut b = Browser::new(&c, true);
        b.give(vec![("10.0.0.1".into(), 4534), ("10.0.0.2".into(), 4535)]); b.sort(&c);
        assert_eq!(b.show.len(), 2);
        for k in "4535".chars() { b.key(k as u32, k, &mut c); }
        assert_eq!(b.show.len(), 1);
        b.key(0x28, '\0', &mut c); b.key(0x28, '\0', &mut c);
        assert_eq!(b.key(13, '\0', &mut c), Some("connect 10.0.0.2:4535".into()));
    }
}
