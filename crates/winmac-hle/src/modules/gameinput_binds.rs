//! Local change: the PC layout's keys can be rebound with `WINMAC_KEYBINDS`.
//!
//! `WINMAC_KEYBINDS="X=Space/C,Y=F,MOVE_UP=Up"`: each entry names an action and the keys (or mouse buttons)
//! that press it, separated by `/`. A listed action loses its default keys; an empty list (`R3=`) unbinds it.
//! Actions not listed keep their defaults: the PC layout of `WINMAC_KEYMAP=pc` (docs/macos.md), except that
//! Space / Enter = A (jump), R = X (reload), Shift = L3 (sprint), Left Ctrl / C / Backspace = B (crouch, back),
//! which is where this title has those actions (upstream's table had Shift = A, Space = X, R = B).
//! Names are case-insensitive. Entries that do not parse are logged and left out.

use super::{
    A, B, DOWN, KeyState, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, PadState, RIGHT, RIGHT_SHOULDER, RIGHT_STICK, UP,
    VIEW, X, Y,
};

/// What a bound key does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Act {
    Button(u32),
    LeftTrigger,
    RightTrigger,
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    LookUp,
    LookDown,
    LookLeft,
    LookRight,
    /// Held: movement at walking speed.
    Walk,
}

/// Mouse buttons as their Windows virtual keys; the keyboard's list never holds these.
pub(super) const MOUSE_LEFT: u8 = 0x01;
pub(super) const MOUSE_RIGHT: u8 = 0x02;
pub(super) const MOUSE_MIDDLE: u8 = 0x04;

/// Every action: its name in `WINMAC_KEYBINDS`, what it does, its default keys.
const ACTIONS: [(&str, Act, &[u8]); 25] = [
    // This title's pad layout (checked in game, 12 Dec): A jumps, B crouches, X reloads, L3 sprints.
    ("A", Act::Button(A), &[0x20, 0x0D]),
    ("B", Act::Button(B), &[0xA2, b'C', 0x08]),
    ("X", Act::Button(X), &[b'R']),
    ("Y", Act::Button(Y), &[b'F']),
    ("LB", Act::Button(LEFT_SHOULDER), &[0x09]),
    ("RB", Act::Button(RIGHT_SHOULDER), &[b'Q', b'E']),
    ("LT", Act::LeftTrigger, &[MOUSE_RIGHT]),
    ("RT", Act::RightTrigger, &[MOUSE_LEFT]),
    ("L3", Act::Button(LEFT_STICK), &[0xA0, 0xA1]),
    ("R3", Act::Button(RIGHT_STICK), &[b'Z', MOUSE_MIDDLE]),
    ("VIEW", Act::Button(VIEW), &[b'V']),
    ("MENU", Act::Button(MENU), &[0x1B, b'P']),
    ("DPAD_UP", Act::Button(UP), &[0x26]),
    ("DPAD_DOWN", Act::Button(DOWN), &[0x28]),
    ("DPAD_LEFT", Act::Button(LEFT), &[0x25]),
    ("DPAD_RIGHT", Act::Button(RIGHT), &[0x27]),
    ("MOVE_UP", Act::MoveUp, &[b'W']),
    ("MOVE_DOWN", Act::MoveDown, &[b'S']),
    ("MOVE_LEFT", Act::MoveLeft, &[b'A']),
    ("MOVE_RIGHT", Act::MoveRight, &[b'D']),
    ("LOOK_UP", Act::LookUp, &[b'I']),
    ("LOOK_DOWN", Act::LookDown, &[b'K']),
    ("LOOK_LEFT", Act::LookLeft, &[b'J']),
    ("LOOK_RIGHT", Act::LookRight, &[b'L']),
    ("WALK", Act::Walk, &[0xA4]),
];

/// The first-person switch is read apart from the pad (menu open or not); its default is F7.
const FIRST_PERSON: (&str, &[u8]) = ("FIRST_PERSON", &[0x76]);

