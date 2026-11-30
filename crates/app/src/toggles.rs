use crate::*;
use mangrove_pad as pad;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

pub(crate) static FLY: AtomicBool = AtomicBool::new(false);

pub(crate) static GOD: AtomicBool = AtomicBool::new(false);

pub(crate) static SHIELD: AtomicBool = AtomicBool::new(false);

pub(crate) static FLY_NO_LIFT: AtomicBool = AtomicBool::new(false);

pub(crate) static FLY_KEYS: AtomicU32 = AtomicU32::new(0);

pub(crate) static FLY_LIFT_UP: AtomicU32 = AtomicU32::new(0);

pub(crate) fn fly_loop() {
    let mut speed: f32 = 12.0;
    loop {
        std::thread::sleep(Duration::from_millis(50));
        if !FLY.load(Ordering::Relaxed) {
            continue;
        }
        let Some(g) = find_game() else {
            FLY.store(false, Ordering::Relaxed);
            continue;
        };
        let Some(mut at) = body(&g).and_then(|b| position(&g, &b)) else {
            FLY.store(false, Ordering::Relaxed);
            continue;
        };
        log(&format!("fly on at {at:?}"));
        SHIELD.store(true, Ordering::Relaxed);
        let lift = !FLY_NO_LIFT.swap(false, Ordering::Relaxed);
        let lift_up = f32::from_bits(FLY_LIFT_UP.swap(0, Ordering::Relaxed));
        let on_foot = body(&g).is_some_and(|b| !b.vehicle);
        if on_foot {
            at[2] += if lift_up > 0.0 {
                lift_up
            } else if lift {
                2.0
            } else {
                0.0
            };
            if let Some(b) = body(&g) {
                hover_start(&g, &b, at);
            }
        } else {
            std::thread::sleep(Duration::from_millis(300));
        }
        let ground = at[2];
        for attempt in 0..(if lift && !on_foot { 3 } else { 0 }) {
            if foreground_is_game() {
                key_event(0x57, true);
                std::thread::sleep(Duration::from_millis(300));
                key_event(0x57, false);
                std::thread::sleep(Duration::from_millis(80));
            }
            at = body(&g).and_then(|b| position(&g, &b)).unwrap_or(at);
            at[2] = ground + 6.0;
            for _ in 0..30 {
                if let Some(b) = body(&g) {
                    put_position(&g, &b, at);
                    set_fall_speed(&g, &b, None);
                }
                std::thread::sleep(Duration::from_millis(16));
            }
            let lifted = entity_of(&g).and_then(|e| g.read::<4>(e + 0x78)).map(f32::from_le_bytes);
            log(&format!("fly lift try {attempt}: entity z {lifted:?}, wanted {:.1}", at[2]));
            if lifted.is_some_and(|z| z > ground + 3.0) {
                break;
            }
        }
        let mut last = Instant::now();
        let mut was = 0u32;
        let mut moved = game::MOVED.load(Ordering::Relaxed);
        let mut nudged = Instant::now();
        while FLY.load(Ordering::Relaxed) && g.alive() {
            std::thread::sleep(Duration::from_millis(4));
            let dt = last.elapsed().as_secs_f32().min(0.05);
            last = Instant::now();
            let Some(b) = body(&g) else { continue };
            game::HOVERING.store(!b.vehicle, Ordering::Relaxed);
            if let Some(t) = game::take_fly_target() {
                at = t;
                log(&format!("fly: moved to {at:?}"));
            }
            let now_moved = game::MOVED.load(Ordering::Relaxed);
            if now_moved != moved {
                moved = now_moved;
                std::thread::sleep(Duration::from_millis(400));
                if let Some(b) = body(&g) {
                    at = position(&g, &b).unwrap_or(at);
                    if !b.vehicle {
                        hover_start(&g, &b, at);
                    }
                }
                last = Instant::now();
                continue;
            }
            let keys = FLY_KEYS.load(Ordering::Relaxed);
            let k = |n: u32| f32::from((keys >> n) & 1 == 1 && foreground_is_game());
            let pressed = keys & !was;
            was = keys;
            if pressed >> 0xb & 1 == 1 {
                speed = (speed * 1.5).min(300.0);
            }
            if pressed >> 0xd & 1 == 1 {
                speed = (speed / 1.5).max(2.0);
            }
            let (fwd, right) = camera(&g).unwrap_or(([0.0, 1.0, 0.0], [1.0, 0.0, 0.0]));
            let p = if foreground_is_game() { pad::latest().unwrap_or_default() } else { pad::Pad::default() };
            let dz = |v: f32| if v.abs() < 0.15 { 0.0 } else { v };
            let ahead = (k(8) - k(5).max(k(2)) + dz(p.ly)).clamp(-1.0, 1.0);
            let side = (k(6) - k(4) + dz(p.lx)).clamp(-1.0, 1.0);
            let up = (k(9).max(k(7)) - k(3).max(k(1)) + dz(p.r2) - dz(p.l2)).clamp(-1.0, 1.0);
            let fast = k(0) > 0.0 || p.buttons & pad::L3 != 0;
            let v = speed * if fast { 5.0 } else { 1.0 } * dt;
            for i in 0..3 {
                at[i] += (fwd[i] * ahead + right[i] * side) * v;
            }
            at[2] += up * v;
            if b.vehicle {
                game::release_matrix(&g);
                put_position(&g, &b, at);
                set_fall_speed(&g, &b, None);
            } else {
                game::hold_matrix(&g, b.at, &game::pos_bytes(at));
                game::pin_capsule(&g, &b, at);
                let off = position(&g, &b).map_or(0.0, |p| (0..3).map(|i| (p[i] - at[i]).abs()).sum::<f32>());
                if off > 0.25 && nudged.elapsed() > Duration::from_millis(100) {
                    put_position(&g, &b, at);
                    nudged = Instant::now();
                }
            }
        }
        game::HOVERING.store(false, Ordering::Relaxed);
        game::take_fly_target();
        game::block_ragdoll(&g, false);
        game::hold_air_task(&g, 0);
        game::release_matrix(&g);
        if body(&g).is_some_and(|b| !b.vehicle) {
            let placed = game::teleport_player(&g, at);
            log(&format!("fly off: placed at {at:?} {placed}"));
        }
        if game::PHYSICS_ASLEEP.load(Ordering::Relaxed) {
            let woke = game::set_player_physics(&g, true);
            log(&format!("fly: physics awake again {woke}"));
        }
        log("fly off");
        std::thread::sleep(Duration::from_secs(4));
        if !FLY.load(Ordering::Relaxed) {
            SHIELD.store(false, Ordering::Relaxed);
        }
    }
}

