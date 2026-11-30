use crate::{log, Game};

pub const PAIR_GUARD_RVA: u64 = 0x4bb_21e9;

pub const PAIR_GUARD_ORIG: [u8; 14] =
    [0x41, 0x80, 0xbf, 0x56, 0x01, 0x00, 0x00, 0x03, 0x0f, 0x85, 0xb4, 0x01, 0x00, 0x00];

const PAIR_NEXT_RVA: u64 = 0x4bb_21f7;

const PAIR_OTHER_RVA: u64 = 0x4bb_23ab;

const PAIR_EXIT_RVA: u64 = 0x4bb_2561;

const PAIR_CHECKS: [u8; 20] = [
    0x4d, 0x85, 0xff, 0x74, 0x2b, 0x4d, 0x85, 0xf6, 0x74, 0x26, 0x41, 0x80, 0xbf, 0x56, 0x01, 0x00, 0x00, 0x03, 0x75,
    0x0e,
];

fn far_jump(to: u64) -> [u8; 14] {
    let mut b = [0u8; 14];
    b[0] = 0xff;
    b[1] = 0x25;
    b[6..].copy_from_slice(&to.to_le_bytes());
    b
}

pub const DEATH_GUARD_RVA: u64 = 0x138_dae0;

pub const DEATH_GUARD_ORIG: [u8; 9] = [0x41, 0x89, 0xd0, 0x8b, 0x91, 0xa8, 0x00, 0x00, 0x00];

const DEATH_GUARD_BACK_RVA: u64 = 0x138_dae9;

const DEATH_CHECKS: [u8; 32] = [
    0x83, 0xfa, 0x05, 0x72, 0x1b, 0x83, 0xfa, 0x06, 0x77, 0x16, 0x48, 0x8b, 0x81, 0x20, 0x0d, 0x00, 0x00, 0x48, 0x85,
    0xc0, 0x74, 0x0a, 0x48, 0x3b, 0x05, 0xdb, 0xff, 0xff, 0xff, 0x75, 0x01, 0xc3,
];

pub fn guard_death(g: &Game, ped: u64) -> bool {
    let at = g.base + DEATH_GUARD_RVA;
    let Some(cur) = g.read::<9>(at) else { return false };
    let cave = if cur[0] == 0xe9 {
        let rel = i32::from_le_bytes(cur[1..5].try_into().unwrap()) as i64;
        (at as i64 + 5 + rel) as u64 - 8
    } else if cur == DEATH_GUARD_ORIG {
        let Some(cave) = g.alloc_code_below_image(0x10_0000, 0x1000) else {
            log("death guard: no memory near the image");
            return false;
        };
        if at.abs_diff(cave) > 0x7fff_0000 {
            log("death guard: no memory near the image");
            return false;
        }
        let mut code = vec![0u8; 8];
        code.extend(DEATH_CHECKS);
        code.extend(DEATH_GUARD_ORIG);
        code.extend(far_jump(g.base + DEATH_GUARD_BACK_RVA));
        if !g.write(cave, &code) {
            return false;
        }
        let mut jmp = [0x90u8; 9];
        jmp[0] = 0xe9;
        jmp[1..5].copy_from_slice(&((cave as i64 + 8 - (at as i64 + 5)) as i32).to_le_bytes());
        let ok = g.patch_code(at, &jmp);
        log(&format!("death guard: {} at 0x{cave:x}", if ok { "in" } else { "NOT in" }));
        if !ok {
            return false;
        }
        cave
    } else {
        log(&format!("death guard: unexpected bytes {cur:02x?}"));
        return false;
    };
    g.write(cave, &ped.to_le_bytes())
}

pub const MATRIX_HOLD_RVA: u64 = 0xdb_8cc0;

pub const MATRIX_HOLD_ORIG: [u8; 6] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55];

fn rel32(next: u64, to: u64) -> [u8; 4] {
    ((to as i64 - next as i64) as i32).to_le_bytes()
}

