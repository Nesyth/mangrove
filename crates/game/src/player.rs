use crate::*;

use std::time::Duration;

pub const PLAYER_HANDLE_RVA: u64 = 0x691_d518;

pub const ENTITY_POOL_RVA: u64 = 0xabb_6918;

pub const NODE_TABLE_RVA: u64 = 0xabb_f348;

const NODE_ENTITY: u64 = 0x48;

const ENTITY_KIND: u64 = 0x30;

const VEHICLE_KIND: u8 = 2;

pub struct Body {
    pub at: u64,
    pub vehicle: bool,
}

pub fn entity_of(g: &Game) -> Option<u64> {
    let handle = g.u32_at(g.base + PLAYER_HANDLE_RVA)? as u64;
    let index = handle & 0x1ffff;
    if index == 0x1ffff {
        return None;
    }
    let pool = g.u64_at(g.base + ENTITY_POOL_RVA)?;
    Some(g.u64_at(pool)? + index * g.u32_at(pool + 8)? as u64)
}

pub fn body(g: &Game) -> Option<Body> {
    let handle = g.u32_at(g.base + PLAYER_HANDLE_RVA)? as u64;
    let index = handle & 0x1ffff;
    if index == 0x1ffff {
        return None;
    }
    let pool = g.u64_at(g.base + ENTITY_POOL_RVA)?;
    let entity = g.u64_at(pool)? + index * g.u32_at(pool + 8)? as u64;
    let node = g.u64_at(entity + 0x38).filter(|&n| n != 0)?;
    if let Some(record) = g.u64_at(node + 0x38).filter(|&r| r != 0) {
        let attached = g.u64_at(record + 0x88).unwrap_or(0) != 0;
        let parent = g.u64_at(record + 0xb0).unwrap_or(u64::MAX);
        let i = parent & 0xffff;
        if attached && i != 0xffff {
            let table = g.u64_at(g.u64_at(g.base + NODE_TABLE_RVA)? + 0x28)?;
            let entry = table + i * 16;
            let generation = g.read::<2>(entry + 8).map(u16::from_le_bytes)? as u64;
            if generation == (parent >> 16) & 0xffff {
                if let Some(v) = g.u64_at(entry).filter(|&v| v != 0) {
                    let kind = g.u64_at(v + NODE_ENTITY).filter(|&e| e != 0).and_then(|e| g.read::<1>(e + ENTITY_KIND));
                    if kind == Some([VEHICLE_KIND]) {
                        return Some(Body { at: v, vehicle: true });
                    }
                }
            }
        }
    }
    Some(Body { at: node, vehicle: false })
}

pub fn position(g: &Game, b: &Body) -> Option<[f32; 3]> {
    let raw = g.read::<16>(b.at + 0x80)?;
    let f = |i: usize| f32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap());
    let sx = i16::from_le_bytes([raw[12], raw[13]]) as f32;
    let sy = i16::from_le_bytes([raw[14], raw[15]]) as f32;
    Some([f(0) + 32.0 * sx, f(1) + 32.0 * sy, f(2)])
}

pub fn teleport(g: &Game, to: [f32; 3]) -> String {
    let Some(b) = body(g) else { return "NO PLAYER YET".into() };
    if !b.vehicle && HOVERING.load(std::sync::atomic::Ordering::Relaxed) {
        *FLY_TARGET.lock().unwrap_or_else(|e| e.into_inner()) = Some(to);
        return format!("Flew to {:.0} {:.0} {:.0}", to[0], to[1], to[2]);
    }
    release_matrix(g);
    note_moved();
    if PHYSICS_ASLEEP.load(std::sync::atomic::Ordering::Relaxed) {
        set_player_physics(g, true);
        std::thread::sleep(Duration::from_millis(150));
    }
    let moved = if b.vehicle { teleport_vehicle(g, b.at, to) } else { teleport_player(g, to) };
    if moved {
        return format!(
            "Teleported to {:.0} {:.0} {:.0}{}",
            to[0],
            to[1],
            to[2],
            if b.vehicle { " (vehicle)" } else { "" }
        );
    }
    log(&format!(
        "teleport: the game did not move the {}, placing the body",
        if b.vehicle { "vehicle" } else { "player" }
    ));
    place_body(g, to)
}