fn hover_start(g: &Game, b: &Body, at: [f32; 3]) {
    put_position(g, b, at);
    let held = game::hold_matrix(g, b.at, &game::pos_bytes(at));
    let blocked = game::block_ragdoll(g, true);
    game::pin_capsule(g, b, at);
    log(&format!("fly: hover at {at:?}, matrix held {held}, ragdoll blocked {blocked}"));
}

const XINPUT_UP: u32 = 0x0001;
const XINPUT_DOWN: u32 = 0x0002;
const XINPUT_OPEN: u32 = 0x0030;
const XINPUT_MENU: [(u32, u32); 8] = [
    (XINPUT_UP, 0x26),
    (XINPUT_DOWN, 0x28),
    (0x0004, 0x25),
    (0x0008, 0x27),
    (0x1000, 0x0D),
    (0x2000, 0x08),
    (0x0100, TAB_PREV),
    (0x0200, TAB_NEXT),
];

pub(crate) fn pad_loop() {
    let menu_flag = pad::Flag::new(r"Local\VTrainerMenu");
    let fly_flag = pad::Flag::new(r"Local\VTrainerFly");
    let mut was = 0u32;
    let mut held_since = Instant::now();
    let mut repeat_at = Instant::now();
    let mut xinput_was = 0u32;
    let mut xinput_held = Instant::now();
    let mut xinput_repeat = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(10));
        let front = foreground_is_game();
        menu_flag.set(front && OPEN.load(Ordering::Relaxed));
        fly_flag.set(FLY.load(Ordering::Relaxed));
        let xinput = keys::xinput_buttons();
        let xinput_pressed = xinput & !xinput_was;
        if xinput != xinput_was {
            xinput_held = Instant::now();
            xinput_repeat = Instant::now() + Duration::from_millis(400);
        }
        xinput_was = xinput;
        if xinput_pressed != 0 {
            keys::LAST_INPUT.store(keys::INPUT_XINPUT, Ordering::Relaxed);
        }
        if front {
            let push = |vk: u32| {
                if let Ok(mut q) = KEYS.lock() {
                    q.push_back(vk);
                }
            };
            if xinput & XINPUT_OPEN == XINPUT_OPEN && xinput_pressed & XINPUT_OPEN != 0 {
                push(VK_F4_);
            } else if OPEN.load(Ordering::Relaxed) {
                for (bit, vk) in XINPUT_MENU {
                    if xinput_pressed & bit != 0 {
                        push(vk);
                    }
                }
                if xinput & (XINPUT_UP | XINPUT_DOWN) != 0
                    && Instant::now() >= xinput_repeat
                    && xinput_held.elapsed() > Duration::from_millis(400)
                {
                    xinput_repeat = Instant::now() + Duration::from_millis(110);
                    push(if xinput & XINPUT_UP != 0 { 0x26 } else { 0x28 });
                }
            }
        }
        let Some(p) = pad::latest() else { continue };
        let now = p.buttons;
        let pressed = now & !was;
        if pressed != 0 {
            keys::LAST_INPUT.store(keys::INPUT_DUALSENSE, Ordering::Relaxed);
        }
        if now != was {
            held_since = Instant::now();
            repeat_at = Instant::now() + Duration::from_millis(400);
        }
        was = now;
        if !front {
            continue;
        }
        let push = |vk: u32| {
            if let Ok(mut q) = KEYS.lock() {
                q.push_back(vk);
            }
        };
        if pressed & pad::HOME != 0 {
            push(VK_F4_);
        }
        if pressed & pad::MIC != 0 {
            let on = !FLY.load(Ordering::Relaxed);
            FLY.store(on, Ordering::Relaxed);
        }
        if !OPEN.load(Ordering::Relaxed) {
            continue;
        }
        for (bit, vk) in [
            (pad::UP, 0x26),
            (pad::DOWN, 0x28),
            (pad::LEFT, 0x25),
            (pad::RIGHT, 0x27),
            (pad::CROSS, 0x0D),
            (pad::CIRCLE, 0x08),
            (pad::L1, TAB_PREV),
            (pad::R1, TAB_NEXT),
        ] {
            if pressed & bit != 0 {
                push(vk);
            }
        }
        if now & (pad::UP | pad::DOWN) != 0
            && Instant::now() >= repeat_at
            && held_since.elapsed() > Duration::from_millis(400)
        {
            repeat_at = Instant::now() + Duration::from_millis(110);
            push(if now & pad::UP != 0 { 0x26 } else { 0x28 });
        }
    }
}

