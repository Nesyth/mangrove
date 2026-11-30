use crate::*;

pub const HANDLE_GROUPS_RVA: u64 = 0x744_5e40;

pub const HANDLE_TABLE_RVA: u64 = 0x744_5e48;

const HANDLE_GROUP_SIZE: u64 = 0x190;

const HANDLE_SLOT_SIZE: usize = 0x18;

const HANDLE_TARGET: u64 = 0x18;

#[derive(Clone)]
pub struct Ped {
    pub entity: u64,
    pub handle: (u64, u64),
    pub position: [f32; 3],
    pub model: u64,
    pub distance: f32,
    pub kind: &'static str,
}

pub fn entity_position(g: &Game, entity: u64) -> Option<[f32; 3]> {
    let node = g.u64_at(entity + 0x38).filter(|&n| n != 0)?;
    position(g, &Body { at: node, vehicle: false })
}

fn handles(g: &Game) -> Vec<((u64, u64), u64)> {
    let mut out = Vec::new();
    let Some(groups) = g.u32_at(g.base + HANDLE_GROUPS_RVA).filter(|&n| n > 0 && n <= 65536) else { return out };
    let Some(table) = g.u64_at(g.base + HANDLE_TABLE_RVA).filter(|&t| t != 0) else { return out };
    let Some(raw) = g.read_vec(table, (u64::from(groups) * HANDLE_GROUP_SIZE) as usize) else { return out };
    for group in raw.as_chunks::<{ HANDLE_GROUP_SIZE as usize }>().0 {
        for slot in 0..16 {
            if group[slot] & 0x80 != 0 {
                continue;
            }
            let o = 0x10 + slot * HANDLE_SLOT_SIZE;
            let q = |k: usize| u64::from_le_bytes(group[o + k..o + k + 8].try_into().unwrap());
            let wrapper = q(16);
            if wrapper == 0 {
                continue;
            }
            if let Some(entity) = g.u64_at(wrapper + HANDLE_TARGET).filter(|&e| e != 0) {
                out.push(((q(0), q(8)), entity));
            }
        }
    }
    out
}

pub fn handle_of(g: &Game, entity: u64) -> Option<(u64, u64)> {
    handles(g).into_iter().find(|(_, e)| *e == entity).map(|(h, _)| h)
}

pub fn bring_ped(g: &Game, entity: u64) -> Result<String, String> {
    let me = entity_of(g).ok_or("NO PLAYER YET")?;
    let here = entity_position(g, me).ok_or("CANNOT READ THE PLAYER")?;
    let dir = camera(g).map(|(f, _)| [f[0], f[1]]).unwrap_or([0.0, 1.0]);
    let len = dir[0].hypot(dir[1]).max(1e-3);
    let (dx, dy) = (dir[0] / len, dir[1] / len);
    let in_vehicle = body(g).is_some_and(|b| b.vehicle);
    let to = if in_vehicle {
        [here[0] - dy * 3.5, here[1] + dx * 3.5, here[2] + 0.3]
    } else {
        [here[0] + dx * 2.5, here[1] + dy * 2.5, here[2] + 0.3]
    };
    let node = g.u64_at(entity + 0x38).filter(|&n| n != 0).ok_or("THAT PED HAS NO BODY")?;
    let body = Body { at: node, vehicle: false };
    for _ in 0..30 {
        if !put_position(g, &body, to) {
            return Err("CANNOT MOVE THAT PED".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    Ok("PED BROUGHT TO YOU".into())
}

pub fn nearby_peds(g: &Game, radius: f32) -> Vec<Ped> {
    let Some(me) = entity_of(g) else { return Vec::new() };
    let Some(here) = entity_position(g, me) else { return Vec::new() };
    let known: std::collections::HashMap<u64, (u64, u64)> = handles(g).into_iter().map(|(h, e)| (e, h)).collect();
    let mut out: Vec<Ped> = pool_peds(g)
        .into_iter()
        .filter(|&(e, _, _)| e != me)
        .filter_map(|(entity, _, model)| {
            let position = entity_position(g, entity)?;
            let d =
                ((position[0] - here[0]).powi(2) + (position[1] - here[1]).powi(2) + (position[2] - here[2]).powi(2))
                    .sqrt();
            let handle = known.get(&entity).copied().unwrap_or((0, 0));
            (d <= radius).then(|| Ped { entity, handle, position, model, distance: d, kind: ped_kind(g, entity) })
        })
        .collect();
    out.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    out
}

const SIGHT_SLACK: f32 = 1.2;

const SIGHT_SPREAD: f32 = 0.04;

pub fn ped_in_sight(g: &Game, radius: f32) -> Option<Ped> {
    let (fwd, _) = camera(g)?;
    let me = entity_of(g)?;
    let mine = entity_position(g, me)?;
    let far = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    let eye = camera_position(g).filter(|c| far(*c, mine) < 30.0).unwrap_or(mine);
    nearby_peds(g, radius)
        .into_iter()
        .filter_map(|p| {
            let d = [p.position[0] - eye[0], p.position[1] - eye[1], p.position[2] - eye[2]];
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if len < 1.0 {
                return None;
            }
            let along = (d[0] * fwd[0] + d[1] * fwd[1] + d[2] * fwd[2]) / len;
            let off = len * (1.0 - along * along).max(0.0).sqrt();
            (along > 0.0 && off < SIGHT_SLACK + len * SIGHT_SPREAD).then_some((off / len, p))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p)| p)
}

pub const SET_HEALTH: u64 = 0x186_a850;

pub fn ped_health(g: &Game, entity: u64) -> Option<(u64, f32, f32)> {
    let block = health_block_of(g, entity)?;
    let max = f32::from_le_bytes(g.read::<4>(block + 0x38)?);
    let now = f32::from_le_bytes(g.read::<4>(block + 0x40)?);
    (max.is_finite() && now.is_finite() && max > 0.0 && max < 100_000.0).then_some((block, now, max))
}

pub fn kill_ped(g: &Game, entity: u64) -> Result<String, String> {
    if Some(entity) == entity_of(g) {
        return Err("THAT IS YOU".into());
    }
    if !pool_peds(g).into_iter().any(|(e, _, _)| e == entity) {
        return Err("THAT PED IS GONE".into());
    }
    let (block, now, _) = ped_health(g, entity).ok_or("NO HEALTH FOUND FOR THAT PED")?;
    if now <= 0.0 {
        return Ok("ALREADY DOWN".into());
    }
    call_plain(g, SET_HEALTH, &[block, u64::from(0.0f32.to_bits()), 0]).ok_or("GAME PAUSED OR BUSY, TRY AGAIN")?;
    let after = ped_health(g, entity).map_or(0.0, |h| h.1);
    log(&format!("kill: ped 0x{entity:x} block 0x{block:x} health {now} -> {after}"));
    Ok(if after <= 0.0 { "DOWN".into() } else { format!("HEALTH {now:.0} -> {after:.0}") })
}