pub const WATCHDOG_RESET_RVA: u64 = 0x71b_6330;

pub struct WatchdogHold<'a> {
    g: &'a Game,
    before: Option<u8>,
}

impl<'a> WatchdogHold<'a> {
    pub fn take(g: &'a Game) -> WatchdogHold<'a> {
        let at = g.base + WATCHDOG_RESET_RVA;
        let before = g.read::<1>(at).map(|b| b[0]);
        if let Some(b) = before {
            g.write(at, &[b | 1]);
        }
        WatchdogHold { g, before }
    }
}

impl Drop for WatchdogHold<'_> {
    fn drop(&mut self) {
        if let Some(b) = self.before {
            self.g.write(self.g.base + WATCHDOG_RESET_RVA, &[b]);
        }
    }
}

pub fn place_body(g: &Game, to: [f32; 3]) -> String {
    let Some(b) = body(g) else { return "NO PLAYER YET".into() };
    release_matrix(g);
    note_moved();
    let sx = (to[0] / 32.0).round().clamp(-32768.0, 32767.0) as i16;
    let sy = (to[1] / 32.0).round().clamp(-32768.0, 32767.0) as i16;
    let mut raw = [0u8; 16];
    raw[0..4].copy_from_slice(&(to[0] - 32.0 * f32::from(sx)).to_le_bytes());
    raw[4..8].copy_from_slice(&(to[1] - 32.0 * f32::from(sy)).to_le_bytes());
    raw[8..12].copy_from_slice(&to[2].to_le_bytes());
    raw[12..14].copy_from_slice(&sx.to_le_bytes());
    raw[14..16].copy_from_slice(&sy.to_le_bytes());
    for _ in 0..30 {
        if !g.write(b.at + 0x80, &raw) {
            return "WRITE FAILED".into();
        }
        set_fall_speed(g, &b, None);
        std::thread::sleep(Duration::from_millis(16));
    }
    if let Some(b) = body(g) {
        set_fall_speed(g, &b, None);
    }
    format!("Teleported to {:.0} {:.0} {:.0}{}", to[0], to[1], to[2], if b.vehicle { " (vehicle)" } else { "" })
}

pub fn put_position(g: &Game, b: &Body, to: [f32; 3]) -> bool {
    g.write(b.at + 0x80, &pos_bytes(to))
}

pub const VIEW_RVA: u64 = 0xa94_d9f0;

pub const ARCHETYPES_RVA: u64 = 0xabb_f3b0;

pub fn camera(g: &Game) -> Option<([f32; 3], [f32; 3])> {
    let view = g.u64_at(g.base + VIEW_RVA).filter(|&v| v != 0)?;
    let raw = g.read::<48>(view + 0xd0)?;
    let f = |i: usize| f32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap());
    let right = [f(0), f(1), f(2)];
    let fwd = [-f(8), -f(9), -f(10)];
    let unit = |v: [f32; 3]| (0.9..1.1).contains(&(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt());
    (unit(right) && unit(fwd)).then_some((fwd, right))
}

pub fn camera_position(g: &Game) -> Option<[f32; 3]> {
    let view = g.u64_at(g.base + VIEW_RVA).filter(|&v| v != 0)?;
    let p = g.read_f32x3_at(view + 0x100)?;
    p.iter().all(|v| v.is_finite() && v.abs() < 100_000.0).then_some(p)
}

pub const CAPSULE_VTABLE_RVA: u64 = 0x662_2660;

pub fn pos_bytes(to: [f32; 3]) -> [u8; 16] {
    let sx = (to[0] / 32.0).round().clamp(-32768.0, 32767.0) as i16;
    let sy = (to[1] / 32.0).round().clamp(-32768.0, 32767.0) as i16;
    let mut raw = [0u8; 16];
    raw[0..4].copy_from_slice(&(to[0] - 32.0 * f32::from(sx)).to_le_bytes());
    raw[4..8].copy_from_slice(&(to[1] - 32.0 * f32::from(sy)).to_le_bytes());
    raw[8..12].copy_from_slice(&to[2].to_le_bytes());
    raw[12..14].copy_from_slice(&sx.to_le_bytes());
    raw[14..16].copy_from_slice(&sy.to_le_bytes());
    raw
}

