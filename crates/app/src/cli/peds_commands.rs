use super::*;

pub(super) const COMMANDS: [Command; 21] = [
    ("--wear", cmd_wear),
    ("--peds", cmd_peds),
    ("--ped", cmd_ped),
    ("--ped-clothes", cmd_ped_clothes),
    ("--mandy-outfit", cmd_mandy_outfit),
    ("--wardrobes", cmd_wardrobes),
    ("--restore-look", cmd_restore_look),
    ("--char-outfit", cmd_char_outfit),
    ("--ped-outfit", cmd_ped_outfit),
    ("--become", cmd_become),
    ("--become-model", cmd_become_model),
    ("--become-ped", cmd_become_ped),
    ("--become-kind", cmd_become_kind),
    ("--makeable", cmd_makeable),
    ("--char-in-vehicle", cmd_char_in_vehicle),
    ("--back", cmd_back),
    ("--ped-models", cmd_ped_models),
    ("--wardrobe", cmd_wardrobe),
    ("--clothes", cmd_clothes),
    ("--models", cmd_models),
    ("--model-swap", cmd_model_swap),
];

fn cmd_wear(args: &[String]) {
    let req = args.get(1).and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok());
    let r = match (find_game(), req) {
        (Some(g), Some(req)) => {
            game::player_target(&g).and_then(|t| game::wear(&g, t, req)).map_or_else(|e| e, |_| "worn".into())
        }
        _ => "no game or request".to_string(),
    };
    log(&format!("--wear: {r}"));
}

fn cmd_peds(args: &[String]) {
    let radius = args.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(30.0);
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let peds = nearby_peds(&g, radius);
            let shown: Vec<String> = peds
                .iter()
                .take(25)
                .map(|p| format!("{:.0}m {} {:016x} [{:x} {:x}]", p.distance, p.kind, p.model, p.handle.0, p.handle.1))
                .collect();
            format!("{} peds: {}", peds.len(), shown.join("; "))
        },
    );
    log(&format!("--peds {radius}: {r}"));
}

fn cmd_ped(args: &[String]) {
    let what = args.get(1).cloned().unwrap_or_else(|| "info".into());
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let Some(p) = nearby_peds(&g, 60.0).into_iter().next() else {
                return "no ped near".into();
            };
            let head = format!("{:016x} {:.1} m", p.model, p.distance);
            match what.as_str() {
                "bring" => format!("{head}: {}", game::bring_ped(&g, p.entity).unwrap_or_else(|e| e)),
                _ => head,
            }
        },
    );
    log(&format!("--ped {what}: {r}"));
}

fn cmd_ped_clothes(args: &[String]) {
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let Some(p) = nearby_peds(&g, 40.0).into_iter().next() else {
                return "no ped near".into();
            };
            let off = game::toggle_ped_clothes(&g, &p).unwrap_or_else(|e| e);
            if args.get(1).map(String::as_str) != Some("cycle") {
                return format!("{off} ({:.0} m)", p.distance);
            }
            std::thread::sleep(Duration::from_secs(8));
            format!("{off} ({:.0} m): {}", p.distance, game::toggle_ped_clothes(&g, &p).unwrap_or_else(|e| e))
        },
    );
    log(&format!("--ped-clothes: {r}"));
}

fn cmd_mandy_outfit(args: &[String]) {
    let parts: Vec<u32> = match args.get(1).map(String::as_str) {
        Some("outfit") => vec![game::MANDY_DEFAULT_OUTFIT],
        Some(list) => {
            list.split(',').filter_map(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok()).collect()
        }
        None => std::iter::once(game::MANDY_DEFAULT_OUTFIT).chain(game::MANDY_BASE).collect(),
    };
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| game::wear_character_outfits(&g, MANDY_MODEL, &parts).unwrap_or_else(|e| e),
    );
    log(&format!("--mandy-outfit: {r}"));
}

fn cmd_wardrobes(_args: &[String]) {
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let all = game::other_wardrobes(&g);
            let shown: Vec<String> =
                all.iter().take(20).map(|w| format!("{} {:016x} x{}", w.label, w.model, w.items.len())).collect();
            format!("{} wardrobes: {}", all.len(), shown.join("; "))
        },
    );
    log(&format!("--wardrobes: {r}"));
}

