//! Logging in: the password hashes of nKrawall.cpp and the passwords the player let us keep.
use crate::cfg::Cfg;
use crate::wire::*;

pub type Hash = [u8; 16];
pub fn md5(data: &[u8]) -> Hash {
    const S: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
    let mut a = [0x67452301u32, 0xefcdab89, 0x98badcfe, 0x10325476];
    let mut m = data.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 { m.push(0) }
    m.extend((data.len() as u64 * 8).to_le_bytes());
    for b in m.chunks(64) {
        let w: [u32; 16] = std::array::from_fn(|i| u32::from_le_bytes([b[i * 4], b[i * 4 + 1], b[i * 4 + 2], b[i * 4 + 3]]));
        let [mut q, mut r, mut s, mut t] = a;
        for i in 0..64 {
            let (f, g) = match i / 16 { 0 => (r & s | !r & t, i), 1 => (t & r | !t & s, (5 * i + 1) % 16), 2 => (r ^ s ^ t, (3 * i + 5) % 16), _ => (s ^ (r | !t), 7 * i % 16) };
            let k = (((i + 1) as f64).sin().abs() * 4294967296.0) as u32;
            let x = q.wrapping_add(f).wrapping_add(k).wrapping_add(w[g]).rotate_left(S[i / 16][i % 4]);
            (q, t, s, r) = (t, s, r, r.wrapping_add(x));
        }
        for (x, y) in a.iter_mut().zip([q, r, s, t]) { *x = x.wrapping_add(y) }
    }
    let mut o = [0; 16];
    for (i, x) in a.iter().enumerate() { o[i * 4..i * 4 + 4].copy_from_slice(&x.to_le_bytes()) }
    o
}
fn both(a: &[u8], b: &[u8]) -> Hash { md5(&[a, b].concat()) }

/// What a server asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct Request { pub salt: Hash, pub user: String, pub message: String, pub failed: bool, pub method: String, prefix: String, suffix: String }
impl Request {
    pub fn read(r: &mut Rd) -> Option<Request> {
        let mut salt = [0; 16];
        for i in (0..8).rev() { [salt[2 * i], salt[2 * i + 1]] = r.u().to_le_bytes() }
        let (user, message) = (r.str(), r.str());
        if r.bad { return None }
        let failed = r.end() || r.u() != 0;
        let (method, prefix, suffix) = if r.end() { ("bmd5".into(), String::new(), String::new()) } else { (r.str(), r.str(), r.str()) };
        if r.bad { None } else { Some(Request { salt, user, message, failed, method, prefix, suffix }) }
    }
    pub fn known(&self) -> bool { ["md5", "bmd5", "sha1"].contains(&&*self.method) }
    pub fn key(&self) -> String { format!("{}|{}|{}", self.method, self.prefix, self.suffix) }
    pub fn hash(&self, user: &str, pw: &str) -> Hash {
        // the old method takes the letters as they are, with the zero at the end
        if self.method == "bmd5" { return md5(&pw.chars().map(|c| c as u32 as u8).chain([0]).collect::<Vec<_>>()) }
        let fill = |s: &str| s.replace("%u", user);
        md5(format!("{}{pw}{}", fill(&self.prefix), fill(&self.suffix)).as_bytes())
    }
    /// The answer. The password never travels: its hash is mixed with the server's salt and address.
    pub fn answer(&self, hash: &Hash, user: &str, aborted: bool, automatic: bool, server: &str) -> Vec<u16> {
        let salt = if self.method == "bmd5" { self.salt } else { both(&self.salt, &md5(server.as_bytes())) };
        let h = if aborted { [0; 16] } else { both(hash, &salt) };
        let mut d: Vec<u16> = (0..8).rev().map(|i| u16::from_le_bytes([h[2 * i], h[2 * i + 1]])).collect();
        put_str(&mut d, user);
        d.extend([aborted as u16, automatic as u16]);
        put_str(&mut d, server);
        d
    }
}

