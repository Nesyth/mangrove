use super::*;
use super::{record, scan, watch};
use crate::cli::Command;

pub(crate) const COMMANDS: [Command; 21] = [
    ("--selftest", cmd_selftest),
    ("--call", cmd_call),
    ("--native", cmd_native),
    ("--native-loop", cmd_native_loop),
    ("--counts", cmd_counts),
    ("--watch-classes", cmd_watch_classes),
    ("--ped-health", cmd_ped_health),
    ("--ped-kill", cmd_ped_kill),
    ("--wanted-dump", cmd_wanted_dump),
    ("--poke32", cmd_poke32),
    ("--sight", cmd_sight),
    ("--record", cmd_record),
    ("--watch", cmd_watch),
    ("--ped-scan", cmd_ped_scan),
    ("--ped-test", cmd_ped_test),
    ("--ped-hold", cmd_ped_hold),
    ("--ped-states", cmd_ped_states),
    ("--watch-log", cmd_watch_log),
    ("--watch-access", cmd_watch_access),
    ("--scripts", cmd_scripts),
    ("--threads", cmd_threads),
];

fn cmd_selftest(args: &[String]) {
    let what = args.get(1).cloned().unwrap_or_default();
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| match what.as_str() {
            "ammo" => {
                let before = game::lowest_ammo(&g);
                let fill = game::fill_ammo(&g, 999);
                format!("lowest ammo {before:?} -> fill {fill:?} -> lowest {:?}", game::lowest_ammo(&g))
            }
            "wanted" => {
                let a = game::never_wanted(&g, true);
                let set = game::set_wanted(&g, 2);
                std::thread::sleep(Duration::from_millis(1500));
                let held = game::wanted_level(&g);
                let b = game::never_wanted(&g, true);
                std::thread::sleep(Duration::from_millis(800));
                let after = game::wanted_level(&g);
                game::never_wanted(&g, false);
                let _ = game::set_wanted(&g, 0);
                format!(
                    "never wanted on {a}; set 2 {set:?}; level {held:?}; after the loop's pass {b} {after:?}; now {:?}",
                    game::wanted_level(&g)
                )
            }
            "jump" => {
                SUPER_JUMP.store(true, Ordering::Relaxed);
                std::thread::spawn(jump_loop);
                std::thread::spawn(god_loop);
                let z0 = body(&g).and_then(|b| position(&g, &b)).map_or(0.0, |p| p[2]);
                let t = Instant::now();
                let mut top = z0;
                while t.elapsed() < Duration::from_secs(20) {
                    if let Some(z) = body(&g).and_then(|b| position(&g, &b)).map(|p| p[2]) {
                        top = top.max(z);
                    }
                    std::thread::sleep(Duration::from_millis(30));
                }
                SUPER_JUMP.store(false, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(600));
                format!(
                    "jump armed 20 s: top {:.1} m above the start; shield {}",
                    top - z0,
                    JUMP_SHIELD.load(Ordering::Relaxed)
                )
            }
            "ammolist" => {
                let names: std::collections::HashMap<u32, &str> = weapons::AMMO.iter().map(|(n, h)| (*h, *n)).collect();
                game::ammo_stacks(&g)
                    .iter()
                    .map(|(h, q, r)| format!("{} 0x{h:08x} {q} @0x{r:x}", names.get(h).copied().unwrap_or("?")))
                    .collect::<Vec<_>>()
                    .join("; ")
            }
            _ => "ammo | ammolist | wanted | jump".to_string(),
        },
    );
    log(&format!("--selftest {what}: {r}"));
}

fn cmd_call(args: &[String]) {
    let p = |s: &String| u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(0);
    let rva = args.get(1).map_or(0, p);
    let a: Vec<u64> = args[2..].iter().map(p).collect();
    let r = find_game().map_or_else(|| "no game".to_string(), |g| format!("{:x?}", hook::call_plain(&g, rva, &a)));
    log(&format!("--call 0x{rva:x} {a:x?}: {r}"));
}

