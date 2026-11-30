use crate::*;
use crate::{log, Game};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const SET_PED_INTO_VEHICLE: u64 = 0x4bf_a240;

pub const PHYSICS_INSTANCE: u64 = 0x20;

pub const INSTANCE_FORWARD: u64 = 0xa0;

pub const INSTANCE_VELOCITY: u64 = 0xd0;

pub const VEHICLE_TABLE_RVA: u64 = 0xabb_dfd0;

pub const FUEL_COLUMN: u64 = 18;

pub const FUEL_CAPACITY: u64 = 0xd0;

pub const FUEL_NOW: u64 = 0xd4;

fn vehicle_component(g: &Game, rec: u64, column: u64, size: u64) -> Option<u64> {
    let ident = u64::from(g.u32_at(rec + 0x9c)?);
    if ident & 0x3e_0000 != 0x4_0000 {
        return None;
    }
    let t = g.base + VEHICLE_TABLE_RVA;
    let count = u64::from(g.u32_at(t + 0x14)?);
    let slot = g.read::<2>(g.u64_at(t + 0x20)? + ((ident & 0x1ffff) * count + column) * 2).map(u16::from_le_bytes)?;
    let cols = g.u64_at(t + 0x30)?;
    let stride = g.u64_at(cols + column * 16 + 8)?;
    if slot == 0xffff || stride < size {
        return None;
    }
    Some(g.u64_at(cols + column * 16)? + u64::from(slot) * stride)
}

pub fn fill_fuel(g: &Game, node: u64) -> bool {
    let Some(rec) = vehicles(g).into_iter().map(|(r, _, _)| r).find(|&r| g.u64_at(r + 0x38) == Some(node)) else {
        return false;
    };
    let Some(c) = vehicle_component(g, rec, FUEL_COLUMN, FUEL_NOW + 4) else { return false };
    let (Some(cap), Some(now)) =
        (g.read::<4>(c + FUEL_CAPACITY).map(f32::from_le_bytes), g.read::<4>(c + FUEL_NOW).map(f32::from_le_bytes))
    else {
        return false;
    };
    if !(1.0..1000.0).contains(&cap) || !(0.0..=cap).contains(&now) || now >= cap {
        return false;
    }
    g.write(c + FUEL_NOW, &cap.to_le_bytes())
}

pub const RELEASE_ENTITY: u64 = 0x525_3d10;

pub const ENGINE_ON: u64 = 0x4a9_3160;

pub const HANDLE_OF: u64 = 0x2a_6520;

pub const GC_ROOT: u64 = 0x517_1ec0;

pub const ROOT_TABLES_RVA: u64 = 0xabc_3b80;

pub const ROOT_TABLE_SIZE: u64 = 0x30;

pub const ROOT_TABLES: u64 = 4;

pub const ROOT_REMOVE: u64 = 0x2a_5c20;

pub struct Root {
    table: u64,
    slot: u64,
    object: u64,
}

fn root_holds(g: &Game, table: u64, slot: u64, object: u64) -> bool {
    let cap = u64::from(g.u32_at(table + 4).unwrap_or(0));
    slot < cap && g.u64_at(table + 8).and_then(|s| g.u64_at(s + slot * 8)) == Some(object)
}

pub fn taken_root(g: &Game, data: u64, object: u64) -> Option<Root> {
    let slot = g.u64_at(data + 0x3e8)? & 0xffff_ffff;
    let tables: Vec<u64> = (0..ROOT_TABLES)
        .map(|i| g.base + ROOT_TABLES_RVA + i * ROOT_TABLE_SIZE)
        .filter(|&t| root_holds(g, t, slot, object))
        .collect();
    match tables.as_slice() {
        [table] => Some(Root { table: *table, slot, object }),
        _ => {
            log(&format!("hook: object 0x{object:x} root slot 0x{slot:x} found in {} tables, kept", tables.len()));
            None
        }
    }
}

