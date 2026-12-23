//! Key binds, under the original action names. The built-in set has every turn key twice or more.
pub type Binds = Vec<(u16, String)>;

const BASE: &str = "S CYCLE_TURN_LEFT,D CYCLE_TURN_LEFT,F CYCLE_TURN_LEFT,W CYCLE_TURN_LEFT,E CYCLE_TURN_LEFT,\
J CYCLE_TURN_RIGHT,K CYCLE_TURN_RIGHT,L CYCLE_TURN_RIGHT,I CYCLE_TURN_RIGHT,O CYCLE_TURN_RIGHT,\
SPACE CYCLE_BRAKE_TOGGLE,A GLANCE_LEFT,Q GLANCE_LEFT,P GLANCE_RIGHT,; GLANCE_RIGHT,V GLANCE_BACK,\
RETURN CHAT,TAB SCORE,ESCAPE INGAME_MENU,PAGEUP MESS_UP,PAGEDOWN MESS_DOWN,END MESS_END,` CONSOLE_INPUT,F13 SCREENSHOT,PRINTSCREEN SCREENSHOT,PAUSE PAUSE_GAME,C SWITCH_VIEW";
/// What can be bound, in the order of the original menus.
pub const PLAYER: &str = "CYCLE_TURN_LEFT CYCLE_TURN_RIGHT CYCLE_BRAKE CYCLE_BRAKE_TOGGLE CHAT TOGGLE_SPECTATOR";
pub const CAMERA: &str = "SWITCH_VIEW LOOK_LEFT LOOK_RIGHT BANK_UP BANK_DOWN GLANCE_LEFT GLANCE_RIGHT GLANCE_BACK GLANCE_FORWARD ZOOM_IN ZOOM_OUT MOVE_LEFT MOVE_RIGHT MOVE_UP MOVE_DOWN MOVE_FORWARD MOVE_BACK";
pub const GLOBAL: &str = "TOGGLE_MOUSEGRAB TOGGLE_FULLSCREEN SCREENSHOT SCORE RELOAD_TEXTURES PAUSE_GAME INGAME_MENU CONSOLE_INPUT MESS_UP MESS_DOWN MESS_END";

