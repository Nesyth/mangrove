use crate::*;

use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const OUTFIT_REQUEST_ALLOC: u64 = 0x1ad_8d40;

pub const OUTFIT_REQUEST_CAPTURE: u64 = 0x3e8_3710;

pub const OUTFIT_REQUEST_BARE: u64 = 0x3e8_35f0;

pub const OUTFIT_REQUEST_RELEASE: u64 = 0x3e8_ee50;

pub const OUTFIT_REQUEST_ADD_OUTFIT: u64 = 0x3e8_2810;

pub const OUTFIT_REQUEST_ADD_CHARACTER_OUTFIT: u64 = 0x3e8_2870;

pub const OUTFIT_REQUEST_ADD_PED_OUTFIT: u64 = 0x3e8_4630;

pub const MANDY_DEFAULT_OUTFIT: u32 = 0xefe7_506b;

pub const MANDY_BASE: [u32; 3] = [0xed9e_ca8e, 0xfc11_5da0, 0xa63d_b1fa];

pub const OUTFIT_REQUEST_SUBMIT: u64 = 0x279_93d0;

pub const OUTFIT_REQUEST_APPLY: u64 = 0x277_82f0;

pub const OUTFIT_REQUEST_FINISH: u64 = 0x277_24c0;

pub const OUTFIT_REQUEST_TABLE_RVA: u64 = 0x78a_34d4;

pub const FUNCTOR_COPY_U32: u64 = 0x13b_41f0;

pub const FUNCTOR_NOTHING: u64 = 0x000_4380;

const PLAYER_REQUEST_KIND: u64 = 2;

const SUBMIT_NOW: u64 = 1;

const NO_REQUEST: u32 = 0xffff;

const REQUEST_SIZE: u64 = 0x80;

const SUBMIT_AT: u64 = 0x000;

const SLOT_AT: u64 = 0x100;

const APPLY_AT: u64 = 0x200;

static SCRATCH: Mutex<Option<(u32, u64)>> = Mutex::new(None);

fn scratch(g: &Game) -> Result<u64, String> {
    let mut s = SCRATCH.lock().map_err(|_| "BUSY")?;
    if let Some((pid, at)) = *s {
        if pid == g.pid {
            return Ok(at);
        }
    }
    let at = g.alloc(0x1000).ok_or("NO MEMORY IN THE GAME")?;
    *s = Some((g.pid, at));
    Ok(at)
}

fn create_request(g: &Game) -> Result<u32, String> {
    let out = scratch(g)? + SLOT_AT;
    if !g.write(out, &[0xff; 8]) {
        return Err("CANNOT WRITE THE REQUEST SLOT".into());
    }
    call_plain(g, OUTFIT_REQUEST_ALLOC, &[out, out + 4, PLAYER_REQUEST_KIND]).ok_or("THE GAME IS PAUSED OR BUSY")?;
    let request = g.u32_at(out).ok_or("CANNOT READ THE REQUEST")?;
    if request & 0xffff == NO_REQUEST {
        return Err("NO FREE OUTFIT REQUEST".into());
    }
    Ok(request)
}

fn fill_request(g: &Game, native: u64, handle: (u64, u64), request: u32) -> Result<(), String> {
    let r = call_native(g, native, &[handle.0, handle.1, u64::from(request)], 1).ok_or("THE GAME IS PAUSED OR BUSY")?;
    if r[0] & 0xff == 0 {
        return Err("THE GAME REFUSED THE OUTFIT REQUEST".into());
    }
    Ok(())
}

fn release_request(g: &Game, request: u32) {
    let _ = call_native(g, OUTFIT_REQUEST_RELEASE, &[u64::from(request)], 0);
}

fn quiet_functors(g: &Game, at: u64, request: u32) -> Result<(u64, u64), String> {
    let base = g.base;
    let mut block = [0u8; 0x60];
    block[0..4].copy_from_slice(&request.to_le_bytes());
    block[4..8].copy_from_slice(&request.to_le_bytes());
    let first = [at, base + FUNCTOR_NOTHING, base + FUNCTOR_COPY_U32, base + FUNCTOR_NOTHING];
    let second = [at + 4, base + FUNCTOR_NOTHING, base + FUNCTOR_COPY_U32, base + FUNCTOR_NOTHING];
    for (k, functor) in [first, second].iter().enumerate() {
        for (i, v) in functor.iter().enumerate() {
            let o = 0x20 + k * 0x20 + i * 8;
            block[o..o + 8].copy_from_slice(&v.to_le_bytes());
        }
    }
    if !g.write(at, &block) || g.read::<0x60>(at) != Some(block) {
        return Err("CANNOT WRITE THE REQUEST CALLBACKS".into());
    }
    Ok((at + 0x20, at + 0x40))
}