pub fn drop_root(g: &Game, data: u64, root: Option<Root>) -> bool {
    let Some(r) = root else { return false };
    if !root_holds(g, r.table, r.slot, r.object) {
        log(&format!("hook: root slot 0x{:x} no longer holds 0x{:x}, left alone", r.slot, r.object));
        return false;
    }
    put(g, data + 0x3c0, 0);
    put(g, data + 0x3e0, 0);
    let ok = request(g, data, g.base + ROOT_REMOVE, true, &[r.table, r.slot], 0).is_some()
        && !root_holds(g, r.table, r.slot, r.object);
    log(&format!(
        "hook: root slot 0x{:x} of table {} {}",
        r.slot,
        (r.table - g.base - ROOT_TABLES_RVA) / ROOT_TABLE_SIZE,
        if ok { "dropped" } else { "NOT dropped" }
    ));
    ok
}

pub const VEHICLE_POOL_RVA: u64 = 0xabb_e7d0;

pub const MODEL_LOADED: u64 = 0x446_95e0;
pub const MODEL_INDEX: u64 = 0xb_f810;
pub const STREAM_REQUEST: u64 = 0x7a_0f90;
pub const STREAM_LOADED: u64 = 0x51e_7ff0;
pub const STREAM_RELEASE: u64 = 0x52d_56f0;
pub const STREAM_FLAGS_RVA: u64 = 0xaae_b6ec;
const STREAM_AREA: u64 = 0x340;

pub fn vehicle_list(g: &Game) -> Vec<(u64, [f32; 3], u64)> {
    vehicles(g)
}

pub fn vehicles(g: &Game) -> Vec<(u64, [f32; 3], u64)> {
    let mut out = Vec::new();
    let Some(hdr) = g.u64_at(g.base + VEHICLE_POOL_RVA).filter(|&h| h != 0) else { return out };
    let (Some(base), Some(sc)) = (g.u64_at(hdr), g.read::<8>(hdr + 8)) else { return out };
    let stride = u32::from_le_bytes(sc[0..4].try_into().unwrap()) as u64;
    let cap = u32::from_le_bytes(sc[4..8].try_into().unwrap()) as u64;
    if stride == 0 || cap > 10_000 {
        return out;
    }
    let all = g.read_vec(base, (stride * cap) as usize);
    for i in 0..cap {
        let node = match &all {
            Some(all) => {
                let o = (i * stride) as usize + 0x38;
                u64::from_le_bytes(all[o..o + 8].try_into().unwrap())
            }
            None => match g.u64_at(base + i * stride + 0x38) {
                Some(n) => n,
                None => continue,
            },
        };
        if node == 0 || node >> 48 != 0 {
            continue;
        }
        let Some(raw) = g.read::<16>(node + 0x80) else { continue };
        let f = |k: usize| f32::from_le_bytes(raw[k * 4..k * 4 + 4].try_into().unwrap());
        let sx = i16::from_le_bytes([raw[12], raw[13]]) as f32;
        let sy = i16::from_le_bytes([raw[14], raw[15]]) as f32;
        let p = [f(0) + 32.0 * sx, f(1) + 32.0 * sy, f(2)];
        if p.iter().all(|v| v.is_finite() && v.abs() < 1e5) {
            let rec = base + i * stride;
            let model = g.u64_at(rec + 0x20).filter(|&m| m != 0).and_then(|m| g.u64_at(m + 0x60)).unwrap_or(0);
            out.push((rec, p, model));
        }
    }
    out
}

pub const SCRIPT_REGISTRY_RVA: u64 = 0x98c_1840;

