//! Riding without a server: rounds against bots.
use crate::{cfg::*, map, math::*, scene::valid, settings::Settings, sim::*, text::tinted};

#[derive(Clone)]
pub struct Bot { next: f64, nerve: f64, last: i32 }
impl Bot { pub fn new(r: &mut Rng) -> Bot { Bot { next: 0.3, nerve: r.r(0.0, 1.0), last: 1 } } }

/// One look around; the answer is a turn or nothing.
pub fn think(w: &World, i: usize, b: &mut Bot, r: &mut Rng, now: f64) -> Option<i32> {
    let c = &w.cyc[i];
    if !c.alive || now < b.next || !c.pending.is_empty() { return None }
    b.next = now + 0.03;
    let free = |o: V2, d: V2| w.ray(i, o, d, 150.0, now).map_or(150.0, |h| h.t);
    // how much room is there if we go that way and look around once more
    let room = |o: V2, d: usize| {
        let a = free(o, w.axes[d]);
        let p = o + w.axes[d] * (a * 0.6).min(18.0);
        let q = o + w.axes[d] * (a - 0.6).max(0.0);
        let side = |p: V2| free(p, w.axes[w.turned(d, 1)]).max(free(p, w.axes[w.turned(d, -1)]));
        a.min(70.0) + 0.7 * side(p).min(70.0) + 0.3 * side(q).min(50.0)
    };
    let v = c.speed().max(1.0);
    let ahead = free(c.pos, c.dir);
    let (l, rr) = (w.turned(c.wind, -1), w.turned(c.wind, 1));
    let danger = ahead < v * (0.07 + 0.13 * (1.0 - b.nerve)) + 0.6;
    let whim = r.f() < 0.006 + 0.01 * b.nerve;
    if !danger && !whim { return None }
    let (a, z) = (room(c.pos, l), room(c.pos, rr));
    let mut turn = if (a - z).abs() < 4.0 { -b.last } else if a > z { -1 } else { 1 };
    if whim && !danger {
        // lean towards the nearest rival, but never into a small space
        let near = w.cyc.iter().enumerate().filter(|(k, o)| *k != i && o.alive).min_by(|x, y| (x.1.pos - c.pos).len().total_cmp(&(y.1.pos - c.pos).len()));
        if let Some((_, o)) = near { if (o.pos - c.pos).len() > 15.0 { turn = if (o.pos + o.dir * 8.0 - c.pos).dot(w.axes[rr]) > 0.0 { 1 } else { -1 } } }
        let side = if turn > 0 { rr } else { l };
        if free(c.pos, w.axes[side]) < 15.0 || (if turn > 0 { z } else { a }) < room(c.pos, c.wind) * 0.8 { return None }
    }
    b.next = now + 0.1 + 0.06 * r.f();
    b.last = turn;
    Some(turn)
}

/// The original's computer players, from the slowest to the quickest.
const NAMES: [&str; 22] = ["Outlook", "Notepad", "Word", "Excel", "Emacs", "Vi", "Pine", "Elm", "LaTeX", "TeX", "Gcc", "Gdb", "MSVC++", "Photoshop", "Gimp", "Windows", "Linux", "Unreal", "Quake", "Cycles3D", "glTron", "ArmagetronAd"];
const AI_RGB: [[f32; 3]; 13] = [[1., 0.2, 0.2], [0.2, 1., 0.2], [0.2, 0.2, 1.], [1., 1., 0.2], [1., 0.2, 1.], [0.2, 1., 1.], [1., 0.6, 0.2], [1., 0.2, 0.6], [0.6, 0.2, 1.], [0.2, 0.6, 1.], [1., 1., 1.], [0.2, 0.2, 0.2], [0.5, 0.5, 0.5]];
const TEAM_RGB: [([u16; 3], &str); 8] = [([4, 8, 15], "blue"), ([15, 13, 0], "gold"), ([15, 1, 1], "red"), ([0, 15, 4], "green"), ([15, 4, 15], "violet"), ([4, 15, 15], "ugly"), ([15, 15, 15], "white"), ([7, 7, 7], "black")];

