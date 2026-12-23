//! What a plugin brings besides a script: pictures, sounds, texts, menus, colours and presets.
use super::{pack::*, Plugin};
use crate::{audio, binds, cfg::{self, Cfg}, menu, render::Renderer};
use std::collections::BTreeSet;

pub const PICTURES: [&str; 13] = ["font", "font_extra", "font_s", "floor", "floor_a", "floor_b", "rim_wall", "dir_wall", "sky", "shadow", "title", "cycle_body", "cycle_wheel"];
pub const SOUNDS: [&str; 4] = ["engine", "turn", "spark", "explosion"];
const DO: [&str; 18] = ["start", "reset", "leave", "quit", "internet", "lan", "save", "load", "defaults", "apply", "about", "team", "spectate", "auth", "vote", "mute", "kick", "plugins"];

fn number(s: &str) -> Option<f64> { s.parse().ok().filter(|x: &f64| x.is_finite() && x.abs() < 1e6) }
/// Settings a preset may change: how the game looks and sounds, nothing about the player, their net or their window.
fn preset_may(k: &str) -> bool {
    const START: [&str; 13] = ["CAMERA_", "ALLOW_CAM_1_", "TEXTURE_MODE_", "SHOW_", "FLOOR_", "CONSOLE_", "HUD_MAP", "SPEED_GAUGE_", "BRAKE_GAUGE_", "RUBBER_GAUGE_", "SCORE_", "FASTEST_", "ALIVE_"];
    const NAMED: [&str; 23] = ["PING_SIZE", "PING_LOCX", "PING_LOCY", "CM_LOCY", "START_FOV_1", "START_CAM_1", "CAMCENTER_1", "CAMWOBBLE_1", "AUTO_INCAM_1", "SMART_GLANCE_CUSTOM_1", "HIGH_RIM", "UPPER_SKY", "LOWER_SKY", "SKY_WOBBLE", "EXPLOSION", "SPARKS", "INFINITY_PLANE", "RIM_WALL_STRETCH_X", "RIM_WALL_STRETCH_Y", "GRID_SIZE", "WRAP_MENU", "TEXT_OUT", "SOUND_SOURCES"];
    k != "CAMERA_IMPORTED" && (NAMED.contains(&k) || START.iter().any(|p| k.starts_with(p)))
}
type Preset = (Vec<(String, String)>, Vec<(u16, String)>);
/// `presets/<name>/settings.cfg`: the settings and the keys in it.
fn preset(b: &[u8]) -> Result<Preset, String> {
    let (known, mut o) = (Cfg::new(), (vec![], vec![]));
    for (i, l) in String::from_utf8_lossy(b).lines().enumerate() {
        let l = l.split('#').next().unwrap_or("").trim();
        if l.is_empty() { continue }
        let bad = |w: &str| format!("line {}: {w}", i + 1);
        if l.starts_with("KEYBOARD ") { o.1.push(binds::read(l).filter(|b| !b.1.starts_with("PLUGIN:")).ok_or(bad("not a key of the game"))?); continue }
        let (k, v) = l.split_once(char::is_whitespace).ok_or(bad("no value"))?;
        if !known.has(k) || !preset_may(k) { return Err(bad(&format!("a preset cannot set {}", plain(k, 40)))) }
        if number(v.trim()).is_none() { return Err(bad("the value is not a number")) }
        o.0.push((k.into(), v.trim().into()));
    }
    Ok(o)
}
/// menus.txt of a plugin: the client's own format, so every line is held to what the client's reader expects.
fn menus(b: &[u8]) -> Result<String, String> {
    let (known, mut o, mut inside) = (Cfg::new(), String::new(), false);
    for (i, l) in String::from_utf8_lossy(b).lines().enumerate() {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') { continue }
        let mut w: Vec<&str> = l.split(' ').collect();
        let id = |s: &str| !s.is_empty() && s.len() <= 40 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
        if ["game", "!game", "local", "net"].contains(w.last().unwrap()) { w.pop(); }
        let set = |k: &str| known.has(k);
        let ok = !w.is_empty() && w.iter().all(|x| !x.is_empty()) && (w[0] == "=" || inside) && match (w[0], w.len()) {
            ("=", 3) => id(w[1]) && !w[1].starts_with("plug"), ("=", 4) => id(w[1]) && !w[1].starts_with("plug") && number(w[3]).is_some_and(|x| x.abs() <= 1.0),
            (">", 3) => id(w[1]),
            ("!", 4) => DO.contains(&w[1]) || w[1].strip_prefix("plug:").is_some_and(|p| { let (a, b) = p.split_once(':').unwrap_or((p, "")); id_ok(a) && (b.is_empty() || key_ok(b)) }),
            ("t", 4) => set(w[1]), ("c", 4) => w[1].starts_with("COLOR_") && set(w[1]), ("w", 4) => w[1] == "WINDOW_SIZE",
            ("x" | "C", 5) => set(w[1]) && w[2].parse::<usize>().is_ok_and(|n| (1..=1000).contains(&n)),
            ("i" | "r", 7) => set(w[1]) && matches!((number(w[2]), number(w[3]), number(w[4])), (Some(a), Some(b), Some(s)) if a < b && s > 0.0),
            ("s", 5..=60) => set(w[1]) && w[4..].iter().all(|x| x.split_once(':').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty())),
            _ => false,
        };
        if !ok { return Err(format!("line {} is not a line of a menu: {}", i + 1, plain(l, 60))) }
        inside = true;
        o += l; o.push('\n');
    }
    Ok(o)
}
/// All that is checked when a plugin is read, beyond pack::info. Returns the names of its presets.
pub fn check(f: &Files) -> Result<Vec<String>, String> {
    let mut names = BTreeSet::new();
    for (n, b) in f {
        let of = |e: String| format!("{n}: {e}");
        let base = match n.strip_prefix("presets/") { Some(r) => { let (p, rest) = r.split_once('/').ok_or(of("a preset is a folder".into()))?; if p.len() > 40 { return Err(of("a name of 40 letters at most".into())) } names.insert(p.to_string()); rest } None => n };
        if base == "settings.cfg" && n != base { preset(b).map_err(of)?; }
        if n == "menus.txt" { menus(b).map_err(of)?; }
        // a name with a slip in it would do nothing, without a word
        if base.strip_prefix("textures/").is_some_and(|t| !t.strip_suffix(".png").is_some_and(|t| PICTURES.contains(&t))) || base.strip_prefix("sound/").is_some_and(|t| n != base && !t.strip_suffix(".wav").is_some_and(|t| SOUNDS.contains(&t))) { return Err(of("the game has no such picture or sound".into())) }
    }
    if names.len() > 40 { return Err("it has more than 40 presets".into()) }
    Ok(names.into_iter().collect())
}
/// Which file each part comes from now, to see what changed.
#[derive(Default)]
pub struct Look { from: std::collections::BTreeMap<String, String>, style: Style, own: bool }