pub(crate) fn hook_loop() {
    let mut player = 0u64;
    loop {
        std::thread::sleep(Duration::from_secs(2));
        let Some(g) = find_game() else { continue };
        if body(&g).is_none() {
            continue;
        }
        let now = entity_of(&g).unwrap_or(0);
        if now != player || hook::found_ago(&g).is_none_or(|t| t > Duration::from_secs(45)) {
            player = now;
            hook::prepare(&g);
            if let Some(real) = game::handle_of(&g, now) {
                if hook::ready(&g, false).is_some_and(|(_, h)| h != real) {
                    hook::set_player_handle(&g, real);
                }
            }
        }
    }
}

pub(crate) static NEVER_WANTED: AtomicBool = AtomicBool::new(false);

pub(crate) fn world_loop() {
    let (mut was, mut was_frozen) = (false, false);
    let mut ammo_checked = Instant::now();
    let mut ammo_was = false;
    let mut model_checked = Instant::now();
    let mut left_lucia = 0u64;
    let mut mandy_error = String::new();
    let mut player_marker = 0u32;
    loop {
        std::thread::sleep(Duration::from_millis(500));
        if let Some(g) = find_game() {
            game::follow_player(&g, &mut player_marker);
        }
        let on = NEVER_WANTED.load(Ordering::Relaxed);
        let frozen = FREEZE_TIME.load(Ordering::Relaxed);
        let repair = AUTO_REPAIR.load(Ordering::Relaxed);
        let ammo = INFINITE_AMMO.load(Ordering::Relaxed);
        let mandy = MANDY_REPLACES_LUCIA.load(Ordering::Relaxed);
        if !on && !was && !frozen && !was_frozen && !repair && !ammo && !ammo_was && !mandy {
            continue;
        }
        let Some(g) = find_game() else { continue };
        if mandy && model_checked.elapsed() > Duration::from_secs(3) && hook::found_ago(&g).is_some() {
            model_checked = Instant::now();
            let me = entity_of(&g);
            let is_lucia = me.and_then(|e| g.u64_at(e + 0x20)).and_then(|a| g.u64_at(a + game::MODEL_ID_OFFSET))
                == Some(LUCIA_MODEL);
            if let Some(me) = me.filter(|&e| is_lucia && e != left_lucia) {
                match game::become_character(&g, "MANDY") {
                    Ok(m) => {
                        left_lucia = me;
                        game::make_current_home(&g);
                        log(&format!("mandy replaces lucia: {m}"));
                    }
                    Err(e) if e != mandy_error => {
                        log(&format!("mandy replaces lucia: not yet ({e})"));
                        mandy_error = e;
                    }
                    Err(_) => {}
                }
            }
        }
        if ammo != ammo_was || (ammo && ammo_checked.elapsed() > Duration::from_secs(1)) {
            ammo_checked = Instant::now();
            let owner = entity_of(&g).unwrap_or(0);
            if !game::infinite_ammo(&g, owner, ammo) {
                log("infinite ammo: not set");
            }
            if ammo {
                game::top_up_gun(&g, owner);
            }
            ammo_was = ammo;
        }
        if repair && hook::found_ago(&g).is_some() {
            if let Some(b) = body(&g).filter(|b| b.vehicle) {
                let _ = game::repair_vehicle(&g, b.at);
            }
        }
        if frozen || was_frozen {
            game::pause_clock(&g, frozen);
            was_frozen = frozen;
        }
        if on || was {
            if hook::found_ago(&g).is_none() {
                continue;
            }
            game::never_wanted(&g, on);
            was = on;
        }
    }
}

