mod input_commands;
mod peds_commands;
mod player_commands;
mod vehicles_commands;

use crate::*;

pub(crate) type Command = (&'static str, fn(&[String]));
use mangrove_ui as ui;

pub(crate) fn preview(args: &[String]) {
    ui::use_fonts_from(data_dir().join("fonts"));
    if let Some(theme) = std::env::var("MANGROVE_THEME").ok().and_then(|v| v.parse::<usize>().ok()) {
        ui::set_theme(theme);
    }
    ui::start();
    let input = match std::env::var("MANGROVE_PREVIEW_INPUT").unwrap_or_default().as_str() {
        "xinput" => keys::INPUT_XINPUT,
        "dualsense" => keys::INPUT_DUALSENSE,
        _ => keys::INPUT_KEYBOARD,
    };
    keys::LAST_INPUT.store(input, Ordering::Relaxed);
    let out = args.first().cloned().unwrap_or_else(|| "trainer-preview.png".into());
    let mut menu = Menu::new(TELEPORT_TAB, places());
    if let Some(t) = args.get(1).and_then(|t| t.parse::<usize>().ok()) {
        menu.tab = t.min(TABS.len() - 1);
    }
    match args.get(2).map(String::as_str) {
        Some("places") => {
            menu.tab = TELEPORT_TAB;
            menu.stack.push(Sub::Groups);
            menu.settle();
            menu.step(1);
            menu.step(1);
            menu.pick(None);
        }
        Some("wanted") => {
            menu.tab = WORLD_TAB;
            menu.stack.push(Sub::Wanted);
        }
        Some("time") => {
            menu.tab = WORLD_TAB;
            menu.stack.push(Sub::Time);
        }
        Some("weapons") => {
            menu.tab = WEAPONS_TAB;
            menu.stack.push(Sub::Weapons);
        }
        Some("paint") => {
            menu.tab = VEHICLES_TAB;
            menu.stack.push(Sub::Paint(true));
            menu.settle();
            for _ in 0..args.get(3).and_then(|s| s.parse::<usize>().ok()).unwrap_or(120) {
                menu.step(1);
            }
        }
        _ => {}
    }
    menu.status = "ON FOOT  1254  -3374  6".into();
    menu.message = "Teleported to 1254 -3374 6".into();
    menu.settle();
    menu.step(1);
    if let Some(mut s) = ui::Surface::new(1920, 1080) {
        let v = menu.view();
        s.draw(&v);
        let ok = s.save_png(&out);
        println!("{} {out}", if ok { "wrote" } else { "could not write" });
    }
}

pub(crate) fn run(args: &[String]) -> bool {
    if args.first().map(String::as_str) == Some("--preview") {
        preview(&args[1..]);
        return true;
    }
    let Some(name) = args.first().map(String::as_str) else {
        return false;
    };
    let tables: &[&[Command]] = &[
        &vehicles_commands::COMMANDS,
        &player_commands::COMMANDS,
        &peds_commands::COMMANDS,
        &input_commands::COMMANDS,
        #[cfg(feature = "research")]
        &crate::research::COMMANDS,
    ];
    match tables.iter().flat_map(|t| t.iter()).find(|(n, _)| *n == name) {
        Some((_, command)) => {
            command(args);
            true
        }
        None => false,
    }
}

fn key_code(name: &str) -> Option<u32> {
    let n = name.to_ascii_uppercase();
    Some(match n.as_str() {
        "ENTER" => 0x0d,
        "BACK" => 0x08,
        "ESC" => 0x1b,
        "SPACE" => 0x20,
        "UP" => 0x26,
        "DOWN" => 0x28,
        "LEFT" => 0x25,
        "RIGHT" => 0x27,
        "TAB" => 0x09,
        "SHIFT" => 0xa0,
        "F4" => 0x73,
        _ if n.len() == 1 && n.as_bytes()[0].is_ascii_alphanumeric() => u32::from(n.as_bytes()[0]),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<&'static str> {
        let mut out: Vec<&str> = Vec::new();
        for t in [
            &vehicles_commands::COMMANDS[..],
            &player_commands::COMMANDS[..],
            &peds_commands::COMMANDS[..],
            &input_commands::COMMANDS[..],
        ] {
            out.extend(t.iter().map(|(n, _)| *n));
        }
        #[cfg(feature = "research")]
        out.extend(crate::research::COMMANDS.iter().map(|(n, _)| *n));
        out
    }

    #[test]
    fn command_names_are_unique_flags() {
        let names = all();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len());
        assert!(names.iter().all(|n| n.starts_with("--") && n.len() > 3 && !n.contains(' ')));
    }

    #[test]
    fn unknown_commands_are_not_taken() {
        assert!(!run(&["--no-such-command".to_string()]));
        assert!(!run(&[]));
    }

    #[test]
    fn key_names_map_to_virtual_keys() {
        assert_eq!(key_code("enter"), Some(0x0d));
        assert_eq!(key_code("F4"), Some(0x73));
        assert_eq!(key_code("q"), Some(u32::from(b'Q')));
        assert_eq!(key_code("NOPE"), None);
    }
}
