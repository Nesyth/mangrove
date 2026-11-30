use crate::*;
use std::io::Write;

const SCAN_MODEL: u64 = 0x0027_32c4_9a2b_3b85;

fn ped_state(g: &Game, entity: u64) -> Option<u8> {
    let index = u64::from(g.u32_at(entity + 0x9c)? & 0x1ffff);
    if index >= u64::from(g.u32_at(g.base + game::HEALTH_STATES_COUNT_RVA)?) {
        return None;
    }
    let at = g.u64_at(g.base + game::HEALTH_STATES_RVA).filter(|&a| a != 0)? + index;
    Some(g.read::<1>(at)?[0])
}

fn state_at(g: &Game, entity: u64) -> Option<u64> {
    let index = u64::from(g.u32_at(entity + 0x9c)? & 0x1ffff);
    Some(g.u64_at(g.base + game::HEALTH_STATES_RVA).filter(|&a| a != 0)? + index)
}

fn on_foot(g: &Game, entity: u64) -> bool {
    let Some(node) = g.u64_at(entity + 0x38).filter(|&n| n != 0) else { return false };
    match g.u64_at(node + 0x38).filter(|&r| r != 0) {
        Some(record) => g.u64_at(record + 0x88).unwrap_or(0) == 0,
        None => true,
    }
}

fn target(g: &Game) -> Option<game::Ped> {
    nearby_peds(g, 30.0).into_iter().find(|p| {
        p.kind == "PERSON"
            && p.handle != (0, 0)
            && on_foot(g, p.entity)
            && ped_state(g, p.entity).is_some_and(|s| s < 4)
    })
}

fn fresh_target(g: &Game) -> Option<game::Ped> {
    if let Some(p) = target(g) {
        return Some(p);
    }
    let (key, model) = game::character_table(g).into_iter().find(|(_, m)| *m == SCAN_MODEL)?;
    let _ = game::spawn_model(g, key, model);
    std::thread::sleep(Duration::from_millis(2000));
    target(g)
}

const RECORD: usize = 0x400;

fn noisy(g: &Game, entity: u64) -> Vec<bool> {
    let mut noise = vec![false; RECORD];
    let mut last = g.read_vec(entity, RECORD).unwrap_or_default();
    for _ in 0..4 {
        std::thread::sleep(Duration::from_millis(150));
        let now = g.read_vec(entity, RECORD).unwrap_or_default();
        for (i, n) in noise.iter_mut().enumerate() {
            if last.get(i) != now.get(i) {
                *n = true;
            }
        }
        last = now;
    }
    noise
}

fn diff(before: &[u8], after: &[u8], noise: &[bool]) -> String {
    let mut out = Vec::new();
    for i in 0..RECORD.min(before.len()).min(after.len()) {
        if before[i] != after[i] && !noise[i] {
            out.push(format!("+{i:x}:{:02x}>{:02x}", before[i], after[i]));
        }
    }
    if out.len() > 10 {
        format!("{} bytes changed, first {}", out.len(), out[..10].join(" "))
    } else {
        out.join(" ")
    }
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn run(list: Vec<u64>, start: usize, value: u64) {
    let Some(g) = find_game() else {
        SCANNING.store(false, Ordering::Relaxed);
        return;
    };
    let path = data_dir().join("ped-scan.tsv");
    let mut out = match std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        Ok(f) => f,
        Err(_) => {
            SCANNING.store(false, Ordering::Relaxed);
            return;
        }
    };
    let mut noise_for = 0u64;
    let mut noise = vec![false; RECORD];
    for (i, va) in list.iter().enumerate().skip(start) {
        if !SCANNING.load(Ordering::Relaxed) {
            let _ = writeln!(out, "{i}\tstopped");
            return;
        }
        let Some(p) = fresh_target(&g) else {
            let _ = writeln!(out, "{i}\tno person to test on");
            return;
        };
        if noise_for != p.entity {
            noise = noisy(&g, p.entity);
            noise_for = p.entity;
        }
        let record = g.read_vec(p.entity, RECORD).unwrap_or_default();
        let before = ped_state(&g, p.entity).unwrap_or(0xff);
        let _ = writeln!(out, "{i}\t0x{va:x}\tcalling on 0x{:x} state {before}", p.entity);
        let _ = out.flush();
        let mut cell = vec![0u64; 32];
        cell[0] = p.handle.0;
        cell[1] = p.handle.1;
        let r = if value == POINTER {
            hook::call_native(&g, va - 0x1_4000_0000, &[cell.as_ptr() as u64, 0, 0], 1)
        } else {
            hook::call_native(&g, va - 0x1_4000_0000, &[p.handle.0, p.handle.1, value], 1)
        };
        let cleared = value == POINTER && (cell[0] != p.handle.0 || cell[1] != p.handle.1);
        std::thread::sleep(Duration::from_millis(500));
        let here = game::pool_peds(&g).iter().any(|(e, _, _)| *e == p.entity);
        let after = if here { ped_state(&g, p.entity).unwrap_or(0xff) } else { 0xff };
        let moved = if here { game::entity_position(&g, p.entity).map_or(-1.0, |q| far(q, p.position)) } else { -1.0 };
        let mut notes = Vec::new();
        if !here {
            notes.push("GONE".to_string());
        }
        if cleared {
            notes.push(format!("HANDLE CHANGED {:x} {:x}", cell[0], cell[1]));
        }
        if here && after != before {
            notes.push(format!("STATE {before}->{after}"));
        }
        if moved > 3.0 {
            notes.push(format!("MOVED {moved:.1}"));
        }
        if here {
            let changed = diff(&record, &g.read_vec(p.entity, RECORD).unwrap_or_default(), &noise);
            if !changed.is_empty() {
                notes.push(format!("DIFF {changed}"));
            }
        }
        let ret = r.map_or("none".to_string(), |v| format!("{:x}", v[0]));
        let _ = writeln!(out, "{i}\t0x{va:x}\tret {ret}\t{}", notes.join(" "));
        let _ = out.flush();
    }
    let _ = writeln!(out, "done");
    SCANNING.store(false, Ordering::Relaxed);
}