/// Later plugins win over earlier ones, and a preset over the rest of its plugin.
pub fn apply(l: &mut Look, all: &[&Plugin], cfg: &Cfg, r: &mut Renderer) {
    let find = |name: &str| all.iter().rev().find_map(|p| {
        let s = format!("presets/{}/{name}", p.preset(cfg));
        [s, name.to_string()].into_iter().find_map(|n| p.files.get(&n).map(|b| (format!("{} {} {n}", p.host.info.id, p.sha), b)))
    });
    let mut now = std::collections::BTreeMap::new();
    for (i, n) in PICTURES.iter().enumerate() {
        let f = find(&format!("textures/{n}.png"));
        if f.as_ref().map(|f| &f.0) != l.from.get(*n) { r.skin(i, f.as_ref().and_then(|f| png(f.1).ok())) }
        if let Some(f) = f { now.insert(n.to_string(), f.0); }
    }
    for (i, n) in SOUNDS.iter().enumerate() {
        let f = find(&format!("sound/{n}.wav"));
        if f.as_ref().map(|f| &f.0) != l.from.get(*n) { audio::skin(i, f.as_ref().and_then(|f| wav(f.1).ok())) }
        if let Some(f) = f { now.insert(n.to_string(), f.0); }
    }
    l.from = now;
    let mut words = vec![];
    let (mut table, mut style) = (String::new(), Style::default());
    for p in all {
        if let Some(b) = p.files.get("language.txt") { words.extend(language(b).unwrap_or_default()) }
        if let Some(b) = p.files.get("menus.txt") { table += &menus(b).unwrap_or_default() }
        for n in ["style.json".to_string(), format!("presets/{}/style.json", p.preset(cfg))] { if let Some(s) = p.files.get(&n).and_then(|b| super::pack::style(b).ok()) { for (k, c) in s.colors { style.colors.retain(|x| x.0 != k); style.colors.push((k, c)) } if s.mouse.is_some() { style.mouse = s.mouse } } }
    }
    let own = words.is_empty() && table.is_empty() && style == Style::default();
    if own && l.own { return }
    l.own = own;
    cfg::speak(words);
    menu::lay(&table);
    menu::dress(&style);
    l.style = style;
}