fn matrix_hold_code(cave: u64, func: u64) -> Vec<u8> {
    let c = cave + 0x40;
    let mut code = vec![0x48, 0x3b, 0x0d];
    code.extend(rel32(c + 7, cave));
    let ours = c + 9 + 6 + 14;
    code.extend([0x74, (ours - (c + 9)) as u8]);
    let tramp = c + code.len() as u64;
    code.extend(MATRIX_HOLD_ORIG);
    code.extend(far_jump(func + 6));
    code.push(0x51);
    code.extend([0x48, 0x83, 0xec, 0x20]);
    code.push(0xe8);
    code.extend(rel32(c + code.len() as u64 + 4, tramp));
    code.extend([0x48, 0x83, 0xc4, 0x20]);
    code.push(0x59);
    code.extend([0x0f, 0x10, 0x05]);
    code.extend(rel32(c + code.len() as u64 + 4, cave + 0x10));
    code.extend([0x0f, 0x11, 0x81, 0x80, 0x00, 0x00, 0x00]);
    code.push(0xc3);
    code
}

fn matrix_hold_cave(g: &Game, install: bool) -> Option<u64> {
    let at = g.base + MATRIX_HOLD_RVA;
    let cur = g.read::<6>(at)?;
    if cur[0] == 0xe9 {
        let rel = i32::from_le_bytes(cur[1..5].try_into().unwrap()) as i64;
        return Some((at as i64 + 5 + rel) as u64 - 0x40);
    }
    if !install {
        return None;
    }
    if cur != MATRIX_HOLD_ORIG {
        log(&format!("matrix hold: unexpected bytes {cur:02x?}"));
        return None;
    }
    let cave = g.alloc_code_below_image(0x10_0000, 0x1000)?;
    if at.abs_diff(cave) > 0x7fff_0000 {
        log("matrix hold: no memory near the image");
        return None;
    }
    if !g.write(cave, &[0u8; 0x40]) || !g.write(cave + 0x40, &matrix_hold_code(cave, at)) {
        return None;
    }
    let mut jmp = [0x90u8; 6];
    jmp[0] = 0xe9;
    jmp[1..5].copy_from_slice(&rel32(at + 5, cave + 0x40));
    let ok = g.patch_code(at, &jmp);
    log(&format!("matrix hold: {} at 0x{cave:x}", if ok { "in" } else { "NOT in" }));
    ok.then_some(cave)
}

pub const MATRIX_HOLD2_RVA: u64 = 0x53e_8d30;

fn matrix_hold2_code(cave: u64, func: u64) -> Vec<u8> {
    let c = cave + 0x100;
    let mut code = vec![0x48, 0x8b, 0x41, 0x08, 0x48, 0x3b, 0x05];
    code.extend(rel32(c + 11, cave));
    let ours = c + 13 + 6 + 14;
    code.extend([0x74, (ours - (c + 13)) as u8]);
    let tramp = c + code.len() as u64;
    code.extend(MATRIX_HOLD_ORIG);
    code.extend(far_jump(func + 6));
    code.push(0x51);
    code.extend([0x48, 0x83, 0xec, 0x20]);
    code.push(0xe8);
    code.extend(rel32(c + code.len() as u64 + 4, tramp));
    code.extend([0x48, 0x83, 0xc4, 0x20]);
    code.push(0x59);
    code.extend([0x48, 0x8b, 0x49, 0x08]);
    code.extend([0x0f, 0x10, 0x05]);
    code.extend(rel32(c + code.len() as u64 + 4, cave + 0x10));
    code.extend([0x0f, 0x11, 0x81, 0x80, 0x00, 0x00, 0x00]);
    code.push(0xc3);
    code
}