/// Something the game wants to tell: a console line, or big words in the middle.
pub enum Say { Con(String), Chat(String, String), Center(String, f64), Page(String, String, f64) }
pub struct Player { pub name: String, pub color: [u16; 3], pub score: i32, pub team: u16, pub ai: bool, iq: usize }
pub struct Side { pub id: u16, pub name: String, pub color: [u16; 3], pub score: i32 }
pub struct Local {
    pub world: World, pub clock: f64, pub rng: Rng, bots: Vec<Bot>, pub players: Vec<Player>, pub teams: Vec<Side>, pub round: i32, pub games: u32, pub out: Vec<Say>,
    map: String, next_look: f64, alive: usize, last_death: f64, winner: bool, win_time: f64, champion: bool, speed: f64, frac: i32, extra: String, count: i32,
}
pub const ME: usize = 0;
fn part(c: [u16; 3]) -> [f32; 3] { c.map(|x| x as f32 / 15.0) }
/// How a player in a team looks: mostly the team's colour.
pub fn blend(p: [u16; 3], t: [u16; 3]) -> [f32; 3] { let w = [2.0, 1.0, 2.0]; std::array::from_fn(|i| (w[i] * p[i] as f32 + 5.0 * t[i] as f32) / (15.0 * (5.0 + w[i]))) }

