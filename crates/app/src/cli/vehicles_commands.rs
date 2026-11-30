use super::*;

pub(super) const COMMANDS: [Command; 11] = [
    ("--spawn-index", cmd_spawn_index),
    ("--spawn", cmd_spawn),
    ("--vehicles", cmd_vehicles),
    ("--spawn-model", cmd_spawn_model),
    ("--stream", cmd_stream),
    ("--finish", cmd_finish),
    ("--enter-nearest", cmd_enter_nearest),
    ("--repair", cmd_repair),
    ("--paint", cmd_paint),
    ("--car-item", cmd_car_item),
    ("--boost", cmd_boost),
];

fn cmd_spawn_index(args: &[String]) {
    let i = args.get(1).and_then(|s| s.parse::<usize>().ok()).unwrap_or(usize::MAX);
    let r = match (find_game(), vehicles::MODELS.get(i)) {
        (Some(g), Some(m)) => format!(
            "{} {:016x} {}: {}",
            i,
            m.id,
            m.name,
            game::spawn_with(&g, m, args.get(2).map(String::as_str) != Some("ground"))
        ),
        (None, _) => "no game".into(),
        (_, None) => format!("index from 0 to {}", vehicles::MODELS.len() - 1),
    };
    log(&format!("--spawn-index: {r}"));
}

fn cmd_spawn(args: &[String]) {
    let want = args[1..].join(" ");
    let m = vehicles::MODELS.iter().find(|m| matches(m.name, &want));
    let r = match (find_game(), m) {
        (Some(g), Some(m)) => spawn(&g, m),
        (None, _) => "no game".into(),
        (_, None) => format!("no model like {want}"),
    };
    log(&format!("--spawn {want}: {r}"));
}

fn cmd_vehicles(_args: &[String]) {
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let me = body(&g).and_then(|b| position(&g, &b)).unwrap_or([0.0; 3]);
            let mut v: Vec<(f32, String, [f32; 3])> = game::vehicle_list(&g)
                .into_iter()
                .map(|(_, p, m)| {
                    let d = ((p[0] - me[0]).powi(2) + (p[1] - me[1]).powi(2) + (p[2] - me[2]).powi(2)).sqrt();
                    let n =
                        vehicles::MODELS.iter().find(|x| x.id == m).map_or(format!("0x{m:x}"), |x| x.name.to_string());
                    (d, n, p)
                })
                .collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v.iter()
                .take(25)
                .map(|(d, n, p)| format!("{d:.0}m {n} ({:.0} {:.0} {:.0})", p[0], p[1], p[2]))
                .collect::<Vec<_>>()
                .join("; ")
        },
    );
    log(&format!("--vehicles: {r}"));
}

fn cmd_spawn_model(args: &[String]) {
    let model = args.get(1).and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| match game::character_table(&g).into_iter().find(|(_, m)| *m == model) {
            Some((key, _)) => game::spawn_model(&g, key, model).unwrap_or_else(|e| e),
            None => "not in the character table".into(),
        },
    );
    log(&format!("--spawn-model: {r}"));
}

fn cmd_stream(args: &[String]) {
    let model = args.get(1).and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
    let r = match (find_game(), model) {
        (_, 0) => "usage: --stream <model hex>".to_string(),
        (None, _) => "no game".to_string(),
        (Some(g), m) => {
            let t = std::time::Instant::now();
            let r = game::stream_model(&g, m, std::time::Duration::from_secs(20))
                .map(|_| format!("loaded in {} ms", t.elapsed().as_millis()));
            game::release_stream(&g);
            r.unwrap_or_else(|e| e)
        }
    };
    log(&format!("--stream: {r}"));
}

fn cmd_finish(args: &[String]) {
    let req = args.get(1).and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok());
    if let (Some(g), Some(req)) = (find_game(), req) {
        game::finish_request(&g, req);
    }
    log("--finish: done");
}

fn cmd_enter_nearest(_args: &[String]) {
    let r =
        find_game().map_or_else(|| "no game".to_string(), |g| game::enter_nearest_vehicle(&g).unwrap_or_else(|e| e));
    log(&format!("--enter-nearest: {r}"));
}

fn cmd_repair(_args: &[String]) {
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| match body(&g) {
            Some(b) if b.vehicle => format!("{:?}", game::repair_vehicle(&g, b.at)),
            _ => "not in a vehicle".into(),
        },
    );
    log(&format!("--repair: {r}"));
}

fn cmd_paint(args: &[String]) {
    let i = args.get(2).and_then(|s| s.parse::<usize>().ok()).unwrap_or(1).max(1) - 1;
    let item = match args.get(1).map(String::as_str) {
        Some("secondary") => mangrove_catalog::paint::SECONDARY.get(i).copied(),
        Some("finish") => mangrove_catalog::paint::FINISH.get(i).copied(),
        _ => mangrove_catalog::paint::PRIMARY.get(i).map(|c| c.item),
    };
    let r = match (find_game(), item) {
        (Some(g), Some(item)) => match body(&g) {
            Some(b) if b.vehicle => format!("item {item:08x}: {:?}", game::add_vehicle_item(&g, b.at, item)),
            _ => "not in a vehicle".into(),
        },
        (None, _) => "no game".into(),
        (_, None) => "usage: --paint primary|secondary|finish <number from 1>".into(),
    };
    log(&format!("--paint: {r}"));
}

fn cmd_car_item(args: &[String]) {
    let kind = args.get(1).and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
    let i = args.get(2).and_then(|s| s.parse::<usize>().ok()).unwrap_or(1).max(1) - 1;
    let r = match find_game() {
        None => "no game".into(),
        Some(g) => {
            let items = game::catalog_items(&g, kind);
            match (body(&g), items.get(i)) {
                (Some(b), Some(&item)) if b.vehicle => format!(
                    "{} of {} items, item {item:08x}: {:?}",
                    i + 1,
                    items.len(),
                    game::add_vehicle_item(&g, b.at, item)
                ),
                (Some(b), None) if b.vehicle => format!("kind {kind:08x} has {} items", items.len()),
                _ => "not in a vehicle".into(),
            }
        }
    };
    log(&format!("--car-item: {r}"));
}

fn cmd_boost(args: &[String]) {
    let kmh = args.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(100.0);
    let r = find_game().map_or_else(|| "no game".to_string(), |g| vehicle_speed(&g, kmh / 3.6));
    log(&format!("--boost {kmh}: {r}"));
}
