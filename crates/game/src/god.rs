use crate::*;
use crate::{log, Game};

pub const GOD_CODE: [u8; 94] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x56, 0x47, 0x4f, 0x44, 0x4d, 0x4f, 0x44, 0x31, 0x48, 0x3b, 0x0d, 0xd9, 0xff, 0xff,
    0xff, 0x75, 0x0b, 0xc5, 0xf8, 0x57, 0xc0, 0xc5, 0xf8, 0x2e, 0xc8, 0x73, 0x01, 0xc3, 0x41, 0x56, 0x56, 0x57, 0x53,
    0x48, 0x83, 0xec, 0x48, 0xff, 0x25, 0xc5, 0xff, 0xff, 0xff, 0x48, 0x3b, 0x0d, 0xb6, 0xff, 0xff, 0xff, 0x75, 0x05,
    0xc5, 0xf2, 0x5f, 0x49, 0x38, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x50, 0xff, 0x25, 0xb2, 0xff, 0xff, 0xff,
];

pub const GOD_MAGIC: u64 = 0x3144_4f4d_444f_4756;

pub const GOD_DELTA_RVA: u64 = 0x8d_c650;

pub const GOD_DELTA_ORIG: [u8; 9] = [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x48];

pub const GOD_SET_RVA: u64 = 0x186_a850;

pub const GOD_SET_ORIG: [u8; 7] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x50];

pub fn god_block(g: &Game, block: u64) -> bool {
    let at = g.base + GOD_DELTA_RVA;
    let set = g.base + GOD_SET_RVA;
    let Some(cur) = g.read::<9>(at) else { return false };
    let cave = if cur[0] == 0xe9 {
        let rel = i32::from_le_bytes(cur[1..5].try_into().unwrap()) as i64;
        let cave = (at as i64 + 5 + rel) as u64 - 0x20;
        if g.read::<8>(cave + 0x18).map(u64::from_le_bytes) != Some(GOD_MAGIC) {
            log("god mode: the health code is hooked by something else");
            return false;
        }
        cave
    } else if cur == GOD_DELTA_ORIG {
        if block == 0 {
            return true;
        }
        if g.read::<7>(set) != Some(GOD_SET_ORIG) {
            log("god mode: unexpected bytes at the set-health code");
            return false;
        }
        let cave = g.alloc_code_below_image(0x10_0000, 0x1000).unwrap_or(0);
        if cave == 0 || at.abs_diff(cave) > 0x7fff_0000 {
            log("god mode: no memory near the image");
            return false;
        }
        if !g.write(cave, &GOD_CODE) || !put(g, cave + 8, at + 9) || !put(g, cave + 0x10, set + 7) {
            return false;
        }
        let jmp = |from: u64, to: u64, len: usize| {
            let mut b = vec![0x90u8; len];
            b[0] = 0xe9;
            b[1..5].copy_from_slice(&((to as i64 - (from as i64 + 5)) as i32).to_le_bytes());
            b
        };
        let ok = g.patch_code(set, &jmp(set, cave + 0x43, 7)) && g.patch_code(at, &jmp(at, cave + 0x20, 9));
        log(&format!("god mode: code {} at 0x{cave:x}", if ok { "in" } else { "NOT in" }));
        if !ok {
            return false;
        }
        cave
    } else {
        log(&format!("god mode: unexpected bytes at the health code {cur:02x?}"));
        return false;
    };
    put(g, cave, block)
}