pub(crate) static FREEZE_TIME: AtomicBool = AtomicBool::new(false);

pub(crate) static MANDY_REPLACES_LUCIA: AtomicBool = AtomicBool::new(false);

pub(crate) static CLOTHES_OFF: AtomicBool = AtomicBool::new(false);

pub(crate) static INFINITE_AMMO: AtomicBool = AtomicBool::new(false);

pub(crate) static SUPER_JUMP: AtomicBool = AtomicBool::new(false);

pub(crate) static JUMP_SHIELD: AtomicBool = AtomicBool::new(false);

pub(crate) const SUPER_JUMP_SPEED: f32 = 7.5;

pub(crate) static JUMP_TAKEOFF: AtomicU32 = AtomicU32::new(0);

const GRAVITY: f32 = 9.81;

const FASTEST_FALL: f32 = 11.0;

const HAND_BACK_BELOW: f32 = 0.5;

pub(crate) static MOON_GRAVITY: AtomicBool = AtomicBool::new(false);

const MOON: f32 = 1.62;

const MOON_HOP: f32 = 1.5;

fn ride_jump(g: &Game, push: [f32; 3], from_z: f32, gravity: f32, hand_back: bool) -> &'static str {
    let t0 = Instant::now();
    let mut still: Option<Instant> = None;
    loop {
        std::thread::sleep(Duration::from_millis(2));
        if FLY.load(Ordering::Relaxed) {
            return "noclip took over";
        }
        if t0.elapsed() > Duration::from_secs(30) {
            return "no landing in 30 s";
        }
        let fall = (push[2] - gravity * t0.elapsed().as_secs_f32()).max(-FASTEST_FALL);
        game::jump_boost_vector(g, [push[0], push[1], fall]);
        let Some(b) = body(g).filter(|b| !b.vehicle) else { return "lost the player" };
        let Some(vel) = game::capsule_velocity(g, &b) else { return "the capsule went away (ragdoll)" };
        if hand_back && position(g, &b).is_some_and(|p| p[2] < from_z - HAND_BACK_BELOW) {
            return "dropping below the take-off, a real fall from here";
        }
        if fall < -1.0 && vel[2] > -0.3 {
            return "landed";
        }
        if t0.elapsed() > Duration::from_millis(300) && vel[2].abs() < 0.3 && (fall - vel[2]).abs() > 0.8 {
            let since = *still.get_or_insert_with(Instant::now);
            if since.elapsed() > Duration::from_millis(120) {
                return "landed";
            }
        } else {
            still = None;
        }
    }
}

pub(crate) static SUPER_RUN: AtomicBool = AtomicBool::new(false);

const SUPER_RUN_SCALE: f32 = 2.2;

const SUPER_RUN_TOP: f32 = 22.0;