pub fn pin_capsule(g: &Game, b: &Body, to: [f32; 3]) -> bool {
    if b.vehicle {
        return false;
    }
    let Some(phys) = g.u64_at(b.at + 0x20).filter(|&p| p != 0) else { return false };
    if g.u64_at(phys) != Some(g.base + CAPSULE_VTABLE_RVA) {
        return false;
    }
    g.write(phys + 0xc8, &(to[2] - CAPSULE_DROP).to_le_bytes()) && g.write(phys + 0xd0, &[0u8; 12])
}

const CAPSULE_DROP: f32 = 0.942;

const FALL_NOW: u64 = 0x5d8;

const GROUND_STAMPS: [(usize, u64); 3] = [(9, 0xd4), (18, 0xd4), (25, 0x50)];

pub fn keep_ground_stamps(g: &Game, b: &Body) -> bool {
    if b.vehicle {
        return false;
    }
    let Some(me) = entity_of(g) else { return false };
    let Some((fall, _)) = component_of(g, me, FALL_COLUMN_BYTE) else { return false };
    let Some(now) = g.u32_at(fall + FALL_NOW).filter(|&n| n != 0) else { return false };
    let stamp = now.to_le_bytes();
    g.write(b.at + 0xe0, &stamp);
    for (col, off) in GROUND_STAMPS {
        if let Some(c) = component_at(g, me, col) {
            g.write(c + off, &stamp);
        }
    }
    true
}

fn component_at(g: &Game, rec: u64, col: usize) -> Option<u64> {
    let id = g.u32_at(rec + 0x9c)?;
    let t = g.base + ARCHETYPES_RVA + u64::from((id >> 17) & 0x1f) * 0x238;
    let count = u64::from(g.u32_at(t + 0x14)?);
    let col = col as u64;
    if col >= count {
        return None;
    }
    let row = u64::from(id & 0x1ffff);
    let map = g.u64_at(t + 0x20)?;
    let slot = u64::from(u16::from_le_bytes(g.read::<2>(map + (row * count + col) * 2)?));
    if slot == 0xffff {
        return None;
    }
    let cols = g.u64_at(t + 0x30)?;
    let base = g.u64_at(cols + col * 16)?;
    let stride = g.u64_at(cols + col * 16 + 8)?;
    Some(base + slot * stride)
}

pub static MOVED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

static MOVED_AT: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

fn note_moved() {
    MOVED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    *MOVED_AT.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());
}

pub static HOVERING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

static FLY_TARGET: std::sync::Mutex<Option<[f32; 3]>> = std::sync::Mutex::new(None);

pub fn take_fly_target() -> Option<[f32; 3]> {
    FLY_TARGET.lock().unwrap_or_else(|e| e.into_inner()).take()
}

pub fn since_moved() -> Duration {
    MOVED_AT.lock().unwrap_or_else(|e| e.into_inner()).map_or(Duration::MAX, |t| t.elapsed())
}

pub fn set_fall_speed(g: &Game, b: &Body, at_least: Option<f32>) {
    if b.vehicle {
        return;
    }
    let Some(phys) = g.u64_at(b.at + 0x20).filter(|&p| p != 0) else { return };
    let capsule = g.u64_at(phys) == Some(g.base + CAPSULE_VTABLE_RVA);
    let offsets: &[u64] = if capsule { &[0xd0, 0x150, 0x170] } else { &[0x150, 0x170] };
    for &off in offsets {
        match at_least {
            None => {
                g.write(phys + off, &[0u8; 12]);
            }
            Some(min) => {
                if let Some(vz) = g.read::<4>(phys + off + 8).map(f32::from_le_bytes) {
                    if vz < min {
                        g.write(phys + off + 8, &min.to_le_bytes());
                    }
                }
            }
        }
    }
}

pub fn health_block(g: &Game) -> Option<u64> {
    health_block_of(g, entity_of(g)?)
}

pub fn health_block_of(g: &Game, entity: u64) -> Option<u64> {
    let c = damage_component_of(g, entity)?;
    let a = g.u64_at(c + 0x20).filter(|&a| a != 0)?;
    g.u64_at(a + 0x68).filter(|&h| h != 0)
}