/// A password the player told us to keep, as a hash.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept { pub user: String, pub key: String, pub hash: Hash, pub save: bool }
impl Kept {
    /// `PASSWORD 1 sixteen numbers, method, user`, the numbers from the last to the first.
    pub fn line(&self) -> String {
        let n: Vec<String> = self.hash.iter().rev().map(|b| b.to_string()).collect();
        format!("PASSWORD 1 {}  {} {}\n", n.join(" "), self.key.replace('%', "%25").replace(' ', "%20"), self.user)
    }
    pub fn read(l: &str) -> Option<Kept> {
        let mut w = l.trim().strip_prefix("PASSWORD 1 ")?.trim_start();
        let mut next = || { let (a, b) = w.split_once(' ')?; w = b.trim_start(); Some(a) };
        let mut hash = [0; 16];
        for i in (0..16).rev() { hash[i] = next()?.parse().ok()? }
        let key = next()?.replace("%20", " ").replace("%25", "%");
        Some(Kept { user: w.to_string(), key, hash, save: true })
    }
}
impl Cfg {
    pub fn kept(&self, r: &Request) -> Option<Hash> { let k = r.key(); self.logins.iter().find(|p| p.user == r.user && p.key == k).map(|p| p.hash) }
    pub fn keep(&mut self, r: &Request, user: &str, hash: Option<Hash>) {
        let key = r.key();
        self.logins.retain(|p| p.user != user || p.key != key);
        let mode = self.i("PASSWORD_STORAGE");
        // the server names the user and the method: with a line break in them it could write settings into our file
        let plain = !user.chars().chain(key.chars()).any(char::is_control);
        if let (Some(hash), true) = (hash, mode >= 0) { self.logins.push(Kept { user: user.into(), key, hash, save: mode > 0 && plain }) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hex(h: Hash) -> String { h.iter().map(|b| format!("{b:02x}")).collect() }
    fn ask(method: &str) -> Request { Request { salt: *b"0123456789abcdef", user: "tester".into(), message: "m".into(), failed: false, method: method.into(), prefix: "%u:x y:".into(), suffix: "%z".into() } }
    #[test] fn md5_matches_its_standard() {
        for (s, h) in [("", "d41d8cd98f00b204e9800998ecf8427e"), ("abc", "900150983cd24fb0d6963f7d28e17f72"), ("12345678901234567890123456789012345678901234567890123456789012345678901234567890", "57edf4a22be3c955ac49da2e2107b67a")] { assert_eq!(hex(md5(s.as_bytes())), h) }
    }
    #[test] fn requests_and_answers() {
        let mut d: Vec<u16> = (0..8).map(|i| i * 257).collect();
        put_str(&mut d, "tester"); put_str(&mut d, "Please log in"); d.push(1);
        let old = Request::read(&mut Rd::new(&d)).unwrap();
        assert_eq!((old.salt[14], old.salt[0], &*old.method, old.failed), (0, 7, "bmd5", true));
        assert_eq!(hex(old.hash("tester", "abc")), hex(md5(b"abc\0")));
        assert!(Request::read(&mut Rd::new(&d[..9])).is_none());
        let r = ask("md5");
        assert_eq!(r.hash("tester", "pw"), md5(b"tester:x y:pw%z"));
        let h = r.hash("tester", "pw");
        let a = r.answer(&h, "tester", false, true, "127.0.0.1:4534");
        let salt = both(&r.salt, &md5(b"127.0.0.1:4534"));
        assert_eq!(a[7], u16::from_le_bytes([both(&h, &salt)[0], both(&h, &salt)[1]]));
        let mut q = Rd::new(&a[8..]);
        assert_eq!((q.str(), q.u(), q.u(), q.str(), q.end()), ("tester".into(), 0, 1, "127.0.0.1:4534".into(), true));
        assert!(r.answer(&h, "tester", true, false, "x")[..8].iter().all(|w| *w == 0), "nothing of the password in a cancelled login");
    }
    #[test] fn kept_passwords() {
        let (mut c, r) = (Cfg::new(), ask("md5"));
        let h = r.hash("tester", "pw");
        c.set("PASSWORD_STORAGE", "-1"); c.keep(&r, "tester", Some(h)); assert_eq!(c.kept(&r), None);
        c.set("PASSWORD_STORAGE", "0"); c.keep(&r, "tester", Some(h)); assert_eq!((c.kept(&r), c.logins[0].save), (Some(h), false));
        c.set("PASSWORD_STORAGE", "1"); c.keep(&r, "tester", Some(h)); assert_eq!(c.logins.len(), 1);
        assert_eq!(c.kept(&ask("bmd5")), None);
        assert_eq!(Kept::read(&c.logins[0].line()).as_ref(), Some(&c.logins[0]));
        c.keep(&r, "tester", None); assert!(c.logins.is_empty());
        let mut evil = ask("md5"); evil.suffix = "\nMASTER_SERVER x\n".into();
        c.keep(&evil, "tester", Some(h)); c.keep(&r, "a\nMASTER_SERVER x", Some(h));
        assert!(c.logins.len() == 2 && c.logins.iter().all(|p| !p.save), "a server must not write lines into user.cfg");
    }
}