pub(crate) static FAST_SWIM: AtomicBool = AtomicBool::new(false);

const FAST_SWIM_SCALE: f32 = 2.5;

fn run_boost(g: &Game, running: &mut bool) {
    let state = game::motion_state(g);
    let scale = match state {
        Some(4 | 6) if SUPER_RUN.load(Ordering::Relaxed) => Some(SUPER_RUN_SCALE),
        Some(8) if FAST_SWIM.load(Ordering::Relaxed) => Some(FAST_SWIM_SCALE),
        _ => None,
    };
    let steady = body(g)
        .filter(|b| !b.vehicle)
        .and_then(|b| game::capsule_velocity(g, &b))
        .is_some_and(|v| (state == Some(8) || v[2].abs() < 0.6) && (v[0] * v[0] + v[1] * v[1]).sqrt() < SUPER_RUN_TOP);
    let want = scale.filter(|_| steady && !FLY.load(Ordering::Relaxed) && JUMP_TAKEOFF.load(Ordering::Relaxed) == 0);
    if let Some(s) = want {
        if let Some(c) = game::motion_component(g) {
            *running = game::run_scale(g, c, Some(s));
        }
    } else if *running {
        game::run_scale(g, 0, None);
        *running = false;
    }
}

pub(crate) fn jump_loop() {
    let mut grounded_since: Option<Instant> = None;
    let mut running = false;
    loop {
        std::thread::sleep(Duration::from_millis(5));
        if let Some(g) =
            find_game().filter(|_| SUPER_RUN.load(Ordering::Relaxed) || FAST_SWIM.load(Ordering::Relaxed) || running)
        {
            run_boost(&g, &mut running);
        }
        let jump_on = SUPER_JUMP.load(Ordering::Relaxed);
        let moon = MOON_GRAVITY.load(Ordering::Relaxed);
        if !(jump_on || moon) || FLY.load(Ordering::Relaxed) {
            grounded_since = None;
            continue;
        }
        let Some(g) = find_game() else { continue };
        let Some(b) = body(&g).filter(|b| !b.vehicle) else {
            grounded_since = None;
            continue;
        };
        let up = game::capsule_velocity(&g, &b).map_or(0.0, |v| v[2]);
        if up.abs() < 0.2 {
            grounded_since.get_or_insert_with(Instant::now);
            continue;
        }
        let was_grounded = grounded_since.take().is_some_and(|t| t.elapsed() > Duration::from_millis(100));
        if !(was_grounded && up > 0.3) {
            continue;
        }
        if running {
            game::run_scale(&g, 0, None);
            running = false;
        }
        let r = super_jump_now(&g);
        log(&format!("{}: {r}", if jump_on { "super jump" } else { "moon gravity" }));
        grounded_since = None;
    }
}

pub(crate) fn super_jump_now(g: &Game) -> String {
    let Some(b) = body(g).filter(|b| !b.vehicle) else { return "ON FOOT ONLY".into() };
    let Some(from) = position(g, &b) else { return "CANNOT READ THE PLAYER".into() };
    let Some(component) = game::motion_component(g) else { return "NO MOTION COMPONENT".into() };
    let now = game::capsule_velocity(g, &b).unwrap_or([0.0; 3]);
    let flat = (now[0] * now[0] + now[1] * now[1]).sqrt();
    let dir = if flat > 0.5 { [now[0] / flat, now[1] / flat] } else { game::heading(g, &b).unwrap_or([0.0, 0.0]) };
    let v = SUPER_JUMP_SPEED;
    let moon = MOON_GRAVITY.load(Ordering::Relaxed);
    let super_on = SUPER_JUMP.load(Ordering::Relaxed);
    let push = if super_on { [dir[0] * v, dir[1] * v, v] } else { [now[0], now[1], MOON_HOP] };
    let moon = moon && !super_on;
    JUMP_TAKEOFF.store(from[2].to_bits(), Ordering::Relaxed);
    JUMP_SHIELD.store(true, Ordering::Relaxed);
    let armed = game::jump_boost(g, component, push);
    let why = if armed {
        ride_jump(g, push, from[2], if moon { MOON } else { GRAVITY }, !moon)
    } else {
        "the boost did not go in"
    };
    let frames = game::jump_boost_off(g);
    let landed_at = Instant::now();
    while landed_at.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(20));
        let settled = body(g).and_then(|b| game::capsule_velocity(g, &b)).is_none_or(|v| v[2].abs() < 0.05);
        if settled && landed_at.elapsed() > Duration::from_millis(300) {
            break;
        }
    }
    JUMP_TAKEOFF.store(0, Ordering::Relaxed);
    JUMP_SHIELD.store(false, Ordering::Relaxed);
    let to = body(g).and_then(|b| position(g, &b)).unwrap_or([f32::NAN; 3]);
    let far = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2)).sqrt();
    format!(
        "from {from:?} take-off speed {now:?}, {why}, {} boosted frames, {far:.1} m ahead, z {:+.1}",
        frames.unwrap_or(0),
        to[2] - from[2]
    )
}