pub fn streaming_scripts(g: &Game) -> Vec<u32> {
    let cap = g.u32_at(g.base + SCRIPT_REGISTRY_RVA).unwrap_or(0).min(8192) as u64;
    let tab = g.u64_at(g.base + SCRIPT_REGISTRY_RVA + 8).unwrap_or(0);
    let mut out = Vec::new();
    if tab == 0 {
        return out;
    }
    for i in 0..cap {
        let id = g.u32_at(tab + i * 16).unwrap_or(0);
        let obj = g.u64_at(tab + i * 16 + 8).unwrap_or(0);
        if id == 0 || obj == 0 {
            continue;
        }
        let state = g.read::<1>(obj + 0x344).map_or(7, |b| b[0]);
        let accepts = g.u64_at(obj).and_then(|vt| g.u64_at(vt + 0x58)) == Some(g.base + 0x4870);
        let tracker = g.u64_at(obj + 0x378).unwrap_or(0);
        if state != 7 && accepts && tracker != 0 && tracker.is_multiple_of(8) && g.u64_at(tracker).is_some() {
            out.push(id);
        }
    }
    let phase = mangrove_hook::phase_scripts(g);
    out.retain(|s| phase.contains(s));
    out.sort_by_key(|s| phase.iter().position(|p| p == s));
    out
}

pub fn model_ready(g: &Game, model: u64) -> Option<bool> {
    let _lock = HookLock::take();
    let (data, _) = ready(g, false)?;
    put(g, data + 0x3c0, 0);
    put(g, data + 0x3e0, 0);
    put(g, data + 0x38, g.base + PLAIN_NATIVE);
    request(g, data, g.base + MODEL_LOADED, false, &[model], 1).map(|r| r[0] & 0xff != 0)
}

pub fn seat_in(
    g: &Game,
    data: u64,
    rec: u64,
    model: u64,
    (lo, hi): (u64, u64),
    velocity: Option<[f32; 3]>,
    hold: Duration,
    release: bool,
) -> Result<(), String> {
    request(g, data, g.base + HANDLE_OF, true, &[rec, data + 0x200, 2], 0).ok_or("NO HANDLE")?;
    let vh = g.read::<16>(data + 0x200).ok_or("NO HANDLE")?;
    let v0 = u64::from_le_bytes(vh[0..8].try_into().unwrap());
    let v1 = u64::from_le_bytes(vh[8..16].try_into().unwrap());
    if v0 == 0 {
        return Err("NO HANDLE".into());
    }
    if release {
        let released = request(g, data, g.base + RELEASE_ENTITY, true, &[rec, 1], 0).is_some();
        log(&format!("hook: released from the owner script: {}", if released { "yes" } else { "NO" }));
    }
    if std::env::var("VTRAINER_NOSEAT").is_ok_and(|v| v == "1") {
        log(&format!("hook: spawned 0x{:x} record 0x{rec:x} handle 0x{v1:x}, not seated (test switch)", model));
        return Ok(());
    }
    request(g, data, g.base + SET_PED_INTO_VEHICLE, false, &[lo, hi, v0, v1, 0xffff_ffff], 0).ok_or("NOT SEATED")?;
    log(&format!("hook: spawned 0x{model:x} record 0x{rec:x} handle 0x{v1:x}, player seated"));
    if velocity.is_some() {
        request(g, data, g.base + ENGINE_ON, false, &[v0, v1, 1, 1, 0], 0);
    }
    if let Some(v) = velocity {
        if let Some(node) = g.u64_at(rec + 0x38).filter(|&n| n != 0) {
            let _ = hold_velocity(g, node, v, hold);
        }
    }
    Ok(())
}

pub const ENGINE_SPAWN: u64 = 0x301_1d30;

pub const DEFERRED_CALL: u64 = 0x2e5_b80;

pub const BARE_RET: u64 = 0x4380;

pub const CHEAT_VEHICLE_RVA: u64 = 0xaa9_3230;

const NO_VEHICLE_ID: u32 = 0x1_ffff;

fn keep_previous_vehicle(g: &Game) {
    let at = g.base + CHEAT_VEHICLE_RVA;
    if let Some(id) = g.u32_at(at).filter(|id| id & NO_VEHICLE_ID != NO_VEHICLE_ID) {
        g.write(at, &(id | NO_VEHICLE_ID).to_le_bytes());
    }
}

pub const SPAWN_SCRATCH_RVA: u64 = 0x764_b400;

const SPAWN_SCRATCH_LOCK: u64 = 0xc;