const ROWS: [(&str, u16); 4] = [("1234567890-=", 0x02), ("QWERTYUIOP[]", 0x10), ("ASDFGHJKL;'`", 0x1E), ("ZXCVBNM,./", 0x2C)];
const NAMES: [(&str, u16); 50] = [
    ("ESCAPE", 0x01), ("BACKSPACE", 0x0E), ("TAB", 0x0F), ("RETURN", 0x1C), ("SPACE", 0x39), ("BACKSLASH", 0x2B), ("NONUSBACKSLASH", 0x56), ("LCTRL", 0x1D), ("RCTRL", 0x11D), ("LSHIFT", 0x2A), ("RSHIFT", 0x36),
    ("LALT", 0x38), ("RALT", 0x138), ("CAPSLOCK", 0x3A), ("UP", 0x148), ("DOWN", 0x150), ("LEFT", 0x14B), ("RIGHT", 0x14D), ("INSERT", 0x152), ("DELETE", 0x153), ("HOME", 0x147), ("END", 0x14F), ("PAGEUP", 0x149), ("PAGEDOWN", 0x151),
    ("KEYPAD_7", 0x47), ("KEYPAD_8", 0x48), ("KEYPAD_9", 0x49), ("KEYPAD_4", 0x4B), ("KEYPAD_5", 0x4C), ("KEYPAD_6", 0x4D), ("KEYPAD_1", 0x4F), ("KEYPAD_2", 0x50), ("KEYPAD_3", 0x51), ("KEYPAD_0", 0x52), ("KEYPAD_PERIOD", 0x53),
    ("KEYPAD_ENTER", 0x11C), ("KEYPAD_PLUS", 0x4E), ("KEYPAD_MINUS", 0x4A), ("KEYPAD_MULTIPLY", 0x37), ("KEYPAD_DIVIDE", 0x135), ("PRINTSCREEN", 0x137), ("PAUSE", 0x45), ("F13", 0x64),
    ("MOUSE_1", 0x201), ("MOUSE_2", 0x202), ("MOUSE_3", 0x203), ("MOUSE_4", 0x204), ("MOUSE_5", 0x205), ("SCROLLLOCK", 0x46), ("NUMLOCK", 0x145),
];
/// Windows scan codes (set 1; 0x100 marks the extended keys, 0x200 mouse buttons) by SDL name.
pub fn code(n: &str) -> Option<u16> {
    if n.len() == 1 { return ROWS.iter().find_map(|(r, b)| r.find(n).map(|i| b + i as u16)) }
    let n = match n { "LEFT_CTRL" => "LCTRL", "RIGHT_CTRL" => "RCTRL", "LEFT_SHIFT" => "LSHIFT", "RIGHT_SHIFT" => "RSHIFT", "LEFT_ALT" => "LALT", "RIGHT_ALT" => "RALT", "\\" => "BACKSLASH", n => n };
    if let Some(k) = NAMES.iter().find(|k| k.0 == n) { return Some(k.1) }
    match n.strip_prefix('F')?.parse::<u16>().ok()? { k @ 1..=10 => Some(0x3A + k), k @ 11..=12 => Some(0x4C + k), _ => None }
}
pub fn name(c: u16) -> String {
    if let Some(k) = NAMES.iter().find(|k| k.1 == c) { return k.0.into() }
    if let Some((r, b)) = ROWS.iter().find(|(r, b)| c >= *b && c < b + r.len() as u16) { return r[(c - b) as usize..=(c - b) as usize].into() }
    match c { 0x3B..=0x44 => format!("F{}", c - 0x3A), 0x57 | 0x58 => format!("F{}", c - 0x4C), _ => format!("{c}") }
}
/// The name the menus show, as SDL spells it.
pub fn shown(c: u16) -> String { match c { 0x201..=0x205 => format!("mouse button {}", c - 0x200), _ => name(c).to_lowercase().replace("keypad_", "keypad ").replace("lctrl", "left ctrl").replace("rctrl", "right ctrl").replace("lshift", "left shift").replace("rshift", "right shift").replace("lalt", "left alt").replace("ralt", "right alt").replace("pageup", "page up").replace("pagedown", "page down").replace("backslash", "\\") } }
fn known(a: &str) -> bool { [PLAYER, CAMERA, GLOBAL].iter().any(|l| l.split(' ').any(|x| x == a)) || a.strip_prefix("INSTANT_CHAT_").is_some_and(|n| n.parse::<u8>().is_ok()) || a.strip_prefix("PLUGIN:").and_then(|p| p.split_once(':')).is_some_and(|(i, a)| crate::plug::pack::id_ok(i) && crate::plug::pack::key_ok(a)) }
/// One `KEYBOARD SCANCODE_x PLAYER_BIND action player` line. Global binds have player 0.
pub fn read(l: &str) -> Option<(u16, String)> {
    let w: Vec<&str> = l.split_whitespace().collect();
    let ["KEYBOARD", key, "PLAYER_BIND", what, ref rest @ ..] = w[..] else { return None };
    if rest.first().is_some_and(|p| *p != "0" && *p != "1") || !known(what) { return None }
    let k = key.strip_prefix("SCANCODE_")?;
    Some((code(k).or_else(|| k.parse().ok())?, what.into()))
}
/// Without both turn keys the base set is used. Otherwise the keys stay as they are, as in the original.
pub fn complete(mut b: Binds) -> Binds {
    let base: Binds = BASE.split(',').filter_map(|b| b.split_once(' ')).filter_map(|(k, a)| Some((code(k)?, a.to_string()))).collect();
    let has = |b: &Binds, a: &str| b.iter().any(|x| x.1 == a);
    if !has(&b, "CYCLE_TURN_LEFT") || !has(&b, "CYCLE_TURN_RIGHT") { return base }
    // there must always be a way to the menu
    if !b.iter().any(|x| x.0 == 1) { b.push((1, "INGAME_MENU".into())) }
    b
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reads_the_experimental_format() {
        assert_eq!(read(" KEYBOARD   SCANCODE_F2 PLAYER_BIND INSTANT_CHAT_2 1"), Some((0x3C, "INSTANT_CHAT_2".into())));
        assert_eq!(read("KEYBOARD SCANCODE_; PLAYER_BIND GLANCE_RIGHT 1").unwrap().0, 0x27);
        assert_eq!(read("KEYBOARD SCANCODE_J PLAYER_BIND CYCLE_TURN_RIGHT 2"), None);
    }
    #[test] fn keys_of_the_player_stay_as_they_are() {
        let own: Binds = [(0x1F, "CYCLE_TURN_LEFT"), (0x24, "CYCLE_TURN_RIGHT"), (1, "INGAME_MENU")].map(|(k, a)| (k, a.to_string())).into();
        assert_eq!(complete(own.clone()), own);
        assert_eq!(complete(own[..2].to_vec()), own);
        assert_eq!(complete(own[..1].to_vec()).len(), 27);
    }
    #[test] fn every_key_name_reads_back() {
        for b in complete(vec![]) { assert!(known(&b.1), "{}", b.1); assert_eq!(code(&name(b.0)), Some(b.0)); }
        assert_eq!(complete(vec![]).len(), 27);
        assert_eq!((code("S"), code("J"), code("SPACE"), code("P"), code("F12")), (Some(0x1F), Some(0x24), Some(0x39), Some(0x19), Some(0x58)));
    }
}