/// Key names, as `WINMAC_KEYBINDS` spells them, and their virtual keys (letters and digits are their own).
const NAMES: [(&str, u8); 52] = [
    ("SPACE", 0x20),
    ("ENTER", 0x0D),
    ("RETURN", 0x0D),
    ("TAB", 0x09),
    ("ESC", 0x1B),
    ("ESCAPE", 0x1B),
    ("BACKSPACE", 0x08),
    ("BACK", 0x08),
    ("LSHIFT", 0xA0),
    ("RSHIFT", 0xA1),
    ("LCTRL", 0xA2),
    ("RCTRL", 0xA3),
    ("LALT", 0xA4),
    ("LOPTION", 0xA4),
    ("RALT", 0xA5),
    ("ROPTION", 0xA5),
    ("UP", 0x26),
    ("DOWN", 0x28),
    ("LEFT", 0x25),
    ("RIGHT", 0x27),
    ("INSERT", 0x2D),
    ("DELETE", 0x2E),
    ("HOME", 0x24),
    ("END", 0x23),
    ("PAGEUP", 0x21),
    ("PAGEDOWN", 0x22),
    ("CAPSLOCK", 0x14),
    ("SEMICOLON", 0xBA),
    ("EQUALS", 0xBB),
    ("COMMA", 0xBC),
    ("MINUS", 0xBD),
    ("PERIOD", 0xBE),
    ("SLASH", 0xBF),
    ("GRAVE", 0xC0),
    ("LBRACKET", 0xDB),
    ("BACKSLASH", 0xDC),
    ("RBRACKET", 0xDD),
    ("QUOTE", 0xDE),
    ("NUM0", 0x60),
    ("NUM1", 0x61),
    ("NUM2", 0x62),
    ("NUM3", 0x63),
    ("NUM4", 0x64),
    ("NUM5", 0x65),
    ("NUM6", 0x66),
    ("NUM7", 0x67),
    ("NUM8", 0x68),
    ("NUM9", 0x69),
    ("MOUSEL", MOUSE_LEFT),
    ("MOUSER", MOUSE_RIGHT),
    ("MOUSEM", MOUSE_MIDDLE),
    ("MOUSE3", MOUSE_MIDDLE),
];

/// The virtual key a name stands for: a letter, a digit, F1–F24, or one of `NAMES`.
pub(super) fn key_named(name: &str) -> Option<u8> {
    let up = name.trim().to_ascii_uppercase();
    if let [c] = up.as_bytes()
        && c.is_ascii_alphanumeric()
    {
        return Some(*c);
    }
    if let Some(n) = up.strip_prefix('F').and_then(|n| n.parse::<u8>().ok())
        && (1..=24).contains(&n)
    {
        return Some(0x6F + n);
    }
    NAMES.iter().find(|(n, _)| *n == up).map(|(_, vk)| *vk)
}

/// The bound keys: (virtual key, action), plus the first-person switch's keys.
#[derive(Debug, PartialEq)]
pub(super) struct Binds {
    table: Vec<(u8, Act)>,
    first_person: Vec<u8>,
}

impl Binds {
    /// The defaults, with `spec`'s entries in place of theirs.
    pub(super) fn parse(spec: &str) -> Self {
        let mut keys: Vec<(&str, Act, Vec<u8>)> = ACTIONS.iter().map(|(n, a, k)| (*n, *a, k.to_vec())).collect();
        let mut first_person = FIRST_PERSON.1.to_vec();
        for entry in spec.split(',').map(str::trim).filter(|e| !e.is_empty()) {
            let Some((name, list)) = entry.split_once('=') else {
                tracing::warn!(entry, "WINMAC_KEYBINDS: an entry without '='; left out");
                continue;
            };
            let name = name.trim().to_ascii_uppercase();
            let mut parsed = Vec::new();
            let mut bad = false;
            for key in list.split('/').map(str::trim).filter(|k| !k.is_empty()) {
                match key_named(key) {
                    Some(vk) => parsed.push(vk),
                    None => {
                        tracing::warn!(entry, key, "WINMAC_KEYBINDS: a key name not known; entry left out");
                        bad = true;
                    }
                }
            }
            if bad {
                continue;
            }
            if name == FIRST_PERSON.0 {
                first_person = parsed;
            } else if let Some(slot) = keys.iter_mut().find(|(n, ..)| *n == name) {
                slot.2 = parsed;
            } else {
                tracing::warn!(entry, "WINMAC_KEYBINDS: an action not known; left out");
            }
        }
        Self {
            table: keys.into_iter().flat_map(|(_, a, k)| k.into_iter().map(move |vk| (vk, a))).collect(),
            first_person,
        }
    }

    fn held(&self, act: Act, down: &impl Fn(u8) -> bool) -> bool {
        self.table.iter().any(|(vk, a)| *a == act && down(*vk))
    }