impl Local {
    pub fn new(cfg: &mut Cfg, extra: &str) -> Local {
        let mut l = Local { world: World::new(Settings::default()), clock: -4.0, rng: Rng::new(), bots: vec![], players: vec![], teams: vec![], round: -1, games: 0, out: vec![], map: String::new(),
            next_look: 0.0, alive: 0, last_death: -100.0, winner: false, win_time: 0.0, champion: false, speed: 1.0, frac: 3, extra: extra.into(), count: 0 };
        l.players.push(Player { name: String::new(), color: [0; 3], score: 0, team: 0, ai: false, iq: 0 });
        l.start(cfg);
        l
    }
    fn con(&mut self, k: &str, p: &[&str]) { self.out.push(Say::Con(say(k, p))) }
    fn title(&self, i: usize) -> String { let r = &self.players[i]; tinted(&r.name, part(r.color)) }
    /// The settings of the next round, then teams and computer players to match them.
    fn setup(&mut self, cfg: &mut Cfg) {
        let mut s = Settings { ..Default::default() };
        s.size_mult = 2f64.powf(cfg.f("SP_SIZE_FACTOR") / 2.0); s.speed_mult = 2f64.powf(cfg.f("SP_SPEED_FACTOR") / 2.0);
        s.walls_length = cfg.f("SP_WALLS_LENGTH"); s.walls_stay = cfg.f("SP_WALLS_STAY_UP_DELAY"); s.explosion = cfg.f("SP_EXPLOSION_RADIUS");
        s.apply(&self.extra);
        if self.map.is_empty() || s.map_file != self.world.set.map_file {
            self.map = map::find(&s.map_file, &s.map_uri, &s.repo, true).unwrap_or_else(|e| { self.out.push(Say::Con(format!("0xff7777{e}"))); map::SQUARE.into() });
        }
        self.world = World::new(s);
        let name = cfg.s("PLAYER_1").to_string();
        let first = self.players[ME].name.is_empty();
        self.players[ME].name = name; self.players[ME].color = cfg.color();
        let want = cfg.i("SP_NUM_AIS").max(cfg.i("SP_MIN_PLAYERS") - 1).clamp(0, 14) as usize;
        // one team for us, the others share theirs; computer players fill what is missing
        let least = cfg.i("SP_TEAM_MIN_PLAYERS").clamp(1, 15) as usize;
        let most = (cfg.i("SP_TEAM_MAX_PLAYERS").max(1) as usize).max(least);
        let full = want.div_ceil(most);
        let teams = |k| (cfg.i(k).clamp(1, 15) - 1) as usize;
        let n = full.max(teams("SP_TEAMS_MIN")).min(teams("SP_TEAMS_MAX"));
        let want = want.max((n + 1) * least - 1).min(14).max(n);
        let mates = if n == 0 { want } else { (least - 1).min(want - n) };
        while self.players.len() > want + 1 {
            let (t, s) = (self.title(self.players.len() - 1), self.players.last().unwrap().score.to_string());
            self.con("player_left_game", &[&t, &s]); self.players.pop();
        }
        while self.players.len() < want + 1 {
            let iq = cfg.i("SP_AI_IQ");
            let free = (0..NAMES.len()).filter(|n| !self.players.iter().any(|r| r.ai && r.iq == *n)).min_by_key(|n| (22 + 4 * *n as i32 - iq).abs()).unwrap_or(0);
            let score = |c: [f32; 3]| self.players.iter().map(|r| part(r.color)).chain([[0.2; 3]]).map(|q| { let d: f32 = (0..3).map(|i| (q[i] - c[i]).abs()).sum(); (-d * d * 4.0).exp() }).sum::<f32>();
            let col = AI_RGB.iter().rev().min_by(|a, b| score(**a).total_cmp(&score(**b))).unwrap();
            self.players.push(Player { name: NAMES[free].into(), color: col.map(|x| (x * 15.0) as u16), score: 0, team: 0, ai: true, iq: free });
            let t = self.title(self.players.len() - 1);
            self.con("player_entered_game", &[&t]);
        }
        if first { let t = self.title(ME); self.con("player_entered_game", &[&t]) }
        self.teams.truncate(n + 1);
        while self.teams.len() < n + 1 { self.teams.push(Side { id: self.teams.len() as u16 + 1, name: String::new(), color: [0; 3], score: 0 }) }
        for i in 0..self.players.len() { self.players[i].team = if i <= mates { 1 } else { let k = i - 1 - mates; (if n == full && least == 1 { k / most } else { k % n }) as u16 + 2 } }
        for k in 0..self.teams.len() {
            let m: Vec<usize> = (0..self.players.len()).filter(|i| self.players[*i].team == k as u16 + 1).collect();
            let own = cfg.s("TEAMNAME_1");
            let (name, color) = if m.len() > 1 { let (c, n) = TEAM_RGB[(k + 7) % 8]; (t(&format!("team_name_{n}")), c) }
                else { (if k == 0 && !own.is_empty() { own.to_string() } else { self.players[m[0]].name.clone() }, self.players[m[0]].color) };
            self.teams[k].name = name; self.teams[k].color = color;
        }
    }
    fn start(&mut self, cfg: &mut Cfg) {
        self.setup(cfg);
        // express rounds start at once: the original means 0.8 s, but divides whole numbers (gGame.cpp, init_game_camera)
        let express = cfg.i("SP_FINISH_TYPE") == 0;
        self.games += 1; self.clock = if express { 0.0 } else { -4.0 };
        self.next_look = self.clock; self.last_death = -100.0; self.winner = false; self.champion = false; self.speed = 1.0; self.count = if express { 0 } else { 9 };
        let w = &mut self.world;
        w.cyc.clear();
        if !map::load(w, &self.map) { map::load(w, map::SQUARE); }
        if w.spawns.is_empty() { let m = (w.lo + w.hi) * 0.5; w.spawns.push((m, v2(0.0, 1.0))) }
        // the teams with the fewest points choose their places first
        let n = w.spawns.len();
        let mut order: Vec<usize> = (0..self.players.len()).collect();
        let mut rank: Vec<u16> = self.teams.iter().map(|t| t.id).collect(); rank.sort_by_key(|t| -self.teams[*t as usize - 1].score);
        order.sort_by_key(|i| std::cmp::Reverse(rank.iter().position(|t| *t == self.players[*i].team)));
        self.bots.clear();
        for (i, r) in self.players.iter().enumerate() {
            let k = order.iter().position(|o| *o == i).unwrap();
            let (p, d) = w.spawns[k % n];
            // players beyond the last place line up behind and beside the first ones
            let (away, side) = ((k / n).div_ceil(2) as f64, if k / n % 2 == 1 { 1.0 } else { -1.0 });
            let p = p - d.turn(v2(2.202896, -side * 2.75362)) * away * w.set.speed_mult;
            let mut c = Cycle::new(p, d.norm(), 0.0, w.set.start_speed * w.set.speed_mult);
            c.name = r.name.clone(); c.id = i as u16 + 1; c.player = i as u16 + 1; c.team = r.team;
            c.color = valid(if r.ai { part(r.color) } else { blend(r.color, self.teams[r.team as usize - 1].color) }, 1.0);
            w.add(c);
            self.bots.push(Bot::new(&mut self.rng));
            self.bots[i].nerve = (r.iq as f64 / 21.0).min(1.0);
        }
        self.alive = self.world.cyc.len();
        let limit = cfg.i("SP_LIMIT_ROUNDS");
        if self.round < 0 {
            self.round = 0;
            for r in &mut self.players { r.score = 0 }
            for t in &mut self.teams { t.score = 0 }
            self.con("gamestate_resetnow_console", &[]);
            if self.games > 1 { self.out.push(Say::Center(t("gamestate_resetnow_center"), 2.0)) }
        }
        if self.round < limit { let r = (self.round + 1).to_string(); self.con("gamestate_newround_console", &[&r, &limit.to_string()]) } else { self.con("gamestate_newround_goldengoal", &[]) }
    }
    pub fn reset(&mut self) { self.con("gamestate_reset_console", &[]); self.out.push(Say::Center(t("gamestate_reset_center"), 2.0)); self.round = -100 }
    pub fn tick(&mut self, dt: f64, auto: bool, cfg: &mut Cfg) {
        self.clock += dt * self.speed;
        let now = self.clock;
        let cd = (-now).floor() as i32 + 1;
        if (0..4).contains(&cd) && cd != self.count { self.count = cd; self.out.push(Say::Center(cd.to_string(), 0.0)) }
        if now <= 0.0 { return }
        for i in 0..self.world.cyc.len() {
            if i != ME || auto {
                let mut b = self.bots[i].clone();
                if let Some(d) = think(&self.world, i, &mut b, &mut self.rng, now) { self.world.press(i, d) }
                self.bots[i] = b;
            }
            let was = self.world.cyc[i].alive;
            self.world.advance(i, now, &mut |_, _| {});
            if was && !self.world.cyc[i].alive { self.fell(i) }
        }
        // the original looks at the state of the round once a second
        if now >= self.next_look { self.next_look = now + 1.0; self.judge(now, cfg) }
    }
    fn judge(&mut self, now: f64, cfg: &mut Cfg) {
        let up = |c: &Cycle| c.alive;
        let alive = self.world.cyc.iter().filter(|c| up(c)).count();
        let human = self.world.cyc[ME].alive;
        if alive != self.alive { self.alive = alive; self.last_death = now }
        let mut standing: Vec<u16> = self.world.cyc.iter().filter(|c| up(c)).map(|c| c.team).collect(); standing.dedup();
        let (kind, limit) = (cfg.i("SP_FINISH_TYPE"), cfg.i("SP_LIMIT_ROUNDS"));
        let lms = cfg.i("SP_GAME_TYPE") != 0;
        if now - self.last_death < 1.0 { return }
        if !self.winner && !self.champion && (alive == 0 || lms && standing.len() <= 1 && self.teams.len() > 1) {
            self.winner = true; self.win_time = now;
            if let (Some(&t), true) = (standing.first(), lms) {
                self.last_death = now;
                self.auto_ai(t == 1, cfg);
                self.score(None, t, 10, "player_win_survivor", "");
                let n = &self.teams[t as usize - 1]; let n = tinted(&n.name, part(n.color));
                self.out.push(Say::Center(crate::cfg::t("gamestate_winner_winner") + &n, 2.0));
            }
        }
        if now - self.last_death < 2.0 { return }
        if !self.champion {
            let mut s: Vec<&Side> = self.teams.iter().collect(); s.sort_by_key(|t| -t.score);
            let ahead = s.len() < 2 || s[0].score > s[1].score;
            let hit = s[0].score >= cfg.i("SP_LIMIT_SCORE");
            if ahead && (hit || self.round + (self.winner || !human) as i32 >= limit) {
                if self.winner && self.win_time > now - if kind == 0 { 2.0 } else { 4.0 } { return }
                let n = tinted(&s[0].name, part(s[0].color));
                let (score, r) = (s[0].score.to_string(), (self.round + 1).to_string());
                self.out.push(Say::Center(say("gamestate_champ_center", &[&n]), 2.0));
                let end = if hit { say("gamestate_champ_scorehit", &[&score]) } else { say("gamestate_champ_default", &[&r]) };
                self.out.push(Say::Con(say("gamestate_champ_console", &[&n]) + " " + &end));
                self.champion = true; self.win_time = now; self.last_death = now + if kind == 0 { 2.0 } else { 6.0 };
                self.round = -100;
                return;
            }
        }
        let fin = if kind == 0 { 2.5 } else { 6.0 };
        if ((self.winner || self.champion) && self.win_time + fin < now) || (!human && now - self.last_death > fin - 2.0) {
            if kind <= 1 || self.champion || (standing.len() <= 1 && now - self.last_death > 4.0) || (self.winner && now - self.win_time > 4.0) { self.round += 1; self.start(cfg) }
            else if !self.winner && kind == 2 { self.speed = (self.speed * 1.41).min(16.0) }
        }
    }
    /// More and smarter opponents for a winner, fewer for a loser.
    fn auto_ai(&mut self, won: bool, cfg: &mut Cfg) {
        let (num, smart) = (cfg.b("SP_AUTO_AIS"), cfg.b("SP_AUTO_IQ"));
        let (mut n, mut iq) = (cfg.i("SP_NUM_AIS"), cfg.i("SP_AI_IQ"));
        let total = n * n * iq;
        if num {
            self.frac += if won { 3 } else { -1 };
            while self.frac > 6 { self.frac -= 6; n = (n + 1).min(14) }
            while self.frac < 0 { self.frac += 6; if n >= 2 { n -= 1 } }
            cfg.set("SP_NUM_AIS", &n.to_string());
        }
        if smart {
            iq += match (won, num) { (true, false) => 12, (false, false) => -4, (true, _) => if total > 100 { 12 } else { 3 }, _ => if total < 100 { -4 } else { -1 } };
            cfg.set("SP_AI_IQ", &iq.clamp(0, 100).to_string());
        }
    }
    /// Points for a player and the team, with the line that says why.
    fn score(&mut self, i: Option<usize>, team: u16, n: i32, k: &str, third: &str) {
        let who = match i { Some(i) => { self.players[i].score += n; self.title(i) } None => { let t = &self.teams[team as usize - 1]; tinted(&t.name, part(t.color)) } };
        if i.is_none() { if let Some(r) = self.players.iter_mut().find(|r| r.team == team) { r.score += n } }
        self.teams[team as usize - 1].score += n;
        self.con(k, &[&who, &n.abs().to_string(), third]);
    }
    fn fell(&mut self, i: usize) {
        let hit = self.world.cyc[i].killer;
        let team = self.players[i].team;
        if hit < 0 { return self.score(Some(i), team, -2, "player_lose_rim", "") }
        let h = hit as usize;
        if h == i { return self.score(Some(i), team, -4, "player_lose_suicide", "") }
        let prey = self.title(i);
        if self.players[h].team == team { let a = self.title(h); self.con("player_teamkill", &[&a, &prey]) } else { let t = self.players[h].team; self.score(Some(h), t, 3, "player_win_frag", &prey) }
        self.score(Some(i), team, -2, "player_lose_frag", "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cfg() -> Cfg { let mut c = Cfg::new(); for (k, v) in [("SP_NUM_AIS", "5"), ("SP_AUTO_AIS", "0"), ("SP_AUTO_IQ", "0"), ("SP_AI_IQ", "60")] { c.set(k, v) } c }
    #[test] fn bots_ride_for_a_while() {
        let mut g = cfg();
        let mut l = Local::new(&mut g, ""); l.rng = Rng(77);
        let (mut life, mut n) = (0.0, 0);
        for _ in 0..60 * 200 {
            let before: Vec<bool> = l.world.cyc.iter().map(|c| c.alive).collect();
            let r = l.games; l.tick(1.0 / 60.0, true, &mut g);
            if l.games != r { continue }
            for (i, c) in l.world.cyc.iter().enumerate() { if before[i] && !c.alive { life += c.death_time; n += 1 } }
            for c in &l.world.cyc { assert!(c.pos.x >= l.world.lo.x && c.pos.x <= l.world.hi.x && c.pos.y >= l.world.lo.y && c.pos.y <= l.world.hi.y, "left the arena"); }
        }
        println!("rounds {} deaths {n} mean life {:.1}s", l.games, life / n.max(1) as f64);
        assert!(l.games > 1 && life / n as f64 > 8.0, "rounds {} mean {}", l.games, life / n as f64);
    }
    #[test] fn a_match_scores_and_ends() {
        let mut g = cfg(); g.set("SP_LIMIT_ROUNDS", "2");
        let mut l = Local::new(&mut g, "");
        let mut all = String::new();
        for _ in 0..60 * 600 { l.tick(1.0 / 60.0, true, &mut g); for s in l.out.drain(..) { match s { Say::Con(s) | Say::Chat(_, s) | Say::Center(s, _) => { all += &crate::text::plain(&s); all.push('\n') } Say::Page(..) => {} } } if l.games > 3 { break } }
        for s in ["Word entered the game.", "Go (round 1 of 2)!", "Go (round 2 of 2)!", "Match Winner: ", "Overall Winner: "] { if s.starts_with("Word") { continue } assert!(all.contains(s), "missing {s} in\n{all}") }
        assert_eq!(all.matches("Go (round 1 of 2)!").count(), 2, "{all}");
    }
}