fn cmd_native(args: &[String]) {
    let p = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(0);
    let va = args.get(1).map_or(0, |s| p(s));
    let r = match find_game() {
        Some(g) if (0x1_4000_0000..0x1_5000_0000).contains(&va) => {
            let mut a: Vec<u64> = Vec::new();
            let handles = {
                let _lock = hook::HookLock::take();
                hook::ready(&g, false).map(|(data, me)| {
                    let veh = body(&g)
                        .filter(|b| b.vehicle)
                        .and_then(|b| game::vehicle_handle(&g, data, b.at).ok())
                        .map(|(_, v0, v1)| (v0, v1));
                    (me, veh)
                })
            };
            for s in &args[2..] {
                match (s.as_str(), handles) {
                    ("me", Some((me, _))) => a.extend([me.0, me.1]),
                    ("veh", Some((_, Some(v)))) => a.extend([v.0, v.1]),
                    ("me" | "veh", _) => {}
                    (f, _) if f.starts_with("f:") => a.push(u64::from(f[2..].parse::<f32>().unwrap_or(0.0).to_bits())),
                    (x, _) => a.push(p(x)),
                }
            }
            format!("{a:x?} -> {:x?}", hook::call_native(&g, va - 0x1_4000_0000, &a, 1))
        }
        Some(_) => "usage: --native <0x14... native> [me | veh | f:<float> | hex ...]".into(),
        None => "no game".into(),
    };
    log(&format!("--native: {r}"));
}

fn cmd_native_loop(args: &[String]) {
    let p = |s: &String| u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(0);
    let va = args.get(1).map_or(0, p);
    let arg = args.get(2).map_or(0, p);
    let seconds = args.get(3).and_then(|s| s.parse::<u64>().ok()).unwrap_or(10);
    let r = match find_game() {
        Some(g) if (0x1_4000_0000..0x1_5000_0000).contains(&va) => {
            let rva = va - 0x1_4000_0000;
            let t = std::time::Instant::now();
            let mut n = 0u32;
            while t.elapsed() < std::time::Duration::from_secs(seconds) {
                if hook::call_native(&g, rva, &[arg], 0).is_some() {
                    n += 1;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let peds = game::pool_peds(&g).len();
            let cars = game::vehicles(&g).len();
            format!("0x{va:x}({arg:x}) x{n} in {seconds} s; now {peds} peds, {cars} vehicles")
        }
        _ => "usage: --native-loop <va> <arg hex> <seconds>".into(),
    };
    log(&format!("--native-loop: {r}"));
}

fn cmd_counts(_args: &[String]) {
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| format!("{} peds, {} vehicles", game::pool_peds(&g).len(), game::vehicles(&g).len()),
    );
    log(&format!("--counts: {r}"));
}

fn cmd_watch_classes(args: &[String]) {
    let seconds = args.get(1).and_then(|s| s.parse::<u64>().ok()).unwrap_or(30);
    match find_game().and_then(|g| hook::watch(&g, seconds, &[])) {
        None => log("--watch-classes: no game or hook"),
        Some((total, calls)) => {
            let mut seen: std::collections::BTreeMap<(u32, usize, u64), usize> = std::collections::BTreeMap::new();
            for c in &calls {
                for (i, a) in c.args[..usize::from(c.argc).min(14)].iter().enumerate() {
                    if (0x8000_0000..0x8000_0400).contains(a) {
                        *seen.entry((c.rva, i, *a)).or_default() += 1;
                    }
                }
            }
            log(&format!("--watch-classes {seconds}s: {total} calls, {} class-like arguments", seen.len()));
            for ((rva, i, v), n) in &seen {
                log(&format!("  0x{:x} arg {i} = 0x{v:x} x{n}", 0x1_4000_0000u64 + u64::from(*rva)));
            }
        }
    }
}

fn cmd_ped_health(_args: &[String]) {
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            nearby_peds(&g, 40.0)
                .into_iter()
                .take(8)
                .map(|p| {
                    format!(
                        "{:.0}m {} {:08X}: {:?}",
                        p.distance,
                        p.kind,
                        p.model as u32,
                        game::ped_health(&g, p.entity).map(|(b, n, m)| format!("block {b:x} {n:.1}/{m:.1}"))
                    )
                })
                .collect::<Vec<_>>()
                .join("; ")
        },
    );
    log(&format!("--ped-health: {r}"));
}

