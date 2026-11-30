use crate::Game;
use crate::*;
use std::time::Duration;

pub const SET_ENTITY_COORDS: u64 = 0x3c1_36d0;

pub const PLAYER_PED_RVA: u64 = 0xab5_6e38;

pub const SET_WANTED: u64 = 0x236_7480;

pub const SET_MAX_WANTED_POINTS: u64 = 0x599_c200;

pub fn never_wanted(g: &Game, on: bool) -> bool {
    let cap = g.u32_at(g.base + 0xa02_06c8).map(|c| c as i32);
    if on {
        if cap != Some(0) {
            call_plain(g, SET_MAX_WANTED_POINTS, &[0]);
        }
        if wanted_level(g).is_some_and(|l| l > 0) {
            return set_wanted(g, 0).is_ok();
        }
        true
    } else {
        call_plain(g, SET_MAX_WANTED_POINTS, &[0xffff_ffff]).is_some()
    }
}

pub const WEATHER_TRANSITION: u64 = 0x3e9_2010;

pub const WEATHERS: [(&str, u32); 12] = [
    ("SUNNY", 0x614a_1f91),
    ("HIGH PRESSURE", 0xf5a8_7b65),
    ("CLOUDS", 0x30fd_af5c),
    ("OVERCAST", 0xbb89_8d2d),
    ("MISTY", 0x5974_e8e5),
    ("FOG", 0xd61b_de01),
    ("DRIZZLE", 0x995c_7f44),
    ("SHOWER", 0xe726_79d5),
    ("RAIN", 0x54a6_9840),
    ("THUNDER", 0xb677_829f),
    ("THUNDERSTORM", 0x7c1c_4a13),
    ("HURRICANE", 0x320d_0951),
];

pub fn set_weather(g: &Game, hash: u32) -> bool {
    call_native(g, WEATHER_TRANSITION, &[u64::from(hash), u64::from(hash), u64::from(1.0f32.to_bits()), 1], 0).is_some()
}

pub const SET_TIME_OF_DAY: u64 = 0x3cc_d7e0;

pub const CLOCK_RVA: u64 = 0xab5_cdc0;

pub const CLOCK_PAUSED_RVA: u64 = 0x7f0_28ea;

pub fn set_time_of_day(g: &Game, hours: u32, minutes: u32) -> bool {
    call_native(g, SET_TIME_OF_DAY, &[u64::from(hours % 24), u64::from(minutes % 60), 0], 0).is_some()
}

pub fn time_of_day(g: &Game) -> Option<(u32, u32)> {
    Some((g.u32_at(g.base + CLOCK_RVA + 0x10)?, g.u32_at(g.base + CLOCK_RVA + 0x14)?))
}

pub fn pause_clock(g: &Game, on: bool) -> bool {
    g.write(g.base + CLOCK_PAUSED_RVA, &[u8::from(on)])
}

pub fn set_wanted(g: &Game, level: u32) -> Result<(), String> {
    let ped = g.u64_at(g.base + PLAYER_PED_RVA).filter(|&p| p != 0).ok_or("no player")?;
    if level >= 6 {
        call_plain(g, SET_MAX_WANTED_POINTS, &[30_000]).ok_or("the game did not take the max")?;
    }
    let now = wanted_level(g).unwrap_or(0);
    let lower = u64::from(level < now);
    if level == 0 && now > 0 {
        if let Some(info) = wanted_info(g) {
            g.write(info + 0x5f28, &0u32.to_le_bytes());
            call_plain(g, WANTED_RECOMPUTE, &[info, WANTED_REASON_ESCAPED]);
        }
    }
    call_plain(g, SET_WANTED, &[ped, u64::from(level), lower, 1, 1]).ok_or("the game did not take it")?;
    if level == 0 {
        clear_wanted_display(g, ped);
    }
    Ok(())
}

const HEAT_POINTS: [u64; 3] = [0x15b8, 0x1738, 0x6118];

fn clear_wanted_display(g: &Game, ped: u64) {
    if let Some(info) = wanted_info(g) {
        for at in HEAT_POINTS {
            g.write(info + at, &0u32.to_le_bytes());
        }
    }
    let id = g.u32_at(ped + 0x9c).unwrap_or(0);
    if let Some(comp) = call_plain(g, WANTED_COMPONENT, &[u64::from(id), 0, 0]).filter(|&c| c > 0x10000) {
        g.write(comp + 0xb224, &0u32.to_le_bytes());
        g.write(comp + 0xb1f0, &0u32.to_le_bytes());
    }
}