fn cmd_restore_look(_args: &[String]) {
    let r = find_game().map_or_else(|| "no game".to_string(), |g| game::restore_look(&g).unwrap_or_else(|e| e));
    log(&format!("--restore-look: {r}"));
}

fn cmd_char_outfit(args: &[String]) {
    let model = args.get(1).and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
    let parts: Vec<u32> = args.get(2).map_or(Vec::new(), |s| {
        s.split(',').filter_map(|x| u32::from_str_radix(x.trim_start_matches("0x"), 16).ok()).collect()
    });
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| game::wear_character_outfits(&g, model, &parts).unwrap_or_else(|e| e),
    );
    log(&format!("--char-outfit {model:x} {parts:x?}: {r}"));
}

fn cmd_ped_outfit(args: &[String]) {
    let parts: Vec<u32> = args.get(1).map_or(vec![0x8241_e9c0], |s| {
        s.split(',').filter_map(|x| u32::from_str_radix(x.trim_start_matches("0x"), 16).ok()).collect()
    });
    let flags = args.get(2).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let r = find_game()
        .map_or_else(|| "no game".to_string(), |g| game::wear_ped_outfits(&g, &parts, flags).unwrap_or_else(|e| e));
    log(&format!("--ped-outfit: {r}"));
}

fn cmd_become(args: &[String]) {
    let name = args.get(1).cloned().unwrap_or_else(|| "MANDY".into()).to_uppercase();
    let r =
        find_game().map_or_else(|| "no game".to_string(), |g| game::become_character(&g, &name).unwrap_or_else(|e| e));
    log(&format!("--become {name}: {r}"));
}

fn cmd_become_model(args: &[String]) {
    let model = args.get(1).and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
    let r = find_game().map_or_else(|| "no game".to_string(), |g| game::become_model(&g, model).unwrap_or_else(|e| e));
    log(&format!("--become-model {model:x}: {r}"));
}

fn cmd_become_ped(args: &[String]) {
    let i = args.get(1).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let peds = nearby_peds(&g, 80.0);
            match peds.get(i) {
                Some(p) => format!(
                    "{:016x} at {:.0} m: {}",
                    p.model,
                    p.distance,
                    game::become_ped(&g, p.entity).unwrap_or_else(|e| e)
                ),
                None => format!("only {} peds nearby", peds.len()),
            }
        },
    );
    log(&format!("--become-ped {i}: {r}"));
}

fn cmd_become_kind(args: &[String]) {
    let kind = args.get(1).cloned().unwrap_or_default().to_uppercase();
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let peds = nearby_peds(&g, 2000.0);
            match peds.iter().find(|p| p.kind == kind) {
                Some(p) => format!(
                    "{} {:016x} at {:.0} m: {}",
                    p.kind,
                    p.model,
                    p.distance,
                    game::become_ped(&g, p.entity).unwrap_or_else(|e| e)
                ),
                None => format!("no {kind} within 2 km"),
            }
        },
    );
    log(&format!("--become-kind {kind}: {r}"));
}

fn cmd_makeable(args: &[String]) {
    let kind = args.get(1).cloned().unwrap_or_default().to_uppercase();
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let all = game::makeable_models(&g);
            let mut counts: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
            for m in &all {
                *counts.entry(m.kind).or_default() += 1;
            }
            let shown: Vec<String> = all
                .iter()
                .filter(|m| kind.is_empty() || m.kind == kind)
                .take(12)
                .map(|m| format!("{:016x}/{:08x}", m.model, m.key))
                .collect();
            format!("{} models {:?}; {}", all.len(), counts, shown.join(" "))
        },
    );
    log(&format!("--makeable {kind}: {r}"));
}

fn cmd_char_in_vehicle(args: &[String]) {
    let name = args.get(1).cloned().unwrap_or_else(|| "MANDY".into()).to_uppercase();
    let seat = args.get(2).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| match game::character_in_vehicle(&g, &name, seat) {
            Ok(e) => format!("made ped 0x{e:x}"),
            Err(e) => e,
        },
    );
    log(&format!("--char-in-vehicle {name} {seat}: {r}"));
}