fn cmd_ped_kill(args: &[String]) {
    let i = args.get(1).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| match nearby_peds(&g, 40.0).get(i) {
            Some(p) => game::kill_ped(&g, p.entity).unwrap_or_else(|e| e),
            None => "no ped at that index".to_string(),
        },
    );
    log(&format!("--ped-kill: {r}"));
}

fn cmd_wanted_dump(_args: &[String]) {
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let Some(ped) = g.u64_at(g.base + game::PLAYER_PED_RVA).filter(|&p| p != 0) else {
                return "no player".into();
            };
            let id = g.u32_at(ped + 0x9c).unwrap_or(0);
            let comp = hook::call_plain(&g, game::WANTED_COMPONENT, &[u64::from(id), 0, 0]).unwrap_or(0);
            let words = |at: u64, n: usize| {
                g.read_vec(at, n * 4)
                    .map(|v| {
                        v.as_chunks::<4>()
                            .0
                            .iter()
                            .map(|c| format!("{:x}", u32::from_le_bytes(*c)))
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .unwrap_or_default()
            };
            format!(
                "id 0x{id:x} level {:?} component 0x{comp:x}: +0xb1e0 [{}] +0xb220 [{}]",
                game::wanted_level(&g),
                words(comp + 0xb1e0, 16),
                words(comp + 0xb220, 8)
            )
        },
    );
    log(&format!("--wanted-dump: {r}"));
}

fn cmd_poke32(args: &[String]) {
    let at = args.get(1).and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
    let v = args.get(2).and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
    let r = match find_game() {
        Some(g) if at > 0x10000 => {
            let before = g.u32_at(at);
            format!("0x{at:x}: {before:x?} -> {v:x} {}", g.write(at, &v.to_le_bytes()))
        }
        _ => "usage: --poke32 <address> <value>".into(),
    };
    log(&format!("--poke32: {r}"));
}

fn cmd_sight(_args: &[String]) {
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| {
            let me = entity_of(&g).and_then(|e| game::entity_position(&g, e));
            let cam = game::camera_position(&g);
            let fwd = camera(&g).map(|(f, _)| f);
            let ped = game::ped_in_sight(&g, 120.0)
                .map(|p| format!("{} {:08X} at {:.0} m", p.kind, p.model as u32, p.distance));
            format!("player {me:?} camera {cam:?} forward {fwd:?} ped {ped:?}")
        },
    );
    log(&format!("--sight: {r}"));
}

fn cmd_record(args: &[String]) {
    let seconds = args.get(1).and_then(|s| s.parse::<u64>().ok()).unwrap_or(60);
    let tag = args.get(2).cloned().unwrap_or_else(|| "cli".into());
    let r = find_game()
        .map_or_else(|| "no game".to_string(), |g| record::record_calls(&g, seconds, &tag).unwrap_or_else(|e| e));
    log(&format!("--record: {r}"));
}

fn cmd_watch(args: &[String]) {
    let seconds = args.get(1).and_then(|s| s.parse::<u64>().ok()).unwrap_or(5);
    let only: Vec<u32> = args[2.min(args.len())..]
        .iter()
        .filter_map(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok())
        .map(|v| (if v >= 0x1_4000_0000 { v - 0x1_4000_0000 } else { v }) as u32)
        .collect();
    let r = find_game().and_then(|g| hook::watch(&g, seconds, &only));
    match r {
        None => log("--watch: no game or hook"),
        Some((total, calls)) => {
            let mut counts: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
            for c in &calls {
                *counts.entry(c.rva).or_default() += 1;
            }
            log(&format!("--watch {seconds}s: {total} native calls, {} kept", calls.len()));
            if only.is_empty() {
                let mut top: Vec<_> = counts.into_iter().collect();
                top.sort_by_key(|t| std::cmp::Reverse(t.1));
                for (rva, n) in top.iter().take(60) {
                    log(&format!("  0x{:x} x{n}", 0x1_4000_0000u64 + u64::from(*rva)));
                }
            } else {
                for c in calls.iter().take(400) {
                    let shown: Vec<String> =
                        c.args[..usize::from(c.argc).min(14)].iter().map(|a| format!("{a:x}")).collect();
                    log(&format!(
                        "  0x{:x} t{} s{} [{}]",
                        0x1_4000_0000u64 + u64::from(c.rva),
                        c.thread,
                        c.script,
                        shown.join(" ")
                    ));
                }
            }
        }
    }
}

