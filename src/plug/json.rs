//! JSON, for plugin.json, the shared list and scripts.
#[derive(Clone, PartialEq, Debug)]
pub enum Json { Null, Bool(bool), Num(f64), Str(String), List(Vec<Json>), Obj(Vec<(String, Json)>) }
static NONE: Json = Json::Null;

struct P<'a> { b: &'a [u8], i: usize }
impl P<'_> {
    fn skip(&mut self) { while matches!(self.b.get(self.i), Some(b' ' | b'\t' | b'\r' | b'\n')) { self.i += 1 } }
    fn eat(&mut self, c: u8) -> Option<()> { self.skip(); if self.b.get(self.i) == Some(&c) { self.i += 1; Some(()) } else { None } }
    fn word(&mut self, w: &str, v: Json) -> Option<Json> { if self.b[self.i..].starts_with(w.as_bytes()) { self.i += w.len(); Some(v) } else { None } }
    fn hex(&mut self) -> Option<u32> { let s = self.b.get(self.i..self.i + 4)?; if !s.iter().all(u8::is_ascii_hexdigit) { return None } self.i += 4; u32::from_str_radix(std::str::from_utf8(s).ok()?, 16).ok() }
    fn string(&mut self) -> Option<String> {
        self.eat(b'"')?;
        let mut o: Vec<u8> = vec![];
        loop {
            let c = *self.b.get(self.i)?; self.i += 1;
            match c {
                b'"' => return String::from_utf8(o).ok(),
                b'\\' => {
                    let e = *self.b.get(self.i)?; self.i += 1;
                    let ch = match e {
                        b'n' => '\n', b't' => '\t', b'r' => '\r', b'b' => '\u{8}', b'f' => '\u{c}', b'"' | b'\\' | b'/' => e as char,
                        b'u' => {
                            let mut k = self.hex()?;
                            if (0xD800..0xDC00).contains(&k) && self.b[self.i..].starts_with(b"\\u") { let at = self.i; self.i += 2; let l = self.hex()?; if (0xDC00..0xE000).contains(&l) { k = 0x10000 + ((k - 0xD800) << 10) + (l - 0xDC00) } else { self.i = at } }
                            char::from_u32(k).unwrap_or('?')
                        }
                        _ => return None,
                    };
                    o.extend(ch.encode_utf8(&mut [0; 4]).bytes());
                }
                0..=31 => return None,
                _ => o.push(c),
            }
        }
    }
    fn value(&mut self, deep: u32) -> Option<Json> {
        if deep > 40 { return None }
        self.skip();
        match *self.b.get(self.i)? {
            b'n' => self.word("null", Json::Null), b't' => self.word("true", Json::Bool(true)), b'f' => self.word("false", Json::Bool(false)),
            b'"' => self.string().map(Json::Str),
            b'[' => { self.i += 1; let mut v = vec![]; if self.eat(b']').is_some() { return Some(Json::List(v)) } loop { v.push(self.value(deep + 1)?); if self.eat(b',').is_none() { self.eat(b']')?; return Some(Json::List(v)) } } }
            b'{' => { self.i += 1; let mut v = vec![]; if self.eat(b'}').is_some() { return Some(Json::Obj(v)) } loop { self.skip(); let k = self.string()?; self.eat(b':')?; v.push((k, self.value(deep + 1)?)); if self.eat(b',').is_none() { self.eat(b'}')?; return Some(Json::Obj(v)) } } }
            _ => { let s = self.i; while matches!(self.b.get(self.i), Some(b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')) { self.i += 1 } std::str::from_utf8(&self.b[s..self.i]).ok()?.parse().ok().filter(|x: &f64| x.is_finite()).map(Json::Num) }
        }
    }
}
impl Json {
    pub fn parse(b: &[u8]) -> Option<Json> { let mut p = P { b, i: 0 }; let v = p.value(0)?; p.skip(); if p.i == b.len() { Some(v) } else { None } }
    pub fn get(&self, k: &str) -> &Json { match self { Json::Obj(v) => v.iter().find(|x| x.0 == k).map_or(&NONE, |x| &x.1), _ => &NONE } }
    pub fn str(&self) -> &str { match self { Json::Str(s) => s, _ => "" } }
    pub fn num(&self) -> f64 { match self { Json::Num(n) => *n, _ => 0.0 } }
    pub fn list(&self) -> &[Json] { match self { Json::List(v) => v, _ => &[] } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn json_reads_what_it_should_and_nothing_else() {
        let j = Json::parse(br#" {"a":[1,-2.5e1,true,null],"b":"x\u00e9\n\ud83d\ude00","c":{}} "#).unwrap();
        assert_eq!((j.get("a").list()[1].num(), j.get("b").str(), j.get("c")), (-25.0, "x\u{e9}\n\u{1f600}", &Json::Obj(vec![])));
        for s in ["", "{", "[1,]", "{\"a\"}", "\"\\x\"", "\"\n\"", "1 2", "nul", "[1e999]", "-", "\"\\u12", "\"\\ud800\\u"] { assert_eq!(Json::parse(s.as_bytes()), None, "{s}") }
        assert_eq!(Json::parse("[".repeat(100000).as_bytes()), None);
    }
}
