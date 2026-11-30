use crate::*;

const FILE: &str = "settings.txt";

pub(crate) static MENU_CORNER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub(crate) static MENU_THEME: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub(crate) static MENU_KEY: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub(crate) const CORNERS: [&str; 4] = ["TOP LEFT", "TOP RIGHT", "BOTTOM LEFT", "BOTTOM RIGHT"];

pub(crate) const MENU_KEYS: [(u32, &str); 4] = [(0x73, "F4"), (0x75, "F6"), (0x77, "F8"), (0x2d, "INSERT")];

const NUMBERS: [(&str, &std::sync::atomic::AtomicU32); 3] =
    [("menu_corner", &MENU_CORNER), ("menu_theme", &MENU_THEME), ("menu_key", &MENU_KEY)];

pub(crate) fn menu_key() -> u32 {
    MENU_KEYS[MENU_KEY.load(Ordering::Relaxed) as usize % MENU_KEYS.len()].0
}

fn read_into(text: &str) {
    for line in text.lines() {
        if let Some((key, value)) = line.split_once('=') {
            let (key, value) = (key.trim(), value.trim());
            if let Some((_, n)) = NUMBERS.iter().find(|(k, _)| *k == key) {
                if let Ok(v) = value.parse::<u32>() {
                    n.store(v, Ordering::Relaxed);
                }
            }
        }
    }
    ui::set_theme(MENU_THEME.load(Ordering::Relaxed) as usize);
}

fn written() -> String {
    let mut text = String::new();
    for (key, n) in NUMBERS {
        text.push_str(&format!("{key}={}\n", n.load(Ordering::Relaxed)));
    }
    text
}

pub(crate) fn load_settings() {
    if let Ok(text) = std::fs::read_to_string(data_dir().join(FILE)) {
        read_into(&text);
    }
}

pub(crate) fn save_settings() {
    let _ = std::fs::write(data_dir().join(FILE), written());
}

pub(crate) fn setting(key: &str) -> Option<&'static std::sync::atomic::AtomicBool> {
    SETTINGS.iter().find(|(k, _)| *k == key).map(|(_, f)| *f)
}

const SETTINGS: [(&str, &std::sync::atomic::AtomicBool); 12] = [
    ("mandy_replaces_lucia", &MANDY_REPLACES_LUCIA),
    ("god_mode", &GOD),
    ("never_wanted", &NEVER_WANTED),
    ("infinite_ammo", &INFINITE_AMMO),
    ("auto_repair", &AUTO_REPAIR),
    ("super_jump", &SUPER_JUMP),
    ("super_run", &SUPER_RUN),
    ("fast_swim", &FAST_SWIM),
    ("moon_gravity", &MOON_GRAVITY),
    ("horn_boost", &HORN_BOOST),
    ("hits_launch_targets", &RAM_LAUNCH),
    ("infinite_fuel", &INFINITE_FUEL),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_ignore_junk() {
        let before = written();
        read_into("menu_corner=3\nmenu_key=2\nmenu_theme=nope\njunk\nother=5\n");
        assert_eq!(MENU_CORNER.load(Ordering::Relaxed), 3);
        assert_eq!(menu_key(), MENU_KEYS[2].0);
        let text = written();
        assert!(text.contains("menu_corner=3\n") && text.contains("menu_key=2\n"));
        read_into(&before);
        assert_eq!(written(), before);
    }
}