fn matrix_hold2(g: &Game, cave: u64) -> bool {
    let at = g.base + MATRIX_HOLD2_RVA;
    let Some(cur) = g.read::<6>(at) else { return false };
    if cur[0] == 0xe9 {
        return true;
    }
    if cur != MATRIX_HOLD_ORIG {
        log(&format!("matrix hold 2: unexpected bytes {cur:02x?}"));
        return false;
    }
    if at.abs_diff(cave) > 0x7fff_0000 || !g.write(cave + 0x100, &matrix_hold2_code(cave, at)) {
        return false;
    }
    let mut jmp = [0x90u8; 6];
    jmp[0] = 0xe9;
    jmp[1..5].copy_from_slice(&rel32(at + 5, cave + 0x100));
    let ok = g.patch_code(at, &jmp);
    log(&format!("matrix hold 2: {}", if ok { "in" } else { "NOT in" }));
    ok
}

pub fn hold_matrix(g: &Game, node: u64, pos: &[u8; 16]) -> bool {
    let Some(cave) = matrix_hold_cave(g, true) else { return false };
    static SECOND: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if SECOND.load(std::sync::atomic::Ordering::Relaxed) != cave && matrix_hold2(g, cave) {
        SECOND.store(cave, std::sync::atomic::Ordering::Relaxed);
    }
    g.write(cave + 0x10, pos) && g.write(cave, &node.to_le_bytes())
}

pub fn release_matrix(g: &Game) {
    if let Some(cave) = matrix_hold_cave(g, false) {
        g.write(cave, &[0u8; 8]);
    }
}

pub const PHYS_LINK_RVA: u64 = 0x444_1f90;

pub const PHYS_LINK_ORIG: [u8; 12] = [0x48, 0x89, 0x51, 0x20, 0xc6, 0x81, 0x56, 0x01, 0x00, 0x00, 0x01, 0xc3];

pub const RAGDOLL_VTABLE_RVA: u64 = 0x667_ad00;

const BLOCK_SLOT: u64 = 0x30;

fn phys_link_code(cave: u64) -> Vec<u8> {
    let c = cave + 0x200;
    let mut code = vec![0x48, 0x85, 0xd2, 0x74, 22, 0x48, 0x3b, 0x0d];
    code.extend(rel32(c + 12, cave));
    code.extend([0x75, 13, 0x48, 0x8b, 0x02, 0x48, 0x3b, 0x05]);
    code.extend(rel32(c + 24, cave + BLOCK_SLOT));
    code.extend([0x75, 1, 0xc3]);
    code.extend(PHYS_LINK_ORIG);
    code
}

pub fn block_ragdoll(g: &Game, on: bool) -> bool {
    let Some(cave) = matrix_hold_cave(g, on) else { return false };
    let at = g.base + PHYS_LINK_RVA;
    let Some(cur) = g.read::<12>(at) else { return false };
    if cur[0] != 0xe9 {
        if !on {
            return true;
        }
        if cur != PHYS_LINK_ORIG {
            log(&format!("ragdoll block: unexpected bytes {cur:02x?}"));
            return false;
        }
        if at.abs_diff(cave) > 0x7fff_0000 || !g.write(cave + 0x200, &phys_link_code(cave)) {
            return false;
        }
        let mut jmp = [0x90u8; 12];
        jmp[0] = 0xe9;
        jmp[1..5].copy_from_slice(&rel32(at + 5, cave + 0x200));
        let ok = g.patch_code(at, &jmp);
        log(&format!("ragdoll block: {}", if ok { "in" } else { "NOT in" }));
        if !ok {
            return false;
        }
    }
    let vt = if on { g.base + RAGDOLL_VTABLE_RVA } else { 0 };
    g.write(cave + BLOCK_SLOT, &vt.to_le_bytes())
}

pub const AIR_TASK_RVA: u64 = 0x462_b1f0;

pub const AIR_TASK_ORIG: [u8; 5] = [0x41, 0x56, 0x56, 0x57, 0x55];

const GAME_TIME_RVA: u64 = 0xabb_ef40;

const HELD_RECORD_SLOT: u64 = 0x20;

const TIME_POINTER_SLOT: u64 = 0x28;