fn spawn_scratch_free(g: &Game, wait: Duration) -> bool {
    let Some(scratch) = g.u64_at(g.base + SPAWN_SCRATCH_RVA).filter(|&s| s != 0) else { return false };
    let started = Instant::now();
    loop {
        let free = (0..6).all(|_| {
            std::thread::sleep(Duration::from_millis(5));
            g.read::<1>(scratch + SPAWN_SCRATCH_LOCK).is_some_and(|b| b[0] == 0)
        });
        if free {
            return true;
        }
        if started.elapsed() > wait {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn spawn_engine(
    g: &Game,
    model: (u64, u32),
    near: [f32; 3],
    velocity: Option<[f32; 3]>,
    hold: Duration,
) -> Result<(), String> {
    if std::env::var_os("MANGROVE_SYNC_SPAWN").is_none() {
        let streamed = stream_model(g, model.0, Duration::from_secs(20));
        let r = streamed.and_then(|_| spawn_engine_now(g, model, near, velocity, hold));
        release_stream(g);
        return r;
    }
    spawn_engine_now(g, model, near, velocity, hold)
}

fn spawn_engine_now(
    g: &Game,
    model: (u64, u32),
    near: [f32; 3],
    velocity: Option<[f32; 3]>,
    hold: Duration,
) -> Result<(), String> {
    if !spawn_scratch_free(g, Duration::from_secs(3)) {
        return Err("THE GAME IS BUSY LOADING, TRY AGAIN IN A MOMENT".into());
    }
    let _lock = HookLock::take();
    let t0 = Instant::now();
    let Some((data, handle)) = ready(g, false) else { return Err("SCRIPT HOOK NOT READY".into()) };
    let node_of = |r: u64| g.u64_at(r + 0x38).unwrap_or(0);
    let before: HashMap<u64, (u64, u64)> = vehicles(g).into_iter().map(|(r, _, m)| (r, (m, node_of(r)))).collect();
    put(g, data + 0x3c0, 0);
    put(g, data + 0x3e0, 0);
    put(g, data + 0x38, g.base + PLAIN_NATIVE);
    let functor = data + 0x300;
    let mut f = [0u8; 32];
    for (i, v) in [model.0, g.base + ENGINE_SPAWN, g.base + BARE_RET, g.base + BARE_RET].iter().enumerate() {
        f[i * 8..i * 8 + 8].copy_from_slice(&v.to_le_bytes());
    }
    if !g.write(functor, &f) {
        return Err("THE GAME DID NOT TAKE IT".into());
    }
    keep_previous_vehicle(g);
    request(g, data, g.base + DEFERRED_CALL, true, &[4, functor], 1).ok_or("GAME PAUSED OR BUSY, TRY AGAIN")?;
    let dist = |p: [f32; 3]| ((p[0] - near[0]).powi(2) + (p[1] - near[1]).powi(2) + (p[2] - near[2]).powi(2)).sqrt();
    let rec = loop {
        let now = vehicles(g);
        let new = now
            .iter()
            .filter(|(r, p, m)| {
                *m == model.0
                    && dist(*p) < 80.0
                    && before.get(r).is_none_or(|&(bm, bn)| bm != model.0 || bn != node_of(*r))
            })
            .min_by(|a, b| dist(a.1).total_cmp(&dist(b.1)));
        if let Some(&(r, _, _)) = new {
            break r;
        }
        if t0.elapsed() > Duration::from_secs(4) {
            if let Some(&(r, _, _)) = now
                .iter()
                .filter(|(_, p, m)| *m == model.0 && dist(*p) < 30.0)
                .min_by(|a, b| dist(a.1).total_cmp(&dist(b.1)))
            {
                log("hook: engine spawn: taking the nearest of this model");
                break r;
            }
        }
        if t0.elapsed() > Duration::from_secs(25) {
            log(&format!("hook: engine spawn of 0x{:x}: nothing came in 25 s", model.0));
            return Err("THE GAME DID NOT MAKE IT (NO ROOM OR NOT HERE), TRY AGAIN".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    log(&format!("hook: engine spawn of 0x{:x}: record 0x{rec:x} after {} ms", model.0, t0.elapsed().as_millis()));
    seat_in(g, data, rec, model.0, handle, velocity, hold, false)
}

fn plain(g: &Game, data: u64, rva: u64, args: &[u64]) -> Option<u64> {
    put(g, data + 0x3c0, 0);
    put(g, data + 0x3e0, 0);
    let mut a = [0u64; 8];
    a[..args.len().min(8)].copy_from_slice(&args[..args.len().min(8)]);
    request(g, data, g.base + rva, true, &a, 1).map(|r| r[1])
}

pub fn stream_model(g: &Game, model: u64, wait: Duration) -> Result<(), String> {
    let area = {
        let _lock = HookLock::take();
        let (data, _) = ready(g, false).ok_or("SCRIPT HOOK NOT READY")?;
        let a = data + STREAM_AREA;
        let known = model_slot(g, model).map(|s| s.value).filter(|v| v & MODEL_INDEX_MASK != MODEL_INDEX_MASK);
        if !g.write(a, &[0u8; 0x40]) || !g.write(a, &known.unwrap_or(MODEL_INDEX_MASK).to_le_bytes()) {
            return Err("THE GAME DID NOT TAKE IT".into());
        }
        if known.is_none() {
            plain(g, data, MODEL_INDEX, &[model, a, 0]).ok_or("GAME PAUSED OR BUSY, TRY AGAIN")?;
        }
        let index = g.u32_at(a).unwrap_or(MODEL_INDEX_MASK);
        if index & MODEL_INDEX_MASK == MODEL_INDEX_MASK {
            return Err("THE GAME DOES NOT KNOW THIS MODEL".into());
        }
        let flags = g.base + STREAM_FLAGS_RVA;
        plain(g, data, STREAM_REQUEST, &[a + 8, a, flags, a + 0x10, 9, 1, 0, a + 0x20])
            .ok_or("GAME PAUSED OR BUSY, TRY AGAIN")?;
        log(&format!(
            "stream: model 0x{model:x} index 0x{index:x} requested, handle 0x{:x}",
            g.read::<2>(a + 8).map_or(0, u16::from_le_bytes)
        ));
        a
    };
    let t0 = Instant::now();
    loop {
        let loaded = {
            let _lock = HookLock::take();
            let (data, _) = ready(g, false).ok_or("SCRIPT HOOK NOT READY")?;
            plain(g, data, STREAM_LOADED, &[area + 8]).map(|r| r & 0xff != 0)
        };
        match loaded {
            Some(true) => {
                log(&format!("stream: model 0x{model:x} loaded after {} ms", t0.elapsed().as_millis()));
                return Ok(());
            }
            Some(false) if t0.elapsed() < wait => std::thread::sleep(Duration::from_millis(100)),
            Some(false) => {
                log(&format!("stream: model 0x{model:x} not loaded in {} ms", t0.elapsed().as_millis()));
                return Err("THE MODEL DID NOT LOAD IN TIME, TRY AGAIN".into());
            }
            None => return Err("GAME PAUSED OR BUSY, TRY AGAIN".into()),
        }
    }
}

pub fn release_stream(g: &Game) {
    let _lock = HookLock::take();
    if let Some((data, _)) = ready(g, false) {
        let a = data + STREAM_AREA;
        if g.read::<2>(a + 8).is_some_and(|h| h != [0, 0]) {
            plain(g, data, STREAM_RELEASE, &[a + 8]);
            g.write(a + 8, &[0u8; 8]);
        }
    }
}

pub const RESTORE_HEALTH: u64 = 0x3c1_1d80;

pub const GET_ENTITY_HEALTH: u64 = 0x3c0_9f50;

pub const HELI_BLADES_SPEED: u64 = 0x44c_37f0;

pub fn heli_blades_full(g: &Game, node: u64) -> bool {
    let _lock = HookLock::take();
    let Some((data, _)) = ready(g, false) else { return false };
    let Ok((_, v0, v1)) = vehicle_handle(g, data, node) else { return false };
    request(g, data, g.base + HELI_BLADES_SPEED, false, &[v0, v1, u64::from(1.0f32.to_bits())], 0).is_some()
}

pub fn vehicle_handle(g: &Game, data: u64, node: u64) -> Result<(u64, u64, u64), String> {
    let rec = vehicles(g)
        .into_iter()
        .find(|(r, _, _)| g.u64_at(r + 0x38) == Some(node))
        .map(|x| x.0)
        .ok_or("VEHICLE NOT FOUND")?;
    put(g, data + 0x3c0, 0);
    put(g, data + 0x3e0, 0);
    request(g, data, g.base + HANDLE_OF, true, &[rec, data + 0x200, 2], 0).ok_or("NO HANDLE")?;
    let vh = g.read::<16>(data + 0x200).ok_or("NO HANDLE")?;
    let v0 = u64::from_le_bytes(vh[0..8].try_into().unwrap());
    let v1 = u64::from_le_bytes(vh[8..16].try_into().unwrap());
    if v0 == 0 {
        return Err("NO HANDLE".into());
    }
    Ok((rec, v0, v1))
}

pub fn physics_instance(g: &Game, node: u64) -> Option<u64> {
    g.u64_at(node + PHYSICS_INSTANCE).filter(|&i| i != 0 && i >> 48 == 0)
}

pub fn instance_forward(g: &Game, node: u64) -> Option<[f32; 3]> {
    let raw = g.read::<12>(physics_instance(g, node)? + INSTANCE_FORWARD)?;
    let f = |i: usize| f32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap());
    let v = [f(0), f(1), f(2)];
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (0.5..2.0).contains(&len).then(|| [v[0] / len, v[1] / len, v[2] / len])
}

pub fn hold_velocity(g: &Game, node: u64, v: [f32; 3], hold: Duration) -> Result<u32, String> {
    let mut bytes = [0u8; 12];
    for (i, x) in v.iter().enumerate() {
        bytes[i * 4..i * 4 + 4].copy_from_slice(&x.to_le_bytes());
    }
    let t = Instant::now();
    let mut writes = 0u32;
    loop {
        let Some(inst) = physics_instance(g, node) else {
            if t.elapsed() >= hold + Duration::from_secs(1) {
                return if writes > 0 {
                    Ok(writes)
                } else {
                    Err("START DRIVING FIRST, A STILL VEHICLE IGNORES IT".into())
                };
            }
            std::thread::sleep(Duration::from_millis(20));
            continue;
        };
        if !g.write(inst + INSTANCE_VELOCITY, &bytes) {
            return Err("CANNOT WRITE THE VELOCITY".into());
        }
        writes += 1;
        if t.elapsed() >= hold {
            return Ok(writes);
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

pub fn vehicle_velocity(g: &Game, node: u64, v: [f32; 3], hold: Duration) -> Result<(), String> {
    let writes = hold_velocity(g, node, v, hold)?;
    log(&format!("vehicle velocity {v:?}: {writes} writes"));
    Ok(())
}

pub fn repair_vehicle(g: &Game, node: u64) -> Result<(), String> {
    let _lock = HookLock::take();
    let (data, _) = ready(g, false).ok_or("HOOK NOT READY")?;
    let (_, v0, v1) = vehicle_handle(g, data, node)?;
    let health =
        |g: &Game| request(g, data, g.base + GET_ENTITY_HEALTH, false, &[v0, v1], 1).map(|r| r[0] as u32 as i32);
    let before = health(g);
    request(g, data, g.base + RESTORE_HEALTH, false, &[v0, v1], 0).ok_or("NOT TAKEN")?;
    if std::env::var_os("VTRAINER_DEBUG").is_some() {
        log(&format!("hook: repair vehicle 0x{v0:x} 0x{v1:x}: health {before:?} -> {:?}", health(g)));
    }
    Ok(())
}