pub const EFFECT_HEALTH_ARMOR: u64 = 0x301_19e0;

pub const WANTED_COMPONENT: u64 = 0xe4_f330;

pub const WANTED_RECOMPUTE: u64 = 0x9b_1440;

pub const WANTED_REASON_ESCAPED: u64 = 5;

pub const SET_TIME_SCALE: u64 = 0x3e9_1720;

pub fn set_time_scale(g: &Game, scale: f32) -> bool {
    call_native(g, SET_TIME_SCALE, &[u64::from(scale.clamp(0.0, 1.0).to_bits())], 0).is_some()
}

pub fn wanted_level(g: &Game) -> Option<u32> {
    g.u32_at(wanted_info(g)? + 0x5f2c)
}

fn wanted_info(g: &Game) -> Option<u64> {
    let ped = g.u64_at(g.base + PLAYER_PED_RVA).filter(|&p| p != 0)?;
    let id = g.u32_at(ped + 0x9c)?;
    if id & 0x3e_0000 != 0x6_0000 {
        return None;
    }
    let stride = u64::from(g.u32_at(g.base + 0xabb_eecc)?);
    let map = g.u64_at(g.base + 0xabb_eed8)?;
    let idx = u64::from(id & 0x1ffff) * stride + 0x4a;
    let slot = u64::from(u16::from_le_bytes(g.read::<2>(map + idx * 2)?));
    if slot == 0xffff {
        return None;
    }
    let cols = g.u64_at(g.base + 0xabb_eee8)?;
    Some(g.u64_at(cols + 0x4a0)? + slot * g.u64_at(cols + 0x4a8)?)
}

pub const SET_PHYSICS_ACTIVE: u64 = 0x3c1_38e0;

pub static PHYSICS_ASLEEP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_player_physics(g: &Game, on: bool) -> bool {
    let _lock = HookLock::take();
    let Some((data, (lo, hi))) = ready(g, false) else { return false };
    let args = [lo, hi, u64::from(on), 0, 0, 0, 0, 0];
    let ok = request(g, data, g.base + SET_PHYSICS_ACTIVE, false, &args, 0).is_some();
    if ok {
        PHYSICS_ASLEEP.store(!on, std::sync::atomic::Ordering::Relaxed);
    }
    ok
}

pub fn teleport_vehicle(g: &Game, node: u64, to: [f32; 3]) -> bool {
    let _lock = HookLock::take();
    let Some((data, _)) = ready(g, false) else { return false };
    let Ok((_, v0, v1)) = vehicle_handle(g, data, node) else { return false };
    let args = [v0, v1, pack(to[0], to[1]), pack(to[2], to[0]), 0, 0, 0, 0];
    if request(g, data, g.base + SET_ENTITY_COORDS, false, &args, 0).is_none() {
        return false;
    }
    std::thread::sleep(Duration::from_millis(150));
    crate::body(g)
        .filter(|b| b.vehicle)
        .and_then(|b| crate::position(g, &b))
        .is_some_and(|p| (p[0] - to[0]).abs() < 3.0 && (p[1] - to[1]).abs() < 3.0 && (p[2] - to[2]).abs() < 6.0)
}

pub fn teleport_player(g: &Game, to: [f32; 3]) -> bool {
    let _lock = HookLock::take();
    for fresh in [false, true] {
        let Some((data, (lo, hi))) = ready(g, fresh) else { return false };
        let args = [lo, hi, pack(to[0], to[1]), pack(to[2], to[0]), 0, 0, 0, 0];
        if request(g, data, g.base + SET_ENTITY_COORDS, false, &args, 0).is_none() {
            return false;
        }
        std::thread::sleep(Duration::from_millis(150));
        if crate::body(g)
            .and_then(|b| crate::position(g, &b))
            .is_some_and(|p| (p[0] - to[0]).abs() < 3.0 && (p[1] - to[1]).abs() < 3.0)
        {
            return true;
        }
    }
    false
}