fn air_task_code(cave: u64, func: u64) -> Vec<u8> {
    let c = cave + 0x300;
    let mut code = vec![0x48, 0x8b, 0x41, 0x10, 0x48, 0x3b, 0x05];
    code.extend(rel32(c + 11, cave + HELD_RECORD_SLOT));
    code.extend([0x75, 25, 0x48, 0x8b, 0x05]);
    code.extend(rel32(c + 20, cave + TIME_POINTER_SLOT));
    code.extend([0x8b, 0x00, 0x89, 0x81, 0x40, 0x06, 0x00, 0x00]);
    code.extend([0xc7, 0x81, 0xd4, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    code.extend(AIR_TASK_ORIG);
    code.extend(far_jump(func + 5));
    code
}

pub fn hold_air_task(g: &Game, record: u64) -> bool {
    let Some(cave) = matrix_hold_cave(g, record != 0) else { return false };
    let at = g.base + AIR_TASK_RVA;
    let Some(cur) = g.read::<5>(at) else { return false };
    if cur[0] != 0xe9 {
        if record == 0 {
            return true;
        }
        if cur != AIR_TASK_ORIG {
            log(&format!("air task hold: unexpected bytes {cur:02x?}"));
            return false;
        }
        let time = g.base + GAME_TIME_RVA;
        if at.abs_diff(cave) > 0x7fff_0000
            || !g.write(cave + TIME_POINTER_SLOT, &time.to_le_bytes())
            || !g.write(cave + 0x300, &air_task_code(cave, at))
        {
            return false;
        }
        let mut jmp = [0u8; 5];
        jmp[0] = 0xe9;
        jmp[1..5].copy_from_slice(&rel32(at + 5, cave + 0x300));
        let ok = g.patch_code(at, &jmp);
        log(&format!("air task hold: {}", if ok { "in" } else { "NOT in" }));
        if !ok {
            return false;
        }
    }
    g.write(cave + HELD_RECORD_SLOT, &record.to_le_bytes())
}

pub fn guard_entity_pairs(g: &Game) -> bool {
    let at = g.base + PAIR_GUARD_RVA;
    let Some(cur) = g.read::<14>(at) else { return false };
    if cur[0] == 0xe9 {
        return true;
    }
    if cur != PAIR_GUARD_ORIG {
        log(&format!("pair guard: unexpected bytes {cur:02x?}"));
        return false;
    }
    let Some(cave) = g.alloc_code_below_image(0x10_0000, 0x1000) else {
        log("pair guard: no memory near the image");
        return false;
    };
    if at.abs_diff(cave) > 0x7fff_0000 {
        log("pair guard: no memory near the image");
        return false;
    }
    let mut code = PAIR_CHECKS.to_vec();
    code.extend(far_jump(g.base + PAIR_NEXT_RVA));
    code.extend(far_jump(g.base + PAIR_OTHER_RVA));
    code.extend(far_jump(g.base + PAIR_EXIT_RVA));
    if !g.write(cave, &code) {
        return false;
    }
    let mut jmp = [0x90u8; 14];
    jmp[0] = 0xe9;
    jmp[1..5].copy_from_slice(&((cave as i64 - (at as i64 + 5)) as i32).to_le_bytes());
    let ok = g.patch_code(at, &jmp);
    log(&format!("pair guard: {} at 0x{cave:x}", if ok { "in" } else { "NOT in" }));
    ok
}

pub const JUMP_BOOST_RVA: u64 = 0xa1_0cba;

pub const JUMP_BOOST_ORIG: [u8; 8] = [0xc5, 0xf8, 0x28, 0x87, 0x20, 0x06, 0x00, 0x00];

const JUMP_BOOST_BACK_RVA: u64 = 0xa1_0cc2;

const BOOST_MODE: u64 = 0x08;

const BOOST_COUNT: u64 = 0x0c;

const BOOST_VECTOR: u64 = 0x10;

const BOOST_SCALE: u64 = 0x20;

fn jump_boost_code(cave: u64, back: u64) -> Vec<u8> {
    let c = cave + 0x40;
    let mut code = vec![0x48, 0x3b, 0x3d];
    code.extend(rel32(c + 7, cave));
    code.extend([0x75, 64, 0x8b, 0x05]);
    code.extend(rel32(c + 15, cave + BOOST_MODE));
    code.extend([0x83, 0xf8, 0x01, 0x75, 18, 0xc5, 0xf8, 0x10, 0x05]);
    code.extend(rel32(c + 28, cave + BOOST_VECTOR));
    code.extend([0xc5, 0xf8, 0x11, 0x87, 0x20, 0x06, 0x00, 0x00, 0xeb, 29]);
    code.extend([0x83, 0xf8, 0x03, 0x75, 30, 0xc5, 0xf8, 0x10, 0x05]);
    code.extend(rel32(c + 51, cave + BOOST_SCALE));
    code.extend([0xc5, 0xf8, 0x59, 0x87, 0x20, 0x06, 0x00, 0x00]);
    code.extend([0xc5, 0xf8, 0x11, 0x87, 0x20, 0x06, 0x00, 0x00]);
    code.extend([0xff, 0x05]);
    code.extend(rel32(c + 73, cave + BOOST_COUNT));
    code.extend(JUMP_BOOST_ORIG);
    code.push(0xe9);
    code.extend(rel32(c + 86, back));
    debug_assert_eq!(code.len(), 86);
    code
}

fn jump_boost_cave(g: &Game, install: bool) -> Option<u64> {
    let at = g.base + JUMP_BOOST_RVA;
    let cur = g.read::<8>(at)?;
    if cur[0] == 0xe9 {
        let rel = i32::from_le_bytes(cur[1..5].try_into().unwrap()) as i64;
        return Some((at as i64 + 5 + rel) as u64 - 0x40);
    }
    if !install {
        return None;
    }
    if cur != JUMP_BOOST_ORIG {
        log(&format!("jump boost: unexpected bytes {cur:02x?}"));
        return None;
    }
    let cave = g.alloc_code_below_image(0x10_0000, 0x1000)?;
    if at.abs_diff(cave) > 0x7fff_0000 {
        log("jump boost: no memory near the image");
        return None;
    }
    if !g.write(cave, &[0u8; 0x40]) || !g.write(cave + 0x40, &jump_boost_code(cave, g.base + JUMP_BOOST_BACK_RVA)) {
        return None;
    }
    let mut jmp = [0x90u8; 8];
    jmp[0] = 0xe9;
    jmp[1..5].copy_from_slice(&rel32(at + 5, cave + 0x40));
    let ok = g.patch_code(at, &jmp);
    log(&format!("jump boost: {} at 0x{cave:x}", if ok { "in" } else { "NOT in" }));
    ok.then_some(cave)
}

pub fn jump_boost(g: &Game, component: u64, v: [f32; 3]) -> bool {
    let Some(cave) = jump_boost_cave(g, true) else { return false };
    let mut vec = [0u8; 16];
    for (i, f) in v.iter().enumerate() {
        vec[i * 4..i * 4 + 4].copy_from_slice(&f.to_le_bytes());
    }
    g.write(cave + BOOST_VECTOR, &vec)
        && g.write(cave + BOOST_COUNT, &0u32.to_le_bytes())
        && g.write(cave, &component.to_le_bytes())
        && g.write(cave + BOOST_MODE, &1u32.to_le_bytes())
}

pub fn jump_boost_vector(g: &Game, v: [f32; 3]) -> bool {
    let Some(cave) = jump_boost_cave(g, false) else { return false };
    let mut vec = [0u8; 16];
    for (i, f) in v.iter().enumerate() {
        vec[i * 4..i * 4 + 4].copy_from_slice(&f.to_le_bytes());
    }
    g.write(cave + BOOST_VECTOR, &vec)
}

pub fn run_scale(g: &Game, component: u64, scale: Option<f32>) -> bool {
    match scale {
        Some(s) => {
            let Some(cave) = jump_boost_cave(g, true) else { return false };
            let mut vec = [0u8; 16];
            for (i, f) in [s, s, 1.0f32, 1.0].iter().enumerate() {
                vec[i * 4..i * 4 + 4].copy_from_slice(&f.to_le_bytes());
            }
            g.write(cave + BOOST_SCALE, &vec)
                && g.write(cave, &component.to_le_bytes())
                && g.write(cave + BOOST_MODE, &3u32.to_le_bytes())
        }
        None => {
            let Some(cave) = jump_boost_cave(g, false) else { return true };
            if g.u32_at(cave + BOOST_MODE) == Some(3) {
                g.write(cave + BOOST_MODE, &0u32.to_le_bytes());
            }
            true
        }
    }
}

pub fn jump_boost_off(g: &Game) -> Option<u32> {
    let cave = jump_boost_cave(g, false)?;
    g.write(cave + BOOST_MODE, &0u32.to_le_bytes());
    g.write(cave, &0u64.to_le_bytes());
    g.u32_at(cave + BOOST_COUNT)
}

pub const CLIP_SET_RVA: u64 = 0xdf_a400;

pub const CLIP_SET_ORIG: [u8; 16] =
    [0x48, 0x8b, 0x86, 0x28, 0x03, 0x00, 0x00, 0x4b, 0x8d, 0x0c, 0xbf, 0x44, 0x89, 0x74, 0x88, 0x0c];

const CLIP_SET_BACK_RVA: u64 = 0xdf_a410;

pub const AMMO_SET_RVA: u64 = 0xdf_b290;

pub const AMMO_SET_ORIG: [u8; 7] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55];

const AMMO_SET_BACK_RVA: u64 = 0xdf_b297;

const AMMO_OWNER: u64 = 0x00;

const AMMO_ON: u64 = 0x08;

const AMMO_LAST_GUN: u64 = 0x10;

fn clip_code(cave: u64, back: u64) -> Vec<u8> {
    let c = cave + 0x40;
    let mut code = vec![0x48, 0x8b, 0x86, 0x28, 0x03, 0x00, 0x00, 0x4b, 0x8d, 0x0c, 0xbf, 0x48, 0x8b, 0x15];
    code.extend(rel32(c + 18, cave + AMMO_OWNER));
    code.extend([0x48, 0x85, 0xd2, 0x74, 37, 0x48, 0x39, 0x96, 0xe8, 0x0c, 0x00, 0x00, 0x75, 28, 0x48, 0x89, 0x35]);
    code.extend(rel32(c + 39, cave + AMMO_LAST_GUN));
    code.extend([0x83, 0x3d]);
    code.extend(rel32(c + 46, cave + AMMO_ON));
    code.extend([0x00, 0x74, 12, 0x8b, 0x54, 0x88, 0x0c, 0x41, 0x39, 0xd6, 0x7d, 3, 0x41, 0x89, 0xd6]);
    code.extend([0x44, 0x89, 0x74, 0x88, 0x0c, 0xe9]);
    code.extend(rel32(c + 70, back));
    debug_assert_eq!(code.len(), 70);
    code
}

fn ammo_code(cave: u64, back: u64) -> Vec<u8> {
    let c = cave + 0x100;
    let mut code = vec![0x48, 0x8b, 0x05];
    code.extend(rel32(c + 7, cave + AMMO_OWNER));
    code.extend([0x48, 0x85, 0xc0, 0x74, 38, 0x48, 0x39, 0x81, 0xe8, 0x0c, 0x00, 0x00, 0x75, 29, 0x48, 0x89, 0x0d]);
    code.extend(rel32(c + 28, cave + AMMO_LAST_GUN));
    code.extend([0x83, 0x3d]);
    code.extend(rel32(c + 35, cave + AMMO_ON));
    code.extend([0x00, 0x74, 13, 0x0f, 0xb7, 0x81, 0x1a, 0x03, 0x00, 0x00, 0x39, 0xc2, 0x7d, 2, 0x89, 0xc2]);
    code.extend(AMMO_SET_ORIG);
    code.push(0xe9);
    code.extend(rel32(c + 62, back));
    debug_assert_eq!(code.len(), 62);
    code
}

pub fn top_up_gun(g: &Game, owner: u64) -> Option<(u32, u32)> {
    let cave = infinite_ammo_cave(g, false)?;
    let w = g.u64_at(cave + AMMO_LAST_GUN).filter(|&w| w != 0)?;
    if owner == 0 || g.u64_at(w + 0xce8)? != owner {
        return None;
    }
    let table = g.u64_at(w + 0x328).filter(|&t| t != 0)?;
    let slot = g.u32_at(w + 0x338).filter(|&s| s < 8).unwrap_or(0) as u64;
    let entry = table + slot * 20;
    let size = g.u32_at(entry + 4)?;
    let clip = g.u32_at(entry + 0xc)?;
    let total = g.u32_at(entry + 0x10)?;
    if size == 0 || size > 1000 {
        return None;
    }
    if clip < size {
        g.write(entry + 0xc, &size.to_le_bytes());
    }
    if total < AMMO_FLOOR {
        g.write(entry + 0x10, &AMMO_FLOOR.to_le_bytes());
        g.write(w + 0x31a, &(AMMO_FLOOR as u16).to_le_bytes());
        g.write(w + 0x1048, &(AMMO_FLOOR as f32).to_le_bytes());
    }
    Some((clip, total))
}

const AMMO_FLOOR: u32 = 999;

fn infinite_ammo_cave(g: &Game, install: bool) -> Option<u64> {
    let clip_at = g.base + CLIP_SET_RVA;
    let ammo_at = g.base + AMMO_SET_RVA;
    let cur = g.read::<16>(clip_at)?;
    if cur[0] == 0xe9 {
        let rel = i32::from_le_bytes(cur[1..5].try_into().unwrap()) as i64;
        return Some((clip_at as i64 + 5 + rel) as u64 - 0x40);
    }
    if !install {
        return None;
    }
    let cur_ammo = g.read::<7>(ammo_at)?;
    if cur != CLIP_SET_ORIG || cur_ammo != AMMO_SET_ORIG {
        log(&format!("infinite ammo: unexpected bytes {cur:02x?} {cur_ammo:02x?}"));
        return None;
    }
    let cave = g.alloc_code_below_image(0x10_0000, 0x1000)?;
    if clip_at.abs_diff(cave) > 0x7fff_0000 || ammo_at.abs_diff(cave) > 0x7fff_0000 {
        log("infinite ammo: no memory near the image");
        return None;
    }
    if !g.write(cave, &[0u8; 0x40])
        || !g.write(cave + 0x40, &clip_code(cave, g.base + CLIP_SET_BACK_RVA))
        || !g.write(cave + 0x100, &ammo_code(cave, g.base + AMMO_SET_BACK_RVA))
    {
        return None;
    }
    let mut jmp = [0x90u8; 7];
    jmp[0] = 0xe9;
    jmp[1..5].copy_from_slice(&rel32(ammo_at + 5, cave + 0x100));
    let ok_ammo = g.patch_code(ammo_at, &jmp);
    let mut jmp = [0x90u8; 16];
    jmp[0] = 0xe9;
    jmp[1..5].copy_from_slice(&rel32(clip_at + 5, cave + 0x40));
    let ok_clip = ok_ammo && g.patch_code(clip_at, &jmp);
    log(&format!("infinite ammo: {} at 0x{cave:x}", if ok_clip { "in" } else { "NOT in" }));
    ok_clip.then_some(cave)
}

pub fn infinite_ammo(g: &Game, owner: u64, on: bool) -> bool {
    let Some(cave) = infinite_ammo_cave(g, on) else { return !on };
    g.write(cave + AMMO_OWNER, &owner.to_le_bytes()) && g.write(cave + AMMO_ON, &u32::from(on).to_le_bytes())
}