pub(crate) const POINTER: u64 = u64::MAX;

static SCANNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn ped_scan(file: &str, start: usize, value: u64) -> String {
    if file == "stop" {
        SCANNING.store(false, Ordering::Relaxed);
        return "stopping".into();
    }
    let list: Vec<u64> = std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| u64::from_str_radix(l.trim().trim_start_matches("0x"), 16).ok())
        .filter(|v| (0x1_4000_0000..0x1_5000_0000).contains(v))
        .collect();
    if list.is_empty() {
        return format!("no natives in {file}");
    }
    if SCANNING.swap(true, Ordering::Relaxed) {
        return "a scan is running".into();
    }
    let n = list.len();
    std::thread::spawn(move || run(list, start, value));
    format!("scanning {n} natives from {start} in the background, results in ped-scan.tsv")
}

pub(crate) fn ped_states(g: &Game) -> String {
    nearby_peds(g, 40.0)
        .into_iter()
        .take(10)
        .map(|p| {
            format!(
                "{:.0}m {} 0x{:x} state {:?} at {:x?}",
                p.distance,
                p.kind,
                p.entity,
                ped_state(g, p.entity),
                state_at(g, p.entity)
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

pub(crate) fn ped_test(g: &Game, va: u64, value: u64) -> String {
    let near = |r: f32| {
        nearby_peds(g, r)
            .into_iter()
            .find(|p| p.kind == "PERSON" && p.handle != (0, 0) && ped_state(g, p.entity).is_some_and(|s| s < 5))
    };
    let p = match near(80.0) {
        Some(p) => p,
        None => {
            let Some((key, model)) = game::character_table(g).into_iter().find(|(_, m)| *m == SCAN_MODEL) else {
                return "no person model".into();
            };
            let _ = game::spawn_model(g, key, model);
            std::thread::sleep(Duration::from_millis(1500));
            match near(80.0) {
                Some(p) => p,
                None => return "no person".into(),
            }
        }
    };
    let _ = game::bring_ped(g, p.entity);
    std::thread::sleep(Duration::from_millis(800));
    let record = g.read_vec(p.entity, RECORD).unwrap_or_default();
    let before = ped_state(g, p.entity).unwrap_or(0xff);
    let mut cell = vec![0u64; 32];
    cell[0] = p.handle.0;
    cell[1] = p.handle.1;
    let r = if value == POINTER {
        hook::call_native(g, va - 0x1_4000_0000, &[cell.as_ptr() as u64, 0, 0], 1)
    } else {
        hook::call_native(g, va - 0x1_4000_0000, &[p.handle.0, p.handle.1, value], 1)
    };
    let mut out = Vec::new();
    for ms in [300u64, 1000, 2500] {
        std::thread::sleep(Duration::from_millis(if ms == 300 {
            300
        } else if ms == 1000 {
            700
        } else {
            1500
        }));
        let here = game::pool_peds(g).iter().any(|(e, _, _)| *e == p.entity);
        let state = if here { ped_state(g, p.entity).unwrap_or(0xff) } else { 0xff };
        out.push(format!("{ms} ms: {} state {before}->{state}", if here { "here" } else { "GONE" }));
    }
    let after = g.read_vec(p.entity, RECORD).unwrap_or_default();
    let changed = diff(&record, &after, &vec![false; RECORD]);
    format!(
        "0x{va:x} on 0x{:x}: ret {:x?}; {}; handle {:x} {:x}; diff {}",
        p.entity,
        r.map(|v| v[0]),
        out.join(", "),
        cell[0],
        cell[1],
        changed.chars().take(300).collect::<String>()
    )
}

pub(crate) fn ped_hold(g: &Game, seconds: u64, distance: f32, up: f32) -> String {
    let Some(p) = nearby_peds(g, 80.0)
        .into_iter()
        .find(|p| p.kind == "PERSON" && on_foot(g, p.entity) && ped_state(g, p.entity).is_some_and(|s| s < 4))
    else {
        return "no person on foot within 80 m".into();
    };
    let Some(node) = g.u64_at(p.entity + 0x38).filter(|&n| n != 0) else { return "that ped has no body".into() };
    let entity = p.entity;
    let state = state_at(g, entity);
    let Some(me) = game::entity_of(g) else { return "no player".into() };
    let Some(here) = game::entity_position(g, me) else { return "no player position".into() };
    let Some((fwd, _)) = game::camera(g) else { return "no camera".into() };
    let len = fwd[0].hypot(fwd[1]).max(1e-3);
    let to = [here[0] + fwd[0] / len * distance, here[1] + fwd[1] / len * distance, here[2] + up];
    let pid = g.pid;
    std::thread::spawn(move || {
        let Some(g) = find_game().filter(|g| g.pid == pid) else { return };
        let body = game::Body { at: node, vehicle: false };
        let until = Instant::now() + Duration::from_secs(seconds);
        while Instant::now() < until {
            if !game::pool_peds(&g).iter().any(|(e, _, _)| *e == entity) {
                break;
            }
            game::put_position(&g, &body, to);
            std::thread::sleep(Duration::from_millis(16));
        }
    });
    format!("holding 0x{entity:x} at {to:.1?} for {seconds} s; state byte at {state:x?}")
}
