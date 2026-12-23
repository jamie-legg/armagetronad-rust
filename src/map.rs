//! Reads the parts of an .aamap.xml that matter for riding: axes, spawns and walls.
//! Also fetches maps a server asks for from its resource repository.
use crate::{math::*, sim::*};
use std::io::{Read, Write};
use std::net::{IpAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::time::Duration;

pub const SQUARE: &str = r#"<Axes number="4"/>
<Spawn x="255" y="50" xdir="0" ydir="1"/><Spawn x="245" y="450" xdir="0" ydir="-1"/>
<Spawn x="50" y="245" xdir="1" ydir="0"/><Spawn x="450" y="255" xdir="-1" ydir="0"/>
<Spawn x="305" y="100" xdir="0" ydir="1"/><Spawn x="195" y="400" xdir="0" ydir="-1"/>
<Spawn x="100" y="195" xdir="1" ydir="0"/><Spawn x="400" y="305" xdir="-1" ydir="0"/>
<Spawn x="205" y="100" xdir="0" ydir="1"/><Spawn x="295" y="400" xdir="0" ydir="-1"/>
<Spawn x="100" y="295" xdir="1" ydir="0"/><Spawn x="400" y="205" xdir="-1" ydir="0"/>
<Wall><Point x="0" y="0"/><Point x="0" y="500"/><Point x="500" y="500"/><Point x="500" y="0"/><Point x="0" y="0"/></Wall>"#;

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    while let Some(eq) = rest.find('=') {
        let key = rest[..eq].trim_end().rsplit(|c: char| c.is_whitespace()).next().unwrap_or("");
        let after = rest[eq + 1..].trim_start();
        let q = after.chars().next()?;
        if q != '"' && q != '\'' { return None }
        let end = after[1..].find(q)? + 1;
        if key == name { return Some(&after[1..end]) }
        rest = &after[end + 1..];
    }
    None
}
fn num(tag: &str, name: &str) -> f64 { attr(tag, name).and_then(|s| s.trim().parse().ok()).filter(|x: &f64| x.is_finite()).unwrap_or(0.0) }
fn direction(tag: &str) -> V2 {
    if attr(tag, "angle").is_some() {
        let a = num(tag, "angle").to_radians();
        v2(a.cos(), a.sin()) * num(tag, "length")
    } else { v2(num(tag, "xdir"), num(tag, "ydir")) }
}

/// Fills the arena of `w`. False if there is no wall in the text.
pub fn load(w: &mut World, text: &str) -> bool {
    let k = w.set.size_mult;
    let mut axes = default_axes(w.set.axes.clamp(2, 720) as usize);
    let (mut rim, mut spawns) = (vec![], vec![]);
    let (mut in_axes, mut dirs, mut want, mut normal) = (false, vec![], 0usize, true);
    let (mut last, mut in_wall): (Option<V2>, bool) = (None, false);
    let mut rest = text;
    while let Some(p) = rest.find('<') {
        rest = &rest[p..];
        if rest.starts_with("<!--") { rest = rest.find("-->").map_or("", |e| &rest[e + 3..]); continue }
        let Some(e) = rest.find('>') else { break };
        let tag = &rest[1..e];
        rest = &rest[e + 1..];
        let name = tag.split(|c: char| c.is_whitespace() || c == '/').find(|s| !s.is_empty()).unwrap_or("");
        let (close, single) = (tag.starts_with('/'), tag.ends_with('/'));
        match name {
            "Axes" if !close => {
                want = (num(tag, "number") as usize).clamp(0, 720);
                if want >= 1 { axes = default_axes(want); in_axes = !single; dirs.clear() }
                normal = !matches!(attr(tag, "normalize"), Some("false"));
            }
            "Axes" => {
                if in_axes && !dirs.is_empty() {
                    dirs.resize(want, v2(1.0, 0.0));
                    axes = dirs.iter().map(|d: &V2| if normal { d.norm() } else { *d }).collect();
                }
                in_axes = false;
            }
            "Axis" if in_axes && !close => dirs.push(direction(tag)),
            "Point" if in_axes && !close => dirs.push(v2(num(tag, "x"), num(tag, "y"))),
            "Wall" | "ObstacleWall" => { in_wall = !close && !single; last = None }
            "Point" if in_wall && !close => {
                let p = v2(num(tag, "x"), num(tag, "y")) * k;
                if let Some(l) = last { if (p - l).len() > 1e-6 { rim.push((l, p)) } }
                last = Some(p);
            }
            "Line" if !close => rim.push((v2(num(tag, "startx"), num(tag, "starty")) * k, v2(num(tag, "endx"), num(tag, "endy")) * k)),
            "Rectangle" if !close => {
                let (a, b) = (v2(num(tag, "startx"), num(tag, "starty")) * k, v2(num(tag, "endx"), num(tag, "endy")) * k);
                let c = [a, v2(b.x, a.y), b, v2(a.x, b.y), a];
                rim.extend(c.windows(2).map(|p| (p[0], p[1])));
            }
            "Spawn" if !close => spawns.push((v2(num(tag, "x"), num(tag, "y")) * k, direction(tag))),
            _ => {}
        }
    }
    if rim.is_empty() { return false }
    w.axes = axes; w.rim = rim; w.spawns = spawns;
    w.bounds();
    true
}

