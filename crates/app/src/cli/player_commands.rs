use super::*;

pub(super) const COMMANDS: [Command; 16] = [
    ("--wanted", cmd_wanted),
    ("--super-jump", cmd_super_jump),
    ("--ammo-stacks", cmd_ammo_stacks),
    ("--give", cmd_give),
    ("--item", cmd_item),
    ("--ammo", cmd_ammo),
    ("--waypoint", cmd_waypoint),
    ("--clone-me", cmd_clone_me),
    ("--where", cmd_where),
    ("--tp-raw", cmd_tp_raw),
    ("--tp", cmd_tp),
    ("--toggle", cmd_toggle),
    ("--time", cmd_time),
    ("--up", cmd_up),
    ("--god-test", cmd_god_test),
    ("--add-cash", cmd_add_cash),
];

fn cmd_wanted(args: &[String]) {
    let n = args.get(1).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let before = game::wanted_level(&g);
            let r = game::set_wanted(&g, n);
            std::thread::sleep(Duration::from_millis(300));
            format!("{r:?}, level {before:?} -> {:?}", game::wanted_level(&g))
        },
    );
    log(&format!("--wanted {n}: {r}"));
}

fn cmd_super_jump(_args: &[String]) {
    let r = find_game().map_or_else(|| "no game".to_string(), |g| super_jump_now(&g));
    log(&format!("--super-jump: {r}"));
}

fn cmd_ammo_stacks(_args: &[String]) {
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            game::ammo_stacks(&g)
                .into_iter()
                .map(|(h, q, _)| {
                    let name = weapons::AMMO.iter().find(|a| a.1 == h).map_or("?", |a| a.0);
                    format!("{name} {q}")
                })
                .collect::<Vec<_>>()
                .join(", ")
        },
    );
    log(&format!("--ammo-stacks: {r}"));
}

fn cmd_give(args: &[String]) {
    let want = args[1..].join(" ");
    let w = weapons::WEAPONS.iter().find(|w| matches(w.name, &want));
    let r = match (find_game(), w) {
        (Some(g), Some(w)) => game::give_weapon(&g, w).unwrap_or_else(|e| e),
        (None, _) => "no game".into(),
        (_, None) => format!("no weapon like {want}"),
    };
    log(&format!("--give {want}: {r}"));
}

fn cmd_item(args: &[String]) {
    let i = args.get(1).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0).min(ITEMS.len() - 1);
    let (name, hash, slot, n) = ITEMS[i];
    let r = find_game()
        .map_or_else(|| "no game".to_string(), |g| game::give_root_item(&g, hash, slot, n, name).unwrap_or_else(|e| e));
    log(&format!("--item {i}: {r}"));
}

fn cmd_ammo(args: &[String]) {
    let n = args.get(1).and_then(|s| s.parse::<u64>().ok()).unwrap_or(999);
    let r = find_game().map_or_else(|| "no game".to_string(), |g| game::fill_ammo(&g, n).unwrap_or_else(|e| e));
    log(&format!("--ammo {n}: {r}"));
}

fn cmd_waypoint(args: &[String]) {
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            if args.get(1).map(String::as_str) == Some("go") {
                to_waypoint(&g)
            } else {
                format!("{:?}", waypoint(&g))
            }
        },
    );
    log(&format!("--waypoint: {r}"));
}

fn cmd_clone_me(_args: &[String]) {
    let r = find_game().map_or_else(|| "no game".to_string(), |g| game::clone_me(&g).unwrap_or_else(|e| e));
    log(&format!("--clone-me: {r}"));
}

fn cmd_where(_args: &[String]) {
    let r = find_game().and_then(|g| body(&g).and_then(|b| position(&g, &b).map(|p| (p, b.vehicle))));
    log(&format!("--where: {r:?}"));
}

fn cmd_tp_raw(args: &[String]) {
    let v: Vec<f32> = args[1..].iter().filter_map(|s| s.parse::<f32>().ok()).collect();
    let r = match (find_game(), v.len()) {
        (Some(g), 3) => game::place_body(&g, [v[0], v[1], v[2]]),
        (None, _) => "no game".into(),
        _ => "usage: --tp-raw x y z".into(),
    };
    log(&format!("--tp-raw {v:?}: {r}"));
}

fn cmd_tp(args: &[String]) {
    let v: Vec<f32> = args[1..].iter().filter_map(|s| s.parse::<f32>().ok()).collect();
    let r = match (find_game(), v.len()) {
        (Some(g), 3) => teleport(&g, [v[0], v[1], v[2]]),
        (None, _) => "no game".into(),
        _ => "usage: --tp x y z".into(),
    };
    log(&format!("--tp {v:?}: {r}"));
}

fn cmd_toggle(args: &[String]) {
    let r = match (args.get(1).and_then(|k| settings::setting(k)), args.get(2).map(String::as_str)) {
        (Some(flag), Some(v @ ("0" | "1"))) => {
            flag.store(v == "1", Ordering::Relaxed);
            settings::save_settings();
            format!("{} = {v}", args[1])
        }
        _ => "usage: --toggle <name from settings.txt> <0|1>".into(),
    };
    log(&format!("--toggle: {r}"));
}

fn cmd_time(args: &[String]) {
    let h = args.get(1).and_then(|s| s.parse::<u32>().ok()).unwrap_or(12).min(23);
    let r =
        find_game().map_or_else(|| "no game".to_string(), |g| format!("{h:02}:00 {}", game::set_time_of_day(&g, h, 0)));
    log(&format!("--time: {r}"));
}

fn cmd_up(args: &[String]) {
    let up = args.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(12.0);
    let r = find_game().map_or_else(|| "no game".to_string(), |g| forward(&g, 0.0, up));
    log(&format!("--up {up}: {r}"));
}

fn cmd_god_test(args: &[String]) {
    let up = args.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(12.0);
    let Some(g) = find_game() else {
        log("--god-test: no game");
        return;
    };
    GOD.store(args.get(2).map(String::as_str) != Some("off"), Ordering::Relaxed);
    std::thread::spawn(god_loop);
    std::thread::sleep(Duration::from_millis(1500));
    let show = |tag: &str| {
        let h = health_block(&g);
        let f = |o: u64| h.and_then(|h| g.read::<4>(h + o)).map(f32::from_le_bytes).unwrap_or(f32::NAN);
        log(&format!(
            "--god-test {tag}: block {h:x?} +18 {:.1} +2c {:.1} +40 {:.1} max {:.1}",
            f(0x18),
            f(0x2c),
            f(0x40),
            f(0x38)
        ));
    };
    show("before");
    log(&format!("--god-test up {up}: {}", forward(&g, 0.0, up)));
    for i in 0..32 {
        std::thread::sleep(Duration::from_millis(250));
        show(&format!("{:.2} s", (i + 1) as f32 * 0.25));
    }
    GOD.store(false, Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(600));
}

fn cmd_add_cash(args: &[String]) {
    let n = args.get(1).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
    let m = find_game().map_or_else(|| "no game".to_string(), |g| add_cash(&g, n));
    log(&format!("--add-cash {n}: {m}"));
}