pub(crate) static AUTO_REPAIR: AtomicBool = AtomicBool::new(false);

pub(crate) static RAINBOW_PAINT: AtomicBool = AtomicBool::new(false);

const FALL_STEP: Duration = Duration::from_millis(10);

pub(crate) fn fall_guard_loop() {
    loop {
        std::thread::sleep(FALL_STEP);
        if !GOD.load(Ordering::Relaxed) && !SUPER_JUMP.load(Ordering::Relaxed) {
            continue;
        }
        if let Some(g) = find_game() {
            if GOD.load(Ordering::Relaxed) {
                game::hold_fall_start(&g);
            } else {
                let takeoff = JUMP_TAKEOFF.load(Ordering::Relaxed);
                if takeoff != 0 {
                    game::hold_fall_start_at(&g, f32::from_bits(takeoff));
                }
            }
            if GOD.load(Ordering::Relaxed) {
                if let Some(state) = game::hold_alive(&g) {
                    log(&format!(
                        "god mode: the game marked the player dying or dead (state {state}), set back to alive"
                    ));
                }
            }
        }
    }
}

pub(crate) static HORN_BOOST: AtomicBool = AtomicBool::new(false);

pub(crate) static RAM_LAUNCH: AtomicBool = AtomicBool::new(false);

pub(crate) static INFINITE_FUEL: AtomicBool = AtomicBool::new(false);

const FUEL_STEP: Duration = Duration::from_millis(500);

pub(crate) fn fuel_loop() {
    loop {
        std::thread::sleep(FUEL_STEP);
        if !INFINITE_FUEL.load(Ordering::Relaxed) {
            continue;
        }
        let Some(g) = find_game() else { continue };
        if let Some(b) = body(&g).filter(|b| b.vehicle) {
            game::fill_fuel(&g, b.at);
        }
    }
}

const RAM_STEP: Duration = Duration::from_millis(30);

const RAM_REACH: f32 = 4.0;

const RAM_FROM: f32 = 5.0;

const RAM_PUSH: f32 = 30.0;

const RAM_LIFT: f32 = 12.0;

const RAM_AGAIN: Duration = Duration::from_millis(1500);

pub(crate) fn ram_launch_loop() {
    let mut recent: Vec<(u64, Instant)> = Vec::new();
    loop {
        std::thread::sleep(RAM_STEP);
        if !RAM_LAUNCH.load(Ordering::Relaxed) {
            continue;
        }
        let Some(g) = find_game() else { continue };
        let Some(b) = body(&g).filter(|b| b.vehicle) else {
            continue;
        };
        let (Some(inst), Some(me)) = (game::physics_instance(&g, b.at), position(&g, &b)) else {
            continue;
        };
        let Some(raw) = g.read::<12>(inst + game::INSTANCE_VELOCITY) else {
            continue;
        };
        let c = |i: usize| f32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap());
        if c(0).hypot(c(1)) < RAM_FROM {
            continue;
        }
        recent.retain(|(_, t)| t.elapsed() < RAM_AGAIN);
        let me_ped = entity_of(&g).and_then(|e| g.u64_at(e + 0x38)).unwrap_or(0);
        let mut nodes: Vec<u64> =
            game::vehicles(&g).into_iter().filter_map(|(rec, _, _)| g.u64_at(rec + 0x38)).collect();
        nodes.extend(game::pool_peds(&g).into_iter().filter_map(|(e, _, _)| g.u64_at(e + 0x38)));
        for node in nodes {
            if node == 0 || node == b.at || node == me_ped || recent.iter().any(|(n, _)| *n == node) {
                continue;
            }
            let Some(p) = position(&g, &Body { at: node, vehicle: false }) else {
                continue;
            };
            let (dx, dy, dz) = (p[0] - me[0], p[1] - me[1], p[2] - me[2]);
            let d = dx.hypot(dy);
            if d > RAM_REACH || dz.abs() > 3.0 || d < 0.01 {
                continue;
            }
            if game::hold_velocity(
                &g,
                node,
                [dx / d * RAM_PUSH, dy / d * RAM_PUSH, RAM_LIFT],
                Duration::from_millis(60),
            )
            .is_ok()
            {
                log(&format!("hits launch targets: launched 0x{node:x} at {d:.1} m"));
                recent.push((node, Instant::now()));
            }
        }
    }
}