// ---- presets: the settings of the one chosen, and how it was before ----
fn list(b: &[(u16, String)]) -> String { b.iter().map(|(c, a)| format!("{c}={a}")).collect::<Vec<_>>().join(",") }
/// Puts back what the plugin's preset changed, except what the player has changed again since.
pub fn undo(file: &std::path::Path, cfg: &mut Cfg) {
    let Ok(t) = std::fs::read_to_string(file) else { return };
    for l in t.lines() {
        let w: Vec<&str> = l.split('\t').collect();
        let [k, old, new] = w[..] else { continue };
        if k == "KEYBOARD" { if list(&cfg.binds) == new { cfg.binds = old.split(',').filter_map(|b| b.split_once('=')).filter_map(|(c, a)| Some((c.parse().ok()?, a.to_string()))).collect() } }
        else if preset_may(k) && cfg.s(k) == new { cfg.set(k, old) }
    }
    let _ = std::fs::remove_file(file);
}
pub fn choose(p: &Plugin, name: &str, file: &std::path::Path, cfg: &mut Cfg) {
    undo(file, cfg);
    let Some((set, keys)) = p.files.get(&format!("presets/{name}/settings.cfg")).and_then(|b| preset(b).ok()) else { return };
    let mut o = String::new();
    for (k, v) in set { let old = cfg.s(&k).to_string(); if old != v { cfg.set(&k, &v); o += &format!("{k}\t{old}\t{v}\n") } }
    if !keys.is_empty() {
        let old = list(&cfg.binds);
        // the preset says where its actions are; keys it does not speak of stay
        cfg.binds.retain(|b| !keys.iter().any(|k| k.0 == b.0 || k.1 == b.1));
        cfg.binds.extend(keys);
        cfg.binds = binds::complete(std::mem::take(&mut cfg.binds));
        o += &format!("KEYBOARD\t{old}\t{}\n", list(&cfg.binds));
    }
    if !o.is_empty() { let _ = std::fs::write(file, o); }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_games_own_menus_pass_and_bad_ones_do_not() {
        let own: String = include_str!("../menus.txt").lines().filter(|l| !l.starts_with("! connect:")).map(|l| l.to_string() + "\n").collect();
        assert_eq!(menus(own.as_bytes()).unwrap(), own);
        for l in ["> play x", "= main", "= a b\n!", "= a b\n! connect:1 a b", "= a b\nt NOBODY a b", "= a b\ni SPARKS 2 1 1 a b", "= a b\ni SPARKS 0 nan 1 a b", "= a b\ni SPARKS 0 9 0 a b", "= a b\ns SPARKS a b", "= a b\ns SPARKS a b c", "= a b\nt  SPARKS a b", "= a b\nw SPARKS a b", "= plugins b", "= a b c", "= a b\n! plug:X a b", "= a b\nt SPARKS a game", "game", "= game"] { assert!(menus(l.as_bytes()).is_err(), "{l}") }
        assert!(menus(b"= main t\n! plug:my-ui:page a b\n! plugins a b net\n").is_ok());
    }
    #[test] fn a_preset_comes_and_goes() {
        for l in ["PLAYER_1 x", "USER_1 a@b", "FULLSCREEN 1", "WINDOW_SIZE 1", "CLIENT_PORT 1", "CAMERA_IMPORTED 0", "SPARKS on", "SPARKS", "PING_CHARITY 1", "KEYBOARD SCANCODE_A PLAYER_BIND QUIT 1", "RCL_PLUGINS_ON x"] { assert!(preset(l.as_bytes()).is_err(), "{l}") }
        let mut p = Plugin::default();
        p.files = std::rc::Rc::new([("presets/a/settings.cfg".to_string(), b"START_FOV_1 110 # wide\nSPARKS 0\nKEYBOARD SCANCODE_A PLAYER_BIND CYCLE_TURN_LEFT 1\n".to_vec()), ("presets/b/settings.cfg".into(), b"START_FOV_1 70\n".to_vec())].into());
        let f = std::env::temp_dir().join(format!("rcl-undo-{}", std::process::id()));
        let mut c = Cfg::new(); c.binds = binds::complete(vec![]);
        let before = c.binds.clone();
        choose(&p, "a", &f, &mut c);
        assert_eq!((c.i("START_FOV_1"), c.i("SPARKS"), c.binds.iter().filter(|b| b.1 == "CYCLE_TURN_LEFT").count()), (110, 0, 1));
        c.set("SPARKS", "1"); c.set("SPARKS", "0");
        choose(&p, "b", &f, &mut c);
        assert_eq!((c.i("START_FOV_1"), c.i("SPARKS"), &c.binds), (70, 1, &before));
        c.set("START_FOV_1", "85"); undo(&f, &mut c);
        assert_eq!((c.i("START_FOV_1"), f.exists()), (85, false));
    }
}