    /// The pad that `down` (which says whether a key or mouse button is held) presses.
    pub(super) fn pad(&self, down: impl Fn(u8) -> bool) -> PadState {
        let on = |act| f32::from(u8::from(self.held(act, &down)));
        let walk = if self.held(Act::Walk, &down) { 0.42 } else { 1.0 };
        PadState {
            buttons: self
                .table
                .iter()
                .filter_map(|(vk, a)| match a {
                    Act::Button(bit) if down(*vk) => Some(*bit),
                    _ => None,
                })
                .fold(0, |all, bit| all | bit),
            left_trigger: on(Act::LeftTrigger),
            right_trigger: on(Act::RightTrigger),
            left_x: (on(Act::MoveRight) - on(Act::MoveLeft)) * walk,
            left_y: (on(Act::MoveUp) - on(Act::MoveDown)) * walk,
            right_x: on(Act::LookRight) - on(Act::LookLeft),
            right_y: on(Act::LookUp) - on(Act::LookDown),
        }
    }

    /// The keyboard's part: keys bound to mouse buttons are left to `mouse`.
    pub(super) fn keyboard(&self, keys: &[KeyState]) -> PadState {
        self.pad(|vk| vk >= 0x08 && keys.iter().any(|k| k.virtual_key == vk))
    }

    /// The mouse's part: `buttons` bit 0 left, 1 right, 2 middle.
    pub(super) fn mouse(&self, buttons: u32) -> PadState {
        self.pad(|vk| match vk {
            MOUSE_LEFT => buttons & 1 != 0,
            MOUSE_RIGHT => buttons & 2 != 0,
            MOUSE_MIDDLE => buttons & 4 != 0,
            _ => false,
        })
    }

    /// Whether a key bound to `act` is held in `keys`.
    pub(super) fn key_held(&self, act: Act, keys: &[KeyState]) -> bool {
        self.held(act, &|vk| keys.iter().any(|k| k.virtual_key == vk))
    }

    /// Whether a first-person switch key is held in `keys`.
    pub(super) fn first_person_held(&self, keys: &[KeyState]) -> bool {
        self.first_person.iter().any(|vk| keys.iter().any(|k| k.virtual_key == *vk))
    }
}

/// The run's bindings, from `WINMAC_KEYBINDS`.
pub(super) fn current() -> &'static Binds {
    static BINDS: std::sync::OnceLock<Binds> = std::sync::OnceLock::new();
    BINDS.get_or_init(|| {
        let spec = std::env::var("WINMAC_KEYBINDS").unwrap_or_default();
        let binds = Binds::parse(&spec);
        if !spec.trim().is_empty() {
            tracing::info!(spec = spec.trim(), "keyboard: WINMAC_KEYBINDS applied to the PC layout");
        }
        binds
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(vk: u8) -> KeyState {
        KeyState { virtual_key: vk, ..Default::default() }
    }

    #[test]
    fn defaults_are_the_pc_layout() {
        let b = Binds::parse("");
        let pad = b.keyboard(&[key(b'W'), key(0xA4), key(0x20), key(b'F'), key(b'R'), key(0xA0), key(b'C')]);
        assert_eq!(pad.buttons, A | Y | X | LEFT_STICK | B);
        assert!((pad.left_y - 0.42).abs() < 1e-5);
        let m = b.mouse(1 | 4);
        assert_eq!((m.right_trigger, m.left_trigger, m.buttons), (1.0, 0.0, RIGHT_STICK));
        assert!(b.first_person_held(&[key(0x76)]));
    }

    #[test]
    fn a_listed_action_loses_its_defaults() {
        let b = Binds::parse("x = c / Space , move_up=Up, LT=MouseL, RT=, first_person=F8, nope=Q, Y=NotAKey");
        assert_eq!(b.keyboard(&[key(b'C')]).buttons, X | B);
        assert_eq!(b.keyboard(&[key(0x26)]).left_y, 1.0);
        assert_eq!(b.keyboard(&[key(b'W')]).left_y, 0.0);
        let m = b.mouse(1);
        assert_eq!((m.left_trigger, m.right_trigger), (1.0, 0.0));
        assert!(b.first_person_held(&[key(0x77)]) && !b.first_person_held(&[key(0x76)]));
        assert_eq!(b.keyboard(&[key(b'F')]).buttons, Y, "a bad entry keeps the defaults");
        assert!(b.key_held(Act::MoveUp, &[key(0x26)]));
    }

    #[test]
    fn key_names() {
        assert_eq!(key_named("f12"), Some(0x7B));
        assert_eq!(key_named("7"), Some(b'7'));
        assert_eq!(key_named("LShift"), Some(0xA0));
        assert_eq!(key_named("F25"), None);
    }
}
