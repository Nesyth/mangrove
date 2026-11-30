use crate::*;

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const CHARACTER_LOOKUP: u64 = 0x1a_3430;

pub const CHARACTER_IN_VEHICLE: u64 = 0x4bf_31a0;

pub const CHARACTER_TABLE_RVA: u64 = 0x9e2_ff18;

const CHARACTER_GROUP: u64 = 0x1310;

const CHARACTER_SLOT: usize = 0x130;

const NOT_SEATED: i32 = -3;

pub const CHANGE_PLAYER_PED: u64 = 0x44f_cea0;

pub const PED_CLASS: u64 = 0x8000_0014;

pub const PED_MODEL_VTABLE: u64 = 0x650_53a0;

const PED_MODEL_NAME: u64 = 0x110;

const POOL_FREE_MASK: u32 = 0x1_ffff;

pub const CHARACTERS: [&str; 4] = ["LUCIA", "JASON", "MANDY", "BRIAN"];

static HOME: Mutex<Option<(u32, (u64, u64))>> = Mutex::new(None);

static SWITCHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Clone, Copy)]
pub struct PedModel {
    pub id: u64,
    pub name: u32,
}

pub fn joaat(text: &str) -> u32 {
    let mut h: u32 = 0;
    for b in text.to_ascii_lowercase().bytes() {
        h = h.wrapping_add(u32::from(b));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

pub fn character_model(g: &Game, name: &str) -> Option<u64> {
    let entry = call_plain(g, CHARACTER_LOOKUP, &[u64::from(joaat(name))]).filter(|&p| p != 0)?;
    g.u64_at(entry).filter(|&m| m != 0)
}

pub fn ped_models(g: &Game) -> Vec<PedModel> {
    let vtable = g.base + PED_MODEL_VTABLE;
    let mut out: Vec<PedModel> = all_models(g)
        .into_iter()
        .filter_map(|(id, index)| {
            let object = model_object(g, index)?;
            (g.u64_at(object)? == vtable).then_some(())?;
            Some(PedModel { id, name: g.u32_at(object + PED_MODEL_NAME).unwrap_or(0) })
        })
        .collect();
    out.sort_by_key(|m| (m.name, m.id));
    out.dedup_by_key(|m| m.id);
    out
}

pub fn pool_peds(g: &Game) -> Vec<(u64, u32, u64)> {
    let mut out = Vec::new();
    let Some(me) = entity_of(g) else { return out };
    let Some(ped_vtable) = g.u64_at(me) else { return out };
    let Some(pool) = g.u64_at(g.base + ENTITY_POOL_RVA).filter(|&p| p != 0) else { return out };
    let (Some(array), Some(stride), Some(cap), Some(flags)) =
        (g.u64_at(pool), g.u32_at(pool + 8), g.u32_at(pool + 0xc), g.u64_at(pool + 0x28))
    else {
        return out;
    };
    if stride < 0x28 || cap == 0 || cap > 8192 {
        return out;
    }
    let Some(gens) = g.read_vec(flags, cap as usize * 4) else { return out };
    let per_page = (0x1000 / stride).max(1) as usize;
    let mut page: Option<Vec<u8>> = None;
    for i in 0..cap as usize {
        if i % per_page == 0 {
            let n = per_page.min(cap as usize - i);
            page = g.read_vec(array + i as u64 * u64::from(stride), n * stride as usize);
        }
        let Some(raw) = page.as_ref() else { continue };
        let e = &raw[(i % per_page) * stride as usize..];
        let q = |k: usize| u64::from_le_bytes(e[k..k + 8].try_into().unwrap());
        if q(0) != ped_vtable {
            continue;
        }
        let Some(model) = g.u64_at(q(0x20)).and(g.u64_at(q(0x20) + MODEL_ID_OFFSET)) else { continue };
        let flags = u32::from_le_bytes(gens[i * 4..i * 4 + 4].try_into().unwrap());
        if flags & POOL_FREE_MASK != POOL_FREE_MASK {
            continue;
        }
        out.push((array + i as u64 * u64::from(stride), flags >> 17, model));
    }
    out
}

pub fn make_handle(g: &Game, entity: u64) -> Option<(u64, u64)> {
    if let Some(h) = handle_of(g, entity) {
        return Some(h);
    }
    let _lock = HookLock::take();
    let (data, _) = ready(g, false)?;
    handle_for(g, data, entity).ok()
}

fn handle_for(g: &Game, data: u64, entity: u64) -> Result<(u64, u64), String> {
    put(g, data + 0x3c0, 0);
    put(g, data + 0x3e0, 0);
    request(g, data, g.base + HANDLE_OF, true, &[entity, data + 0x200, 2], 0).ok_or("NO HANDLE FOR THAT PED")?;
    let h = g.read::<16>(data + 0x200).ok_or("NO HANDLE FOR THAT PED")?;
    let key = u64::from_le_bytes(h[0..8].try_into().unwrap());
    let id = u64::from_le_bytes(h[8..16].try_into().unwrap());
    if key == 0 {
        return Err("NO HANDLE FOR THAT PED".into());
    }
    Ok((key, id))
}

fn remember_home(g: &Game, now: (u64, u64)) {
    if let Ok(mut home) = HOME.lock() {
        if home.is_none_or(|(pid, _)| pid != g.pid) {
            *home = Some((g.pid, now));
        }
    }
}

fn switch_to(g: &Game, data: u64, cached: (u64, u64), to: (u64, u64)) -> Result<(), String> {
    let from = entity_of(g).and_then(|e| handle_of(g, e)).unwrap_or(cached);
    remember_home(g, from);
    put(g, data + 0x3c0, 0);
    put(g, data + 0x3e0, 0);
    let r = request(g, data, g.base + CHANGE_PLAYER_PED, false, &[0, to.0, to.1, 0, 0, 0], 1)
        .ok_or("THE GAME DID NOT TAKE THE SWITCH")?;
    log(&format!("character: switch 0x{:x} 0x{:x} -> 0x{:x} 0x{:x}: {:x}", from.0, from.1, to.0, to.1, r[0]));
    if r[0] & 0xff == 0 {
        return Err("THE GAME REFUSED THE SWITCH".into());
    }
    set_player_handle(g, to);
    let home = HOME.lock().ok().and_then(|h| h.map(|(_, h)| h));
    SWITCHED.store(home != Some(to), std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

pub fn become_ped(g: &Game, entity: u64) -> Result<String, String> {
    let _lock = HookLock::take();
    let (data, me) = ready(g, false).ok_or("SCRIPT HOOK NOT READY")?;
    let to = handle_for(g, data, entity)?;
    switch_to(g, data, me, to)?;
    Ok("YOU ARE THAT PED NOW".into())
}

pub fn character_table(g: &Game) -> Vec<(u32, u64)> {
    let mut out = Vec::new();
    let Some(table) = g.u64_at(g.base + CHARACTER_TABLE_RVA).filter(|&t| t != 0) else { return out };
    let Some(groups) = g.u32_at(table).filter(|&n| n > 0 && n <= 4096) else { return out };
    let Some(array) = g.u64_at(table + 8).filter(|&a| a != 0) else { return out };
    for gi in 0..u64::from(groups) {
        let Some(raw) = g.read_vec(array + gi * CHARACTER_GROUP, CHARACTER_GROUP as usize) else { continue };
        for s in 0..16 {
            if raw[s] & 0x80 != 0 {
                continue;
            }
            let o = 0x10 + s * CHARACTER_SLOT;
            let key = u32::from_le_bytes(raw[o..o + 4].try_into().unwrap());
            let model = u64::from_le_bytes(raw[o + 8..o + 16].try_into().unwrap());
            if key != 0 && model != 0 {
                out.push((key, model));
            }
        }
    }
    out
}

pub const PEOPLE_KINDS: [u32; 16] = [
    0xfde1_b414,
    0x9007_43e9,
    0x8543_9f41,
    0x8806_5327,
    0x7e28_0129,
    0xeb76_dbbf,
    0xc6dc_e8b5,
    0x0342_88c4,
    0xe3be_0cfc,
    0x5476_436f,
    0xe434_c81a,
    0x25dd_20aa,
    0x7d44_1b46,
    0xa16c_3e7c,
    0x2fe5_af54,
    0x257e_5bac,
];

pub fn model_kind(g: &Game, model: u64) -> &'static str {
    let Some(object) = model_object_of(g, model) else { return "UNKNOWN" };
    let Some(kind) = g.u32_at(object + PED_MODEL_NAME) else { return "UNKNOWN" };
    if let Some((_, n)) = ANIMAL_KINDS.iter().find(|(k, _)| *k == kind) {
        return n;
    }
    if PEOPLE_KINDS.contains(&kind) {
        "PERSON"
    } else {
        "UNKNOWN"
    }
}

#[derive(Clone)]
pub struct Makeable {
    pub key: u32,
    pub model: u64,
    pub kind: &'static str,
}

pub fn makeable_models(g: &Game) -> Vec<Makeable> {
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<Makeable> = character_table(g)
        .into_iter()
        .filter(|(_, m)| seen.insert(*m))
        .map(|(key, model)| Makeable { key, model, kind: model_kind(g, model) })
        .filter(|m| m.kind != "UNKNOWN")
        .collect();
    out.sort_by(|a, b| (a.kind, a.model).cmp(&(b.kind, b.model)));
    out
}

fn anchor_vehicle(g: &Game, data: u64) -> Result<(u64, u64), String> {
    let me = entity_of(g).ok_or("NO PLAYER YET")?;
    let here = entity_position(g, me).ok_or("CANNOT READ THE PLAYER")?;
    let d = |p: [f32; 3]| ((p[0] - here[0]).powi(2) + (p[1] - here[1]).powi(2) + (p[2] - here[2]).powi(2)).sqrt();
    let mut near: Vec<(u64, [f32; 3], u64)> = vehicles(g).into_iter().filter(|(_, p, _)| d(*p) < 250.0).collect();
    near.sort_by(|a, b| d(a.1).total_cmp(&d(b.1)));
    for (rec, _, _) in near.into_iter().take(6) {
        put(g, data + 0x3c0, 0);
        put(g, data + 0x3e0, 0);
        if request(g, data, g.base + HANDLE_OF, true, &[rec, data + 0x200, 2], 0).is_none() {
            continue;
        }
        let Some(h) = g.read::<16>(data + 0x200) else { continue };
        let key = u64::from_le_bytes(h[0..8].try_into().unwrap());
        let id = u64::from_le_bytes(h[8..16].try_into().unwrap());
        if key != 0 {
            return Ok((key, id));
        }
    }
    Err("NO VEHICLE WITHIN 250 M, THE GAME MAKES CHARACTERS NEXT TO ONE".into())
}

fn make_character(g: &Game, data: u64, key: u32, model: u64, anchor: (u64, u64), seat: i32) -> Result<u64, String> {
    let t0 = Instant::now();
    if let Err(e) = stream_model(g, model, Duration::from_secs(8)) {
        log(&format!(
            "character: model 0x{model:x} not streamed first ({e}) after {} ms; the game streams it",
            t0.elapsed().as_millis()
        ));
    }
    let made = make_character_now(g, data, key, model, anchor, seat);
    release_stream(g);
    made
}

fn make_character_now(g: &Game, data: u64, key: u32, model: u64, anchor: (u64, u64), seat: i32) -> Result<u64, String> {
    let before: HashMap<u64, u32> = pool_peds(g).into_iter().map(|(e, gen, _)| (e, gen)).collect();
    let args = [anchor.0, anchor.1, u64::from(key), u64::from(seat as u32), 0, 0, 0, 0, PED_CLASS];
    let own = streaming_scripts(g).first().copied().unwrap_or_else(|| owner(g));
    put(g, data + 0x3c0, u64::from(own));
    put(g, data + 0x3e0, 0);
    put(g, data + 0x38, 0);
    let made = request_then(g, data, g.base + CHARACTER_IN_VEHICLE, false, &args, 1, g.base + GC_ROOT);
    put(g, data + 0x38, g.base + PLAIN_NATIVE);
    put(g, data + 0x3c0, 0);
    log(&format!("character: make 0x{key:08x} model 0x{model:x} seat {seat}: {:x?}", made.map(|r| r[0])));
    let made = made.ok_or("THE GAME DID NOT TAKE THE REQUEST")?;
    let mut root = taken_root(g, data, made[0]);
    let started = Instant::now();
    loop {
        if let Some((e, gen, _)) =
            pool_peds(g).into_iter().find(|&(e, gen, m)| m == model && before.get(&e) != Some(&gen))
        {
            log(&format!("character: made ped 0x{e:x} after {:?}", started.elapsed()));
            drop_root(g, data, root.take());
            std::thread::sleep(Duration::from_millis(400));
            if !pool_peds(g).into_iter().any(|(x, xg, xm)| x == e && xg == gen && xm == model) {
                return Err("THE GAME REMOVED IT AT ONCE, PICK ANOTHER".into());
            }
            return Ok(e);
        }
        if started.elapsed() > Duration::from_secs(15) {
            return Err("THE GAME DID NOT MAKE IT, TRY AGAIN".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn become_key(g: &Game, key: u32, model: u64) -> Result<String, String> {
    let _watchdog = WatchdogHold::take(g);
    let here = where_now(g);
    let ped = {
        let _lock = HookLock::take();
        let (data, _) = ready(g, false).ok_or("SCRIPT HOOK NOT READY")?;
        let anchor = anchor_vehicle(g, data)?;
        make_character(g, data, key, model, anchor, NOT_SEATED)?
    };
    become_ped(g, ped)?;
    stay_here(g, here.map(|(p, _)| (p, true)));
    Ok(format!("YOU ARE {} {:08X} NOW", model_kind(g, model), model as u32))
}

pub fn become_model(g: &Game, model: u64) -> Result<String, String> {
    let key = character_table(g)
        .into_iter()
        .find(|(_, m)| *m == model)
        .map(|(k, _)| k)
        .ok_or("THE GAME CANNOT MAKE THIS MODEL YET")?;
    become_key(g, key, model)
}

pub fn story_ped(g: &Game, name: &str) -> Option<u64> {
    let model = character_model(g, name)?;
    pool_peds(g).into_iter().find(|&(_, _, m)| m == model).map(|(e, _, _)| e)
}

fn where_now(g: &Game) -> Option<([f32; 3], bool)> {
    let b = body(g)?;
    let p = entity_of(g).and_then(|e| entity_position(g, e))?;
    Some((p, b.vehicle))
}

fn stay_here(g: &Game, here: Option<([f32; 3], bool)>) {
    let Some((p, in_vehicle)) = here else { return };
    std::thread::sleep(Duration::from_millis(300));
    let to = [p[0] + if in_vehicle { 2.5 } else { 0.0 }, p[1], p[2] + 0.3];
    let animal = entity_of(g).is_some_and(|e| is_animal(g, e));
    let how = if animal { place_body(g, to) } else { teleport(g, to) };
    log(&format!("character: kept the spot{}: {how}", if animal { " (animal, direct)" } else { "" }));
}

pub fn become_character(g: &Game, name: &str) -> Result<String, String> {
    if let Some(ped) = story_ped(g, name) {
        if Some(ped) == entity_of(g) {
            return Ok(format!("YOU ARE {name} ALREADY"));
        }
        let here = where_now(g);
        become_ped(g, ped)?;
        stay_here(g, here);
        return Ok(format!("YOU ARE {name} NOW"));
    }
    let model = character_model(g, name).ok_or_else(|| format!("THE GAME HAS NO CHARACTER {name}"))?;
    become_key(g, joaat(name), model).map(|_| format!("YOU ARE {name} NOW"))
}

pub fn make_current_home(g: &Game) {
    if let Some(h) = entity_of(g).and_then(|e| handle_of(g, e)) {
        if let Ok(mut home) = HOME.lock() {
            *home = Some((g.pid, h));
        }
        SWITCHED.store(false, std::sync::atomic::Ordering::Relaxed);
    }
}

pub fn become_random_person(g: &Game) -> Result<String, String> {
    let people: Vec<Makeable> = makeable_models(g).into_iter().filter(|m| m.kind == "PERSON").collect();
    if people.is_empty() {
        return Err("THE GAME LISTS NO PEOPLE".into());
    }
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as usize);
    let m = &people[seed % people.len()];
    become_key(g, m.key, m.model)
}

pub fn switched() -> bool {
    SWITCHED.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn follow_player(g: &Game, last: &mut u32) {
    let Some(now) = g.u32_at(g.base + PLAYER_HANDLE_RVA) else { return };
    if now == *last {
        return;
    }
    *last = now;
    if let Some(h) = entity_of(g).and_then(|e| handle_of(g, e)) {
        set_player_handle(g, h);
        log(&format!("character: the player is now 0x{:x} 0x{:x}", h.0, h.1));
    }
}

pub fn back_home(g: &Game) -> Result<String, String> {
    let home =
        HOME.lock().ok().and_then(|h| h.filter(|(pid, _)| *pid == g.pid)).map(|(_, h)| h).ok_or("YOU ARE YOURSELF")?;
    let _lock = HookLock::take();
    let (data, me) = ready(g, false).ok_or("SCRIPT HOOK NOT READY")?;
    if me == home {
        return Ok("YOU ARE YOURSELF".into());
    }
    let here = where_now(g);
    switch_to(g, data, me, home)?;
    stay_here(g, here);
    Ok("BACK TO YOURSELF".into())
}

pub const ANIMAL_KINDS: [(u32, &str); 27] = [
    (0x8b09_733b, "DOG"),
    (0x95a6_f147, "HORSE"),
    (0xa34e_f87c, "FOX"),
    (0x2205_0993, "RAT"),
    (0x1cf5_4a70, "BAT"),
    (0xee34_01b8, "BOAR"),
    (0x31e5_0e10, "DEER"),
    (0xee25_b548, "COYOTE"),
    (0xcd3b_55fa, "RABBIT"),
    (0x4905_e613, "SQUIRREL"),
    (0x6592_5e4d, "RACCOON"),
    (0xdfb7_4d91, "OPOSSUM"),
    (0x5f66_fd4b, "ALLIGATOR"),
    (0x6fa2_93c2, "SNAKE"),
    (0xf000_5b0e, "FROG"),
    (0xee7f_148e, "DOLPHIN"),
    (0x56ce_49bf, "WHALE"),
    (0x7a3e_2e0a, "BIRD"),
    (0x2e42_9272, "GOOSE"),
    (0xa138_d8c9, "BEAR"),
    (0xda1a_a69c, "SHEEP"),
    (0xd27e_3d1c, "MONKEY"),
    (0x3948_c1b4, "CHIMPANZEE"),
    (0xbe96_487d, "NUTRIA"),
    (0x28d9_75e5, "MONITOR LIZARD"),
    (0xbb10_a2c6, "TIGER"),
    (0xf5ba_d5d5, "FISH"),
];

pub fn ped_kind(g: &Game, entity: u64) -> &'static str {
    let Some(kind) = g.u64_at(entity + 0x20).and_then(|a| g.u32_at(a + PED_MODEL_NAME)) else { return "PED" };
    if let Some((_, name)) = ANIMAL_KINDS.iter().find(|(k, _)| *k == kind) {
        return name;
    }
    if !PEOPLE_KINDS.contains(&kind) {
        return "PED";
    }
    match kind {
        k if k == joaat("LUCIA") => "LUCIA",
        k if k == joaat("JASON") => "JASON",
        _ => "PERSON",
    }
}

pub fn is_animal(g: &Game, entity: u64) -> bool {
    let kind = g.u64_at(entity + 0x20).and_then(|a| g.u32_at(a + PED_MODEL_NAME));
    kind.is_some_and(|k| ANIMAL_KINDS.iter().any(|(a, _)| *a == k))
}

pub fn character_in_vehicle(g: &Game, name: &str, seat: i32) -> Result<u64, String> {
    let model = character_model(g, name).ok_or_else(|| format!("THE GAME HAS NO CHARACTER {name}"))?;
    let b = body(g).filter(|b| b.vehicle).ok_or("GET IN A VEHICLE FIRST")?;
    let _lock = HookLock::take();
    let (data, _) = ready(g, false).ok_or("SCRIPT HOOK NOT READY")?;
    let (_, vk, vi) = vehicle_handle(g, data, b.at)?;
    make_character(g, data, joaat(name), model, (vk, vi), seat)
}

pub fn enter_nearest_vehicle(g: &Game) -> Result<String, String> {
    let me = entity_of(g).ok_or("NO PLAYER YET")?;
    let here = entity_position(g, me).ok_or("CANNOT READ THE PLAYER")?;
    let d = |p: [f32; 3]| ((p[0] - here[0]).powi(2) + (p[1] - here[1]).powi(2) + (p[2] - here[2]).powi(2)).sqrt();
    let (rec, at, model) = vehicles(g)
        .into_iter()
        .filter(|(_, p, _)| d(*p) < 40.0)
        .min_by(|a, b| d(a.1).total_cmp(&d(b.1)))
        .ok_or("NO VEHICLE WITHIN 40 M")?;
    let _lock = HookLock::take();
    let (data, mine) = ready(g, false).ok_or("SCRIPT HOOK NOT READY")?;
    let player = entity_of(g).and_then(|e| handle_of(g, e)).unwrap_or(mine);
    seat_in(g, data, rec, model, player, None, Duration::ZERO, false)?;
    Ok(format!("IN THE VEHICLE {:.0} M AWAY", d(at)))
}

pub fn spawn_model(g: &Game, key: u32, model: u64) -> Result<String, String> {
    let _watchdog = WatchdogHold::take(g);
    let ped = {
        let _lock = HookLock::take();
        let (data, _) = ready(g, false).ok_or("SCRIPT HOOK NOT READY")?;
        let anchor = anchor_vehicle(g, data)?;
        make_character(g, data, key, model, anchor, NOT_SEATED)?
    };
    bring_ped(g, ped)?;
    Ok(format!("{} {:08X} IS NEXT TO YOU", model_kind(g, model), model as u32))
}

pub fn clone_me(g: &Game) -> Result<String, String> {
    let me = entity_of(g).ok_or("NO PLAYER YET")?;
    let model = g.u64_at(me + 0x20).and_then(|a| g.u64_at(a + MODEL_ID_OFFSET)).ok_or("NO MODEL")?;
    let key = character_table(g)
        .into_iter()
        .find(|(_, m)| *m == model)
        .map(|(k, _)| k)
        .ok_or("THE GAME CANNOT MAKE YOUR MODEL")?;
    spawn_model(g, key, model).map(|_| "YOUR CLONE IS NEXT TO YOU".into())
}
