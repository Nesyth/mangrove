use crate::*;

use mangrove_catalog::vehicles;
use std::time::{Duration, Instant};

pub fn spawn(g: &Game, m: &vehicles::Model) -> String {
    spawn_with(g, m, true)
}

pub fn spawn_with(g: &Game, m: &vehicles::Model, lift: bool) -> String {
    let Some(b) = body(g) else { return "NO PLAYER YET".into() };
    let Some(p) = position(g, &b) else { return "Cannot read the player".into() };
    let velocity = matches!(m.kind, vehicles::PLANE | vehicles::HELI).then_some([0.0, 0.0, 0.0]);
    let ready = model_ready(g, m.id);
    log(&format!("spawn {}: model in memory {ready:?}", m.name));
    if ready.is_none() {
        return format!("{}: GAME PAUSED OR BUSY, TRY AGAIN", m.name);
    }
    let r = spawn_engine(g, (m.id, m.hash), p, velocity, Duration::ZERO);
    match r {
        Ok(()) if lift && matches!(m.kind, vehicles::PLANE | vehicles::HELI) => lift_aircraft(g, m),
        Ok(()) => format!("{}, LET'S GO", m.name),
        Err(e) => format!("{}: {e}", m.name),
    }
}

pub fn lift_aircraft(g: &Game, m: &vehicles::Model) -> String {
    let t = Instant::now();
    let seated = loop {
        if let Some(b) = body(g).filter(|b| b.vehicle) {
            break Some(b);
        }
        if t.elapsed() > Duration::from_secs(3) {
            break None;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let Some(b) = seated else { return format!("{} ON THE GROUND (NOT SEATED IN TIME TO LIFT)", m.name) };
    let Some(p) = position(g, &b) else { return format!("{} ON THE GROUND", m.name) };
    if m.kind == vehicles::HELI {
        heli_blades_full(g, b.at);
        teleport(g, [p[0], p[1], p[2] + HELI_LIFT]);
        let spinning = heli_blades_full(g, b.at);
        log(&format!("lift {}: +{HELI_LIFT} m, blades full: {spinning}", m.name));
        return format!("{} IN THE AIR, LET'S GO", m.name);
    }
    teleport(g, [p[0], p[1], p[2] + PLANE_LIFT]);
    launch_when_awake(b.at, PLANE_START_SPEED, PLANE_START_HOLD);
    format!("{} IN THE AIR, LET'S GO", m.name)
}

fn node_heading(g: &Game, node: u64) -> Option<[f32; 3]> {
    let raw = g.read::<12>(node + 0x60)?;
    let f = |i: usize| f32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap());
    let v = [f(0), f(1), f(2)];
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (0.5..2.0).contains(&len).then(|| [v[0] / len, v[1] / len, v[2] / len])
}

const PLANE_WAIT: Duration = Duration::from_secs(30);

fn launch_when_awake(node: u64, speed: f32, hold: Duration) {
    std::thread::spawn(move || {
        let Some(g) = find_game() else { return };
        let t = Instant::now();
        while t.elapsed() < PLANE_WAIT {
            if physics_instance(&g, node).is_some() {
                if let Some(f) = instance_forward(&g, node) {
                    let r = hold_velocity(&g, node, [f[0] * speed, f[1] * speed, f[2] * speed], hold);
                    log(&format!(
                        "plane start speed {speed} m/s: {r:?}, {} ms after the lift",
                        t.elapsed().as_millis()
                    ));
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        log("plane start speed: the plane stayed held for 30 s");
    });
}

const PLANE_LIFT: f32 = 250.0;

const HELI_LIFT: f32 = 60.0;

const PLANE_START_SPEED: f32 = 75.0;

const PLANE_START_HOLD: Duration = Duration::from_millis(3000);

pub fn vehicle_speed(g: &Game, speed: f32) -> String {
    vehicle_speed_for(g, speed, Duration::from_millis(600))
}

pub fn vehicle_speed_for(g: &Game, speed: f32, hold: Duration) -> String {
    let Some(b) = body(g) else { return "NO PLAYER YET".into() };
    if !b.vehicle {
        return "GET IN A VEHICLE FIRST".into();
    }
    let Some(f) = instance_forward(g, b.at).or_else(|| node_heading(g, b.at)) else {
        return "Cannot read the vehicle's heading".into();
    };
    let v = [f[0] * speed, f[1] * speed, f[2] * speed];
    match vehicle_velocity(g, b.at, v, hold) {
        Ok(()) if speed > 0.0 => format!("BOOST {:.0} KM/H", speed * 3.6),
        Ok(()) => "STOPPED".into(),
        Err(e) => format!("Vehicle: {}", e.to_lowercase()),
    }
}