fn cmd_ped_scan(args: &[String]) {
    let file = args.get(1).cloned().unwrap_or_default();
    let start = args.get(2).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
    let value = match args.get(3).map(String::as_str) {
        Some("ptr") => scan::POINTER,
        Some(s) => u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(0),
        None => 0,
    };
    log(&format!("--ped-scan: {}", scan::ped_scan(&file, start, value)));
}

fn cmd_ped_test(args: &[String]) {
    let va = args.get(1).and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
    let value = match args.get(2).map(String::as_str) {
        Some("ptr") => scan::POINTER,
        Some(s) => u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(0),
        None => 0,
    };
    let r = match find_game() {
        Some(g) if (0x1_4000_0000..0x1_5000_0000).contains(&va) => scan::ped_test(&g, va, value),
        _ => "usage: --ped-test <native va> [value hex | ptr]".into(),
    };
    log(&format!("--ped-test: {r}"));
}

fn cmd_ped_hold(args: &[String]) {
    let secs = args.get(1).and_then(|s| s.parse::<u64>().ok()).unwrap_or(10).min(60);
    let dist = args.get(2).and_then(|s| s.parse::<f32>().ok()).unwrap_or(4.0);
    let up = args.get(3).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
    let r = find_game().map_or_else(|| "no game".to_string(), |g| scan::ped_hold(&g, secs, dist, up));
    log(&format!("--ped-hold: {r}"));
}

fn cmd_ped_states(_args: &[String]) {
    let r = find_game().map_or_else(|| "no game".to_string(), |g| scan::ped_states(&g));
    log(&format!("--ped-states: {r}"));
}

fn cmd_watch_log(args: &[String]) {
    let at = args.get(1).and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok());
    let secs = args.get(2).and_then(|s| s.parse::<u64>().ok());
    let r = match (at, secs) {
        (Some(at), Some(secs)) if at > 0x10000 && secs <= 30 => watch::watch_log(at, secs),
        _ => "usage: --watch-log <address hex> <seconds up to 30>".into(),
    };
    log(&format!("--watch-log: {r}"));
}

fn cmd_watch_access(args: &[String]) {
    let p = |i: usize| args.get(i).and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok());
    let r = match (p(1), p(2), args.get(3).and_then(|s| s.parse::<u64>().ok())) {
        (Some(at), Some(len), Some(secs)) if at > 0x10000 && secs <= 60 => watch::watch_access(at, len, secs),
        _ => "usage: --watch-access <address hex> <length 1|2|4|8, 0 = execute, 11|12|14|18 = writes only> <seconds up to 60>".into(),
    };
    log(&format!("--watch-access: {r}"));
}

fn cmd_scripts(args: &[String]) {
    let r = find_game().map_or_else(
        || "no game".to_string(),
        |g| record::script_list(&g, args.get(1).map(String::as_str) == Some("raw")),
    );
    log(&format!("--scripts: {r}"));
}

fn cmd_threads(args: &[String]) {
    let seconds = args.get(1).and_then(|s| s.parse::<u64>().ok()).unwrap_or(5);
    let r =
        find_game().map_or_else(|| "no game".to_string(), |g| record::thread_calls(&g, seconds).unwrap_or_else(|e| e));
    log(&format!("--threads: {r}"));
}