const HORN_STEP: Duration = Duration::from_millis(50);

const HORN_GAIN: f32 = 1.5;

const HORN_TOP: f32 = 80.0;

pub(crate) fn horn_boost_loop() {
    loop {
        std::thread::sleep(HORN_STEP);
        if !HORN_BOOST.load(Ordering::Relaxed) || !keys::horn_held() {
            continue;
        }
        let Some(g) = find_game() else { continue };
        let Some(b) = body(&g).filter(|b| b.vehicle) else {
            continue;
        };
        let (Some(f), Some(inst)) = (game::instance_forward(&g, b.at), game::physics_instance(&g, b.at)) else {
            continue;
        };
        let Some(raw) = g.read::<12>(inst + game::INSTANCE_VELOCITY) else {
            continue;
        };
        let c = |i: usize| f32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap());
        let now = c(0) * f[0] + c(1) * f[1] + c(2) * f[2];
        let speed = (now.max(0.0) + HORN_GAIN).min(HORN_TOP);
        let v = [f[0] * speed, f[1] * speed, c(2).max(f[2] * speed)];
        let _ = game::hold_velocity(&g, b.at, v, Duration::ZERO);
    }
}

const RAINBOW_STEP: Duration = Duration::from_millis(150);

pub(crate) fn rainbow_loop() {
    let colours: Vec<u32> = mangrove_catalog::paint::PRIMARY
        .iter()
        .filter(|c| {
            c.name.split(' ').count() <= 2
                && !c.name.starts_with("DARK")
                && !["BLACK", "GREY", "SILVER", "WHITE", "BROWN", "OLIVE"].iter().any(|n| c.name.starts_with(n))
        })
        .map(|c| c.item)
        .collect();
    let mut next = 0usize;
    let mut failed = 0u32;
    loop {
        std::thread::sleep(RAINBOW_STEP);
        if !RAINBOW_PAINT.load(Ordering::Relaxed) || colours.is_empty() {
            failed = 0;
            continue;
        }
        let Some(g) = find_game() else { continue };
        let Some(b) = body(&g).filter(|b| b.vehicle) else {
            continue;
        };
        match game::add_vehicle_item(&g, b.at, colours[next % colours.len()]) {
            Ok(()) => {
                next += 1;
                failed = 0;
            }
            Err(e) => {
                failed += 1;
                if failed == 20 {
                    log(&format!("rainbow paint: {e}"));
                }
            }
        }
    }
}

pub(crate) fn god_loop() {
    let mut set: Option<(u32, u64)> = None;
    let mut guarded: Option<u32> = None;
    let mut protected: Option<(u32, u64)> = None;
    loop {
        std::thread::sleep(Duration::from_millis(250));
        if let Some(g) = find_game() {
            if guarded != Some(g.pid) && game::guard_entity_pairs(&g) {
                guarded = Some(g.pid);
            }
            let ped =
                if GOD.load(Ordering::Relaxed) { g.u64_at(g.base + game::PLAYER_PED_RVA).unwrap_or(0) } else { 0 };
            if protected != Some((g.pid, ped)) && game::guard_death(&g, ped) {
                protected = Some((g.pid, ped));
            }
        }
        let on = GOD.load(Ordering::Relaxed) || SHIELD.load(Ordering::Relaxed) || JUMP_SHIELD.load(Ordering::Relaxed);
        let Some(g) = find_game() else {
            set = None;
            continue;
        };
        let want = if on { health_block(&g).unwrap_or(0) } else { 0 };
        if set == Some((g.pid, want)) {
            continue;
        }
        if game::god_block(&g, want) {
            let healed = if want != 0 { heal(&g, want) } else { None };
            log(&format!("god mode: pid {} block 0x{want:x} healed {healed:?}", g.pid));
            set = Some((g.pid, want));
        }
    }
}