pub fn damage_component(g: &Game) -> Option<u64> {
    damage_component_of(g, entity_of(g)?)
}

pub const DAMAGE_COLUMN_BYTE: u64 = 0x4d;

pub const FALL_COLUMN_BYTE: u64 = 0x66;

pub const FALL_START: u64 = 0xb58;

pub fn damage_component_of(g: &Game, rec: u64) -> Option<u64> {
    component_of(g, rec, DAMAGE_COLUMN_BYTE).map(|(c, _)| c)
}

pub const HEALTH_STATES_RVA: u64 = 0x7c3_31d8;

pub const HEALTH_STATES_COUNT_RVA: u64 = 0x7c3_31d0;

pub fn hold_alive(g: &Game) -> Option<u8> {
    let ped = g.u64_at(g.base + PLAYER_PED_RVA).filter(|&p| p != 0)?;
    let index = u64::from(g.u32_at(ped + 0x9c)? & 0x1ffff);
    if index >= u64::from(g.u32_at(g.base + HEALTH_STATES_COUNT_RVA)?) {
        return None;
    }
    let at = g.u64_at(g.base + HEALTH_STATES_RVA).filter(|&a| a != 0)? + index;
    let state = g.read::<1>(at)?[0];
    if state != 5 && state != 6 {
        return None;
    }
    g.write(at, &[0]).then_some(state)
}

pub fn capsule_velocity(g: &Game, b: &Body) -> Option<[f32; 3]> {
    if b.vehicle {
        return None;
    }
    let phys = g.u64_at(b.at + 0x20).filter(|&p| p != 0)?;
    if g.u64_at(phys) != Some(g.base + CAPSULE_VTABLE_RVA) {
        return None;
    }
    g.read_f32x3_at(phys + 0xd0)
}

pub fn push_capsule(g: &Game, b: &Body, v: [f32; 3]) -> bool {
    if b.vehicle {
        return false;
    }
    let Some(phys) = g.u64_at(b.at + 0x20).filter(|&p| p != 0) else { return false };
    if g.u64_at(phys) != Some(g.base + CAPSULE_VTABLE_RVA) {
        return false;
    }
    let mut raw = [0u8; 12];
    for i in 0..3 {
        raw[i * 4..i * 4 + 4].copy_from_slice(&v[i].to_le_bytes());
    }
    g.write(phys + 0xd0, &raw)
}

pub fn heading(g: &Game, b: &Body) -> Option<[f32; 2]> {
    let raw = g.read::<8>(b.at + 0x60)?;
    let fx = f32::from_le_bytes(raw[0..4].try_into().ok()?);
    let fy = f32::from_le_bytes(raw[4..8].try_into().ok()?);
    let len = fx.hypot(fy);
    (len > 0.1).then(|| [fx / len, fy / len])
}

const GROUND_CONTACTS: u64 = 0x3e0;

pub fn ground_contacts(g: &Game) -> Option<u32> {
    let me = entity_of(g)?;
    let (c, size) = component_of(g, me, FALL_COLUMN_BYTE)?;
    (size >= GROUND_CONTACTS + 4).then_some(())?;
    g.u32_at(c + GROUND_CONTACTS)
}

pub fn hold_fall_start_at(g: &Game, top: f32) -> bool {
    let Some(me) = entity_of(g) else { return false };
    let Some((c, _)) = component_of(g, me, FALL_COLUMN_BYTE).filter(|&(_, s)| s >= FALL_START + 4) else {
        return false;
    };
    match g.read::<4>(c + FALL_START).map(f32::from_le_bytes) {
        Some(start) if start.is_finite() && start > top => g.write(c + FALL_START, &top.to_le_bytes()),
        _ => false,
    }
}

pub fn motion_component(g: &Game) -> Option<u64> {
    let me = entity_of(g)?;
    component_of(g, me, FALL_COLUMN_BYTE).map(|(c, _)| c)
}

pub const MOTION_STATE: u64 = 0x237;

pub fn motion_state(g: &Game) -> Option<u8> {
    let c = motion_component(g)?;
    g.read::<1>(c + MOTION_STATE).map(|b| b[0])
}

