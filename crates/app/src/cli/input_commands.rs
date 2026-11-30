use super::*;

pub(super) const COMMANDS: [Command; 4] =
    [("--press", cmd_press), ("--pad", cmd_pad), ("--menu", cmd_menu), ("--menu-shot", cmd_menu_shot)];

fn cmd_press(args: &[String]) {
    let names: Vec<u32> =
        args[1..].iter().take_while(|a| a.parse::<u64>().is_err()).filter_map(|a| key_code(a)).collect();
    let ms = args.iter().find_map(|a| a.parse::<u64>().ok()).unwrap_or(150);
    let r = keys::press_for_game(&names, std::time::Duration::from_millis(ms))
        .map_or_else(|e| e, |_| format!("{} keys held {ms} ms", names.len()));
    log(&format!("--press: {r}"));
}

fn cmd_pad(args: &[String]) {
    let mut steps: Vec<(keys::XInputGamepad, std::time::Duration)> = Vec::new();
    let mut bad = Vec::new();
    for step in args[1..].split(|a| a == "/") {
        let mut pad = keys::XInputGamepad::default();
        let mut ms = 500u64;
        for a in step {
            let up = a.to_ascii_uppercase();
            let (name, value) = up.split_once('=').map_or((up.as_str(), None), |(n, v)| (n, v.parse::<f32>().ok()));
            let axis = |v: Option<f32>| (v.unwrap_or(1.0).clamp(-1.0, 1.0) * 32767.0) as i16;
            let trigger = |v: Option<f32>| (v.unwrap_or(1.0).clamp(0.0, 1.0) * 255.0) as u8;
            match name {
                "LT" => pad.lt = trigger(value),
                "RT" => pad.rt = trigger(value),
                "LX" => pad.lx = axis(value),
                "LY" => pad.ly = axis(value),
                "RX" => pad.rx = axis(value),
                "RY" => pad.ry = axis(value),
                n if n.parse::<u64>().is_ok() => ms = n.parse().unwrap_or(500),
                n => match keys::PAD_BUTTONS.iter().find(|(b, _)| *b == n) {
                    Some((_, bit)) => pad.buttons |= bit,
                    None => bad.push(a.clone()),
                },
            }
        }
        steps.push((pad, std::time::Duration::from_millis(ms.min(60_000))));
    }
    let total: u128 = steps.iter().map(|(_, d)| d.as_millis()).sum();
    let r = if bad.is_empty() {
        keys::pad_sequence(&steps).map_or_else(|e| e, |_| format!("pad held {total} ms in {} steps", steps.len()))
    } else {
        format!("unknown: {} (buttons A B X Y LB RB START BACK LS RS UP DOWN LEFT RIGHT, LT RT [=0..1], LX LY RX RY [=-1..1], then ms)", bad.join(" "))
    };
    log(&format!("--pad: {r}"));
}

fn cmd_menu(args: &[String]) {
    for a in &args[1..] {
        match a.as_str() {
            "open" => OPEN.store(true, Ordering::Relaxed),
            "close" => OPEN.store(false, Ordering::Relaxed),
            other => {
                if let Some(vk) = key_code(other) {
                    if let Ok(mut q) = KEYS.lock() {
                        q.push_back(vk);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(120));
                }
            }
        }
    }
    log("--menu: done");
}

fn cmd_menu_shot(args: &[String]) {
    let path = args.get(1).cloned().unwrap_or_else(|| data_dir().join("menu-shot.png").to_string_lossy().into_owned());
    if let Ok(mut s) = MENU_SHOT.lock() {
        *s = Some((path.clone(), None));
    }
    let t = std::time::Instant::now();
    let r = loop {
        if let Some((_, Some(r))) = MENU_SHOT.lock().ok().and_then(|s| s.clone()) {
            break r;
        }
        if t.elapsed() > std::time::Duration::from_secs(5) {
            break "the menu did not draw".into();
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    };
    if let Ok(mut s) = MENU_SHOT.lock() {
        *s = None;
    }
    log(&format!("--menu-shot: {path}: {r}"));
}