fn cmd_back(_args: &[String]) {
    let r = find_game().map_or_else(|| "no game".to_string(), |g| game::back_home(&g).unwrap_or_else(|e| e));
    log(&format!("--back: {r}"));
}

fn cmd_ped_models(args: &[String]) {
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let all = game::ped_models(&g);
            let pool = game::pool_peds(&g);
            let mut names: Vec<String> = all.iter().map(|m| format!("{:016x}/{:08x}", m.id, m.name)).collect();
            if args.get(1).map(String::as_str) == Some("all") {
                let _ = std::fs::write(data_dir().join("ped_models.txt"), names.join("\n"));
            }
            names.truncate(args.get(1).and_then(|s| s.parse().ok()).unwrap_or(40));
            format!("{} ped models, {} peds in the pool: {}", all.len(), pool.len(), names.join(" "))
        },
    );
    log(&format!("--ped-models: {r}"));
}

fn cmd_wardrobe(args: &[String]) {
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let loaded = game::loaded_outfits(&g);
            let items = entity_of(&g).map(|e| game::character_set(&g, e)).unwrap_or_default();
            log(&format!(
                "--wardrobe: {} of {} pieces loaded ({} outfits in memory)",
                items.iter().filter(|w| loaded.contains(&w.outfit)).count(),
                items.len(),
                loaded.len()
            ));
            match args.get(1).and_then(|s| s.parse::<usize>().ok()) {
                Some(i) => items
                    .get(i)
                    .map_or("no such piece".into(), |w| game::wear_set_item(&g, w.key).unwrap_or_else(|e| e)),
                None => format!(
                    "{} pieces: {}",
                    items.len(),
                    items
                        .iter()
                        .take(12)
                        .map(|w| format!("{:08x}>{:08x}/{}", w.key, w.outfit, w.flags))
                        .collect::<Vec<_>>()
                        .join(" ")
                ),
            }
        },
    );
    log(&format!("--wardrobe: {r}"));
}

fn cmd_clothes(args: &[String]) {
    let what = args.get(1).cloned().unwrap_or_else(|| "cycle".into());
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let outfit = args.get(2).and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok());
            let off = match outfit {
                Some(o) => game::wear_outfit(&g, o),
                None => game::clothes_off(&g),
            }
            .unwrap_or_else(|e| e);
            if what != "cycle" {
                return off;
            }
            std::thread::sleep(Duration::from_secs(8));
            format!("{off}: {}", game::clothes_on(&g).unwrap_or_else(|e| e))
        },
    );
    log(&format!("--clothes {what}: {r}"));
}

fn cmd_models(_args: &[String]) {
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let player = entity_of(&g);
            [("lucia", LUCIA_MODEL), ("mandy", MANDY_MODEL)]
                .iter()
                .map(|&(name, id)| {
                    let slot = model_slot(&g, id);
                    let object = slot.as_ref().and_then(|s| s.index()).and_then(|i| model_object(&g, i));
                    let shown = object.and_then(|o| g.u64_at(o + MODEL_ID_OFFSET));
                    let worn = match (player, object) {
                        (Some(e), Some(o)) => archetype_offset(&g, e, o).map(|off| format!("player +0x{off:x}")),
                        _ => None,
                    };
                    format!(
                        "{name}: slot {:x?} object {object:x?} id {shown:x?} {}",
                        slot.map(|s| (s.value_at, s.value)),
                        worn.unwrap_or_default()
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        },
    );
    log(&format!("--models: {r}"));
}

fn cmd_model_swap(args: &[String]) {
    let on = args.get(1).map(String::as_str) != Some("off");
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let r = if on { replace_model(&g, LUCIA_MODEL, MANDY_MODEL) } else { restore_model(&g, LUCIA_MODEL) };
            r.unwrap_or_else(|e| e)
        },
    );
    log(&format!("--model-swap {}: {r}", if on { "on" } else { "off" }));
}