pub fn hold_fall_start(g: &Game) -> bool {
    let Some(b) = body(g).filter(|b| !b.vehicle) else { return false };
    let (Some(me), Some(p)) = (entity_of(g), position(g, &b)) else { return false };
    let Some((c, _)) = component_of(g, me, FALL_COLUMN_BYTE).filter(|&(_, s)| s >= FALL_START + 4) else {
        return false;
    };
    match g.read::<4>(c + FALL_START).map(f32::from_le_bytes) {
        Some(start) if start.is_finite() && start > p[2] + 0.5 => g.write(c + FALL_START, &p[2].to_le_bytes()),
        _ => false,
    }
}

fn component_of(g: &Game, rec: u64, column_byte: u64) -> Option<(u64, u64)> {
    let id = g.u32_at(rec + 0x9c)?;
    let t = g.base + ARCHETYPES_RVA + u64::from((id >> 17) & 0x1f) * 0x238;
    let count = g.u32_at(t + 0x14)?;
    let col = u64::from(g.read::<1>(t + column_byte)?[0]);
    if count == 0 || col == 0xff {
        return None;
    }
    let row = u64::from(id & 0x1ffff);
    let map = g.u64_at(t + 0x20)?;
    let slot = u64::from(u16::from_le_bytes(g.read::<2>(map + (row * u64::from(count) + col) * 2)?));
    if slot == 0xffff {
        return None;
    }
    let cols = g.u64_at(t + 0x30)?;
    let base = g.u64_at(cols + col * 16)?;
    let stride = g.u64_at(cols + col * 16 + 8)?;
    Some((base + slot * stride, stride))
}

pub fn health_value(enc: u32, raw: u32, kr: u32, s: u32, ror_first: bool) -> f32 {
    let key = raw.rotate_right(kr);
    let x = enc ^ key;
    let x = if ror_first {
        x.rotate_right(16).rotate_left((key & 15) + s)
    } else {
        x.rotate_left((key & 15) + s).rotate_right(16)
    };
    f32::from_bits(!x)
}

pub fn heal(g: &Game, block: u64) -> Option<f32> {
    let n = u64::from(g.u32_at(block + 4)?);
    let arr = g.u64_at(block + 8)?;
    if n == 0 || n > 16 {
        return None;
    }
    let mut sum = 0.0f32;
    for i in 0..n {
        let e = arr + i * 0x44;
        let r = g.read::<0x44>(e)?;
        let w = |o: usize| u32::from_le_bytes(r[o..o + 4].try_into().unwrap());
        let a = health_value(w(0xc), w(0x10), 18, 3, false);
        let c = health_value(w(0x14), w(0x18), 17, 4, true);
        let d = health_value(w(0x1c), w(0x20), 17, 5, false);
        let cl = r[0x3f].rotate_left(1);
        let flag = ((r[0x3e] ^ cl).rotate_left(u32::from((cl & 3) + 1))) & 0x10 != 0;
        let max = if flag { a * d } else { (a * d).min(c) };
        if !(0.0..10_000.0).contains(&max) {
            return None;
        }
        let key = w(8).rotate_right(18);
        let enc = (!max.to_bits()).rotate_right(16).rotate_right((key & 15) + 2) ^ key;
        g.write(e + 4, &enc.to_le_bytes());
        sum += max;
    }
    let max = f32::from_le_bytes(g.read::<4>(block + 0x38)?);
    g.write(block + 0x40, &max.to_le_bytes());
    Some(sum)
}

pub fn forward(g: &Game, metres: f32, up: f32) -> String {
    let Some(b) = body(g) else { return "NO PLAYER YET".into() };
    let Some(p) = position(g, &b) else { return "Cannot read the player".into() };
    let Some(raw) = g.read::<12>(b.at + 0x60) else { return "Cannot read the heading".into() };
    let f = |i: usize| f32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap());
    let (fx, fy) = (f(0), f(1));
    let len = (fx * fx + fy * fy).sqrt().max(1e-3);
    teleport(g, [p[0] + fx / len * metres, p[1] + fy / len * metres, p[2] + up])
}