/// `Author/category/name-1.0.aamap.xml`, never anything that could leave the map folder.
pub fn safe_path(p: &str) -> bool {
    !p.is_empty() && p.len() < 200 && p.ends_with(".xml")
        && p.split('/').all(|s| crate::plug::pack::part_ok(s) && !s.ends_with(' ')
            && s.chars().all(|c| c.is_ascii_alphanumeric() || " -_.+()'".contains(c)))
}
pub fn dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("maps"))).unwrap_or_else(|| "maps".into())
}
fn private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local() || a.is_multicast() || a.is_broadcast() || a.octets()[0] == 0
            || a.octets()[0] == 100 && a.octets()[1] & 0xc0 == 64, // behind a provider's or a VPN's own network
        IpAddr::V6(a) => a.is_loopback() || a.is_unspecified() || (a.segments()[0] & 0xfe00) == 0xfc00 || (a.segments()[0] & 0xffc0) == 0xfe80 || a.to_ipv4_mapped().is_some(),
    }
}
/// Plain HTTP GET, at most 2 MB. A public server may not point us at a private address.
fn get(url: &str, allow_private: bool) -> Result<String, String> {
    let rest = url.strip_prefix("http://").ok_or("only http:// map addresses work")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let addr = if host.contains(':') { host.to_string() } else { format!("{host}:80") };
    if path.chars().any(|c| c.is_control()) || host.chars().any(|c| c.is_control() || c == '@') { return Err("bad map address".into()) }
    let sa = addr.to_socket_addrs().map_err(|e| e.to_string())?.find(|a| allow_private || !private(a.ip())).ok_or("map address not allowed")?;
    let mut s = TcpStream::connect_timeout(&sa, Duration::from_secs(5)).map_err(|e| e.to_string())?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    write!(s, "GET /{} HTTP/1.0\r\nHost: {host}\r\nUser-Agent: rcl\r\nConnection: close\r\n\r\n", path.replace(' ', "%20")).map_err(|e| e.to_string())?;
    let mut b = vec![];
    s.take(2 << 20).read_to_end(&mut b).map_err(|e| e.to_string())?;
    let t = String::from_utf8_lossy(&b).into_owned();
    let (head, body) = t.split_once("\r\n\r\n").ok_or("bad answer")?;
    if head.split(' ').nth(1) != Some("200") { return Err(head.lines().next().unwrap_or("").to_string()) }
    Ok(body.to_string())
}

/// Finds a map: built in, then the maps folder, then the net.
pub fn find(file: &str, uri: &str, repo: &str, allow_private: bool) -> Result<String, String> {
    let (file, inline) = match file.split_once('(') {
        Some((f, u)) if u.ends_with(')') => (f.trim(), u[..u.len() - 1].trim()),
        _ => (file.trim(), ""),
    };
    if !safe_path(file) { return Err(format!("refused the map name {file}")) }
    let local = dir().join(file);
    if let Ok(t) = std::fs::read_to_string(&local) { return Ok(t) }
    if file.ends_with("/square-1.0.1.aamap.xml") { return Ok(SQUARE.into()) }
    let mut err = String::from("no address to fetch it from");
    let from_repo = if repo.is_empty() { String::new() } else { format!("{}/{}", repo.trim_end_matches('/'), file) };
    for u in [inline, uri, &from_repo] {
        if u.is_empty() || u == "0" { continue }
        match get(u, allow_private) {
            Ok(t) if t.contains("<Wall") || t.contains("<Line") || t.contains("<Rectangle") => {
                if let Some(d) = local.parent() { let _ = std::fs::create_dir_all(d); }
                let _ = std::fs::write(&local, &t);
                return Ok(t);
            }
            Ok(_) => err = "that file is not a map".into(),
            Err(e) => err = e,
        }
    }
    Err(format!("{file}: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn paths_cannot_escape() {
        assert!(safe_path("Anonymous/polygon/regular/square-1.0.1.aamap.xml"));
        for p in ["../x.xml", "/etc/x.xml", "a//b.xml", "C:/x.xml", "a\\..\\b.xml", "a/b.exe", "", "a/.../b.xml", "con.xml", "a/NUL.aamap.xml", "lpt1/b.xml", "aux .xml"] { assert!(!safe_path(p), "{p}"); }
    }
    #[test] fn addresses_of_ones_own_network_are_private() {
        for a in ["10.0.0.1", "127.0.0.1", "192.168.1.1", "169.254.1.1", "0.0.0.0", "0.1.2.3", "100.64.0.1", "100.127.255.255", "224.0.0.1", "255.255.255.255", "::1", "fd00::1", "fe80::1", "::ffff:10.0.0.1"] { assert!(private(a.parse().unwrap()), "{a}") }
        for a in ["1.1.1.1", "100.63.0.1", "100.128.0.1", "2606:4700::1111"] { assert!(!private(a.parse().unwrap()), "{a}") }
    }
    #[test] fn square_loads_and_scales() {
        let mut s = crate::settings::Settings::default(); s.size_mult = 0.5;
        let mut w = World::new(s);
        assert!(load(&mut w, SQUARE)); assert_eq!(w.rim.len(), 4); assert_eq!(w.spawns.len(), 12); assert_eq!(w.hi, v2(250.0, 250.0));
    }
    #[test] fn axes_and_comments() {
        let mut w = World::new(Default::default());
        assert!(load(&mut w, "<!-- <Wall> --><Axes number='8'/><Wall><Point x='0' y='0'/><Point x='9' y='0'/></Wall>"));
        assert_eq!((w.axes.len(), w.rim.len()), (8, 1));
    }
}