fn request_flags(g: &Game, request: u32) -> Option<[u8; 4]> {
    let count = g.u32_at(g.base + OUTFIT_REQUEST_TABLE_RVA)?;
    let index = request & 0xffff;
    if index >= count {
        return None;
    }
    let entry = g.base + OUTFIT_REQUEST_TABLE_RVA + 4 + u64::from(index) * REQUEST_SIZE;
    let tail = g.read::<8>(entry + 0x78)?;
    (u32::from(u16::from_le_bytes([tail[0], tail[1]])) == request >> 16).then(|| [tail[3], tail[4], tail[5], tail[6]])
}

fn submit_request(g: &Game, request: u32) -> Result<(), String> {
    let (first, second) = quiet_functors(g, scratch(g)? + SUBMIT_AT, request)?;
    let r = call_plain(g, OUTFIT_REQUEST_SUBMIT, &[u64::from(request), SUBMIT_NOW, first, second])
        .ok_or("THE GAME IS PAUSED OR BUSY")?;
    if r as u32 == 0 {
        return Err("THE GAME DID NOT START THE OUTFIT CHANGE".into());
    }
    let started = Instant::now();
    loop {
        if request_flags(g, request).is_some_and(|f| f[1] != 0 && f[2] != 0) {
            return Ok(());
        }
        if started.elapsed() > Duration::from_secs(10) {
            return Err("THE OUTFIT DID NOT LOAD IN 10 S".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[derive(Clone, Copy)]
pub struct Target {
    pub entity: u64,
    pub handle: (u64, u64),
}

pub fn player_target(g: &Game) -> Result<Target, String> {
    let entity = entity_of(g).ok_or("NO PLAYER YET")?;
    let handle = {
        let _lock = HookLock::take();
        ready(g, false).map(|(_, handle)| handle).ok_or("NO PLAYER YET")?
    };
    Ok(Target { entity, handle })
}

pub fn ped_target(g: &Game, p: &Ped) -> Result<Target, String> {
    let handle = if p.handle.0 != 0 { p.handle } else { make_handle(g, p.entity).ok_or("NO HANDLE FOR THAT PED")? };
    Ok(Target { entity: p.entity, handle })
}

struct Worn {
    pid: u32,
    entity: u64,
    kept: u32,
    applied: Option<u32>,
}

static WORN: Mutex<Vec<Worn>> = Mutex::new(Vec::new());

fn apply_request(g: &Game, target: Target, request: u32) -> Result<(), String> {
    let archetype = g.u64_at(target.entity + 0x20).filter(|&a| a != 0).ok_or("THE PED HAS NO MODEL")?;
    g.u64_at(archetype + MODEL_ID_OFFSET).ok_or("THE PED'S MODEL IS NOT READABLE")?;
    let (first, second) = quiet_functors(g, scratch(g)? + APPLY_AT, request)?;
    let started = Instant::now();
    loop {
        let r = call_plain(g, OUTFIT_REQUEST_APPLY, &[target.entity, u64::from(request), first, second])
            .ok_or("THE GAME IS PAUSED OR BUSY")?;
        if r & 0xff != 0 {
            break;
        }
        if started.elapsed() > Duration::from_secs(5)
            || !request_flags(g, request).is_some_and(|f| f[1] != 0 && f[2] != 0)
        {
            return Err("THE GAME DID NOT PUT THE OUTFIT ON".into());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    finish_request(g, request);
    Ok(())
}

pub fn finish_request(g: &Game, request: u32) {
    let _ = call_plain(g, OUTFIT_REQUEST_FINISH, &[u64::from(request)]);
}

pub fn wear(g: &Game, target: Target, request: u32) -> Result<(), String> {
    if !request_flags(g, request).is_some_and(|f| f[1] != 0 && f[2] != 0) {
        submit_request(g, request)?;
    }
    apply_request(g, target, request)
}

fn add_outfit(g: &Game, request: u32, target: Target, outfit: Outfit) -> Result<(), String> {
    let hash = u64::from(outfit.hash);
    let r = match outfit.source {
        OutfitSource::Any => call_native(g, OUTFIT_REQUEST_ADD_OUTFIT, &[u64::from(request), hash], 1),
        OutfitSource::Character(model) => {
            call_native(g, OUTFIT_REQUEST_ADD_CHARACTER_OUTFIT, &[u64::from(request), hash, model], 1)
        }
        OutfitSource::Ped(flags) => call_native(
            g,
            OUTFIT_REQUEST_ADD_PED_OUTFIT,
            &[u64::from(request), hash, target.handle.0, target.handle.1, flags],
            1,
        ),
    }
    .ok_or("THE GAME IS PAUSED OR BUSY")?;
    let outfit = outfit.hash;
    if r[0] & 0xff == 0 {
        return Err(format!("THE GAME REFUSED OUTFIT {outfit:08X}"));
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub struct Outfit {
    pub hash: u32,
    pub source: OutfitSource,
}

#[derive(Clone, Copy)]
pub enum OutfitSource {
    Any,
    Character(u64),
    Ped(u64),
}

pub fn dress(g: &Game, target: Target, outfits: &[Outfit]) -> Result<(), String> {
    dress_from(g, target, outfits, OUTFIT_REQUEST_BARE)
}

pub fn dress_over(g: &Game, target: Target, outfits: &[Outfit]) -> Result<(), String> {
    dress_from(g, target, outfits, OUTFIT_REQUEST_CAPTURE)
}

fn dress_from(g: &Game, target: Target, outfits: &[Outfit], base: u64) -> Result<(), String> {
    let kept = create_request(g)?;
    if let Err(e) = fill_request(g, OUTFIT_REQUEST_CAPTURE, target.handle, kept) {
        release_request(g, kept);
        return Err(e);
    }
    let bare = create_request(g)?;
    let filled = fill_request(g, base, target.handle, bare)
        .and_then(|_| outfits.iter().try_for_each(|&o| add_outfit(g, bare, target, o)))
        .and_then(|_| wear(g, target, bare));
    if let Err(e) = filled {
        release_request(g, bare);
        release_request(g, kept);
        return Err(e);
    }
    let mut worn = WORN.lock().map_err(|_| "BUSY")?;
    worn.retain(|w| {
        let same = w.pid == g.pid && w.entity == target.entity;
        if same {
            release_request(g, w.kept);
            if let Some(a) = w.applied {
                release_request(g, a);
            }
        }
        !same && w.pid == g.pid
    });
    worn.push(Worn { pid: g.pid, entity: target.entity, kept, applied: Some(bare) });
    Ok(())
}

pub fn undress(g: &Game, target: Target) -> Result<(), String> {
    let mut worn = WORN.lock().map_err(|_| "BUSY")?;
    let Some(i) = worn.iter().position(|w| w.pid == g.pid && w.entity == target.entity) else {
        return Err("NOTHING TO PUT BACK ON".into());
    };
    wear(g, target, worn[i].kept)?;
    if let Some(a) = worn[i].applied.take() {
        release_request(g, a);
    }
    Ok(())
}

pub fn is_undressed(g: &Game, entity: u64) -> bool {
    WORN.lock().ok().is_some_and(|w| w.iter().any(|w| w.pid == g.pid && w.entity == entity && w.applied.is_some()))
}

pub fn clothes_off(g: &Game) -> Result<String, String> {
    dress(g, player_target(g)?, &[]).map(|_| "CLOTHES OFF".into())
}

pub fn clothes_on(g: &Game) -> Result<String, String> {
    undress(g, player_target(g)?).map(|_| "CLOTHES BACK ON".into())
}

pub fn clothes_are_off(g: &Game) -> bool {
    entity_of(g).is_some_and(|e| is_undressed(g, e))
}

pub fn wear_outfit(g: &Game, outfit: u32) -> Result<String, String> {
    dress(g, player_target(g)?, &[Outfit { hash: outfit, source: OutfitSource::Any }])
        .map(|_| format!("OUTFIT {outfit:08X} ON"))
}

pub fn wear_character_outfits(g: &Game, model: u64, outfits: &[u32]) -> Result<String, String> {
    let list: Vec<Outfit> =
        outfits.iter().map(|&hash| Outfit { hash, source: OutfitSource::Character(model) }).collect();
    dress(g, player_target(g)?, &list).map(|_| format!("{} CHARACTER OUTFIT PARTS ON", list.len()))
}

pub fn toggle_ped_clothes(g: &Game, ped: &Ped) -> Result<String, String> {
    let target = ped_target(g, ped)?;
    if is_undressed(g, ped.entity) {
        undress(g, target).map(|_| "PED DRESSED AGAIN".into())
    } else {
        dress(g, target, &[]).map(|_| "PED UNDRESSED".into())
    }
}

pub fn undress_all_nearby(g: &Game, radius: f32) -> Result<String, String> {
    let peds = nearby_peds(g, radius);
    if peds.is_empty() {
        return Err(format!("NO PEDS WITHIN {radius:.0} M"));
    }
    let done = peds
        .iter()
        .filter(|p| !is_undressed(g, p.entity) && ped_target(g, p).is_ok_and(|t| dress(g, t, &[]).is_ok()))
        .count();
    Ok(format!("{done} OF {} PEDS UNDRESSED", peds.len()))
}

pub fn wear_ped_outfits(g: &Game, outfits: &[u32], flags: u64) -> Result<String, String> {
    let list: Vec<Outfit> = outfits.iter().map(|&hash| Outfit { hash, source: OutfitSource::Ped(flags) }).collect();
    dress(g, player_target(g)?, &list).map(|_| format!("{} PED OUTFIT PARTS ON", list.len()))
}

pub const OUTFIT_SET_TABLE_RVA: u64 = 0x78a_9640;

const ARCHETYPE_SET_KEY: u64 = 0x21c;

#[derive(Clone, Copy)]
pub struct SetItem {
    pub key: u32,
    pub outfit: u32,
    pub flags: u32,
}

pub fn character_set(g: &Game, entity: u64) -> Vec<SetItem> {
    let mut out = Vec::new();
    let Some(archetype) = g.u64_at(entity + 0x20).filter(|&a| a != 0) else { return out };
    let Some(key) = g.u32_at(archetype + ARCHETYPE_SET_KEY).filter(|&k| k != 0) else { return out };
    let Some(table) = g.u64_at(g.base + OUTFIT_SET_TABLE_RVA).filter(|&t| t != 0) else { return out };
    let Some(cap) = g.u32_at(table).filter(|&c| c.is_power_of_two() && c <= 1 << 20) else { return out };
    let Some(entries) = g.u64_at(table + 8).filter(|&e| e != 0) else { return out };
    let mut i = key & (cap - 1);
    for _ in 0..cap {
        let e = entries + u64::from(i) * 0x18;
        let Some(k) = g.u32_at(e) else { return out };
        if k == 0 {
            return out;
        }
        if k == key {
            let n = g.u32_at(e + 0xc).unwrap_or(0).min(4096);
            let Some(items) = g.u64_at(e + 0x10).filter(|&p| p != 0) else { return out };
            let Some(raw) = g.read_vec(items, n as usize * 0x20) else { return out };
            for c in raw.as_chunks::<0x20>().0 {
                let w = |o: usize| u32::from_le_bytes(c[o..o + 4].try_into().unwrap());
                out.push(SetItem { key: w(0), outfit: w(4), flags: w(0x18) });
            }
            return out;
        }
        i = (i + 1) & (cap - 1);
    }
    out
}

pub fn wear_set_item(g: &Game, key: u32) -> Result<String, String> {
    let target = player_target(g)?;
    let archetype = g.u64_at(target.entity + 0x20).filter(|&a| a != 0).ok_or("THE PLAYER HAS NO MODEL")?;
    let model = g.u64_at(archetype + MODEL_ID_OFFSET).ok_or("THE PLAYER'S MODEL IS NOT READABLE")?;
    let piece = [Outfit { hash: key, source: OutfitSource::Character(model) }];
    dress_over(g, target, &piece).or_else(|_| dress(g, target, &piece)).map(|_| format!("WEARING {key:08X}"))
}

pub const OUTFIT_STORES_RVA: u64 = 0xab5_6730;

const OUTFIT_DEF_SIZE: u64 = 0x50;

pub fn loaded_outfits(g: &Game) -> std::collections::HashSet<u32> {
    let mut out = std::collections::HashSet::new();
    let Some(store) = g.u64_at(g.base + OUTFIT_STORES_RVA).filter(|&s| s != 0) else { return out };
    let Some(count) = g.u32_at(store + 8).filter(|&c| c <= 200_000) else { return out };
    let Some(arr) = g.u64_at(store + 0x10).filter(|&a| a != 0) else { return out };
    if let Some(raw) = g.read_vec(arr, (u64::from(count) * OUTFIT_DEF_SIZE) as usize) {
        for d in raw.as_chunks::<{ OUTFIT_DEF_SIZE as usize }>().0 {
            out.insert(u32::from_le_bytes(d[0..4].try_into().unwrap()));
        }
    }
    out
}

pub fn character_wardrobe(g: &Game, entity: u64) -> Vec<(SetItem, bool)> {
    let loaded = loaded_outfits(g);
    let mut items: Vec<(SetItem, bool)> =
        character_set(g, entity).into_iter().map(|i| (i, loaded.contains(&i.outfit))).collect();
    items.sort_by_key(|(_, ok)| !*ok);
    items
}

#[derive(Clone)]
pub struct Wardrobe {
    pub model: u64,
    pub label: String,
    pub items: Vec<SetItem>,
}

fn set_items(g: &Game, key: u32) -> Vec<SetItem> {
    let mut out = Vec::new();
    let Some(table) = g.u64_at(g.base + OUTFIT_SET_TABLE_RVA).filter(|&t| t != 0) else { return out };
    let Some(cap) = g.u32_at(table).filter(|&c| c.is_power_of_two() && c <= 1 << 20) else { return out };
    let Some(entries) = g.u64_at(table + 8).filter(|&e| e != 0) else { return out };
    let mut i = key & (cap - 1);
    for _ in 0..cap {
        let e = entries + u64::from(i) * 0x18;
        let Some(k) = g.u32_at(e).filter(|&k| k != 0) else { return out };
        if k == key {
            let n = g.u32_at(e + 0xc).unwrap_or(0).min(4096);
            let Some(items) = g.u64_at(e + 0x10).filter(|&p| p != 0) else { return out };
            let Some(raw) = g.read_vec(items, n as usize * 0x20) else { return out };
            for c in raw.as_chunks::<0x20>().0 {
                let w = |o: usize| u32::from_le_bytes(c[o..o + 4].try_into().unwrap());
                out.push(SetItem { key: w(0), outfit: w(4), flags: w(0x18) });
            }
            return out;
        }
        i = (i + 1) & (cap - 1);
    }
    out
}

pub fn other_wardrobes(g: &Game) -> Vec<Wardrobe> {
    let loaded = loaded_outfits(g);
    let mine = entity_of(g).and_then(|e| g.u64_at(e + 0x20)).and_then(|a| g.u64_at(a + MODEL_ID_OFFSET));
    let names: Vec<(u64, &str)> =
        ["LUCIA", "JASON", "MANDY", "BRIAN"].iter().filter_map(|n| character_model(g, n).map(|m| (m, *n))).collect();
    let mut out = Vec::new();
    for m in ped_models(g) {
        if Some(m.id) == mine {
            continue;
        }
        let Some(object) = model_object_of(g, m.id) else { continue };
        let Some(key) = g.u32_at(object + ARCHETYPE_SET_KEY).filter(|&k| k != 0) else { continue };
        let items: Vec<SetItem> = set_items(g, key).into_iter().filter(|i| loaded.contains(&i.outfit)).collect();
        if items.is_empty() {
            continue;
        }
        let label = names
            .iter()
            .find(|(id, _)| *id == m.id)
            .map_or_else(|| format!("{} {:08X}", model_kind(g, m.id), m.id as u32), |(_, n)| (*n).to_string());
        out.push(Wardrobe { model: m.id, label, items });
    }
    out.sort_by_key(|w| std::cmp::Reverse(w.items.len()));
    out
}

pub fn restore_look(g: &Game) -> Result<String, String> {
    let me = entity_of(g).ok_or("NO PLAYER YET")?;
    let model = g.u64_at(me + 0x20).and_then(|a| g.u64_at(a + MODEL_ID_OFFSET)).ok_or("NO MODEL")?;
    let base: Vec<u32> = character_set(g, me).into_iter().filter(|i| i.flags & 1 != 0).map(|i| i.key).collect();
    if base.is_empty() {
        return Err("THIS MODEL HAS NO BASE LOOK".into());
    }
    wear_character_outfits(g, model, &base).map(|_| "YOUR OWN LOOK IS BACK".into())
}
