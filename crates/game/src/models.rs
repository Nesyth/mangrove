use crate::*;

use std::sync::Mutex;

pub const MODEL_MAP_RVA: u64 = 0x76d_5cd0;

pub const MODEL_ARRAY_RVA: u64 = 0x76d_5c98;

pub const MODEL_STRIDE_RVA: u64 = 0x76d_5ca0;

pub const MODEL_PRESENT_RVA: u64 = 0x76d_5cc0;

pub const MODEL_INDEX_MASK: u32 = 0x3f_ffff;

pub const MODEL_ID_OFFSET: u64 = 0x60;

const MODEL_BUCKET_SIZE: u64 = 0x58;

pub const LUCIA_MODEL: u64 = 0x6b13_b6b4_3f95_9856;

pub const MANDY_MODEL: u64 = 0x9546_0bfd_b390_7738;

pub struct ModelSlot {
    pub value_at: u64,
    pub value: u32,
}

impl ModelSlot {
    pub fn index(&self) -> Option<u32> {
        let i = self.value & MODEL_INDEX_MASK;
        (i != MODEL_INDEX_MASK).then_some(i)
    }
}

pub fn model_slot(g: &Game, id: u64) -> Option<ModelSlot> {
    let map = g.base + MODEL_MAP_RVA;
    let buckets = u64::from(g.u32_at(map + 4).filter(|&n| n != 0)?);
    let bucket = map + (id % buckets) * MODEL_BUCKET_SIZE;
    let count = u64::from(g.u32_at(bucket + 0xc)?).min(4096);
    let keys = g.u64_at(bucket + 0x10).filter(|&k| k != 0)?;
    let values = g.u64_at(bucket + 0x20).filter(|&v| v != 0)?;
    let all = g.read_vec(keys, (count * 8) as usize)?;
    let i = all.as_chunks::<8>().0.iter().position(|k| u64::from_le_bytes(*k) == id)? as u64;
    let value_at = values + i * 4;
    Some(ModelSlot { value_at, value: g.u32_at(value_at)? })
}

pub fn model_object(g: &Game, index: u32) -> Option<u64> {
    let present = g.u64_at(g.base + MODEL_PRESENT_RVA).filter(|&p| p != 0)?;
    let bits = g.read::<1>(present + u64::from(index >> 3))?[0];
    if bits & (1 << (index & 7)) == 0 {
        return None;
    }
    let array = g.u64_at(g.base + MODEL_ARRAY_RVA).filter(|&a| a != 0)?;
    let stride = u64::from(g.u32_at(g.base + MODEL_STRIDE_RVA)?);
    g.u64_at(array + u64::from(index) * stride).filter(|&o| o != 0)
}

pub fn model_object_of(g: &Game, id: u64) -> Option<u64> {
    model_object(g, model_slot(g, id)?.index()?)
}

struct Swap {
    pid: u32,
    replaced: u64,
    object: u64,
    original_id: u64,
    slot: u64,
    original_value: u32,
}

static SWAPS: Mutex<Vec<Swap>> = Mutex::new(Vec::new());

pub fn replace_model(g: &Game, replaced: u64, by: u64) -> Result<String, String> {
    let by_slot = model_slot(g, by).ok_or("THE NEW MODEL IS NOT REGISTERED YET")?;
    let index = by_slot.index().ok_or("THE NEW MODEL HAS NO SLOT")?;
    let object = model_object(g, index).ok_or("THE NEW MODEL IS NOT LOADED")?;
    let slot = model_slot(g, replaced).ok_or("THE CHARACTER'S MODEL IS NOT REGISTERED")?;
    let current = g.u64_at(object + MODEL_ID_OFFSET).ok_or("CANNOT READ THE MODEL")?;
    if current != by && current != replaced {
        return Err(format!("UNEXPECTED MODEL ID {current:016X}"));
    }
    if let Ok(mut swaps) = SWAPS.lock() {
        if !swaps.iter().any(|s| s.pid == g.pid && s.replaced == replaced) {
            swaps.push(Swap {
                pid: g.pid,
                replaced,
                object,
                original_id: by,
                slot: slot.value_at,
                original_value: slot.value,
            });
        }
    }
    let changed = (current != replaced && g.write(object + MODEL_ID_OFFSET, &replaced.to_le_bytes())) as u32
        + (slot.value != by_slot.value && g.write(slot.value_at, &by_slot.value.to_le_bytes())) as u32;
    Ok(if changed > 0 { "SWAPPED, LOAD A SAVE OR SWITCH CHARACTER TO SEE IT".into() } else { "ALREADY SWAPPED".into() })
}

pub fn restore_model(g: &Game, replaced: u64) -> Result<String, String> {
    let mut swaps = SWAPS.lock().map_err(|_| "BUSY")?;
    let Some(i) = swaps.iter().position(|s| s.pid == g.pid && s.replaced == replaced) else {
        return Ok("NOTHING TO RESTORE".into());
    };
    let s = swaps.remove(i);
    let ok = g.u64_at(s.object + MODEL_ID_OFFSET) == Some(s.replaced)
        && g.write(s.object + MODEL_ID_OFFSET, &s.original_id.to_le_bytes())
        && g.write(s.slot, &s.original_value.to_le_bytes());
    Ok(if ok {
        "RESTORED, LOAD A SAVE TO SEE IT".into()
    } else {
        "THE GAME RELOADED ITS MODELS: NOTHING TO RESTORE".into()
    })
}

pub fn replacement_object(g: &Game, replaced: u64) -> Option<u64> {
    SWAPS.lock().ok()?.iter().find(|s| s.pid == g.pid && s.replaced == replaced).map(|s| s.object)
}

pub fn wears_replacement(g: &Game, entity: u64, replaced: u64) -> bool {
    replacement_object(g, replaced).is_some_and(|o| g.u64_at(entity + 0x20) == Some(o))
}

pub fn archetype_offset(g: &Game, entity: u64, object: u64) -> Option<u64> {
    let head = g.read_vec(entity, 0x200)?;
    head.as_chunks::<8>().0.iter().position(|p| u64::from_le_bytes(*p) == object).map(|i| i as u64 * 8)
}

pub fn all_models(g: &Game) -> Vec<(u64, u32)> {
    let mut out = Vec::new();
    let map = g.base + MODEL_MAP_RVA;
    let Some(buckets) = g.u32_at(map + 4).filter(|&n| n != 0 && n <= 1 << 16) else { return out };
    let Some(raw) = g.read_vec(map, (u64::from(buckets) * MODEL_BUCKET_SIZE) as usize) else { return out };
    for b in raw.as_chunks::<{ MODEL_BUCKET_SIZE as usize }>().0 {
        let count = u32::from_le_bytes(b[0xc..0x10].try_into().unwrap()).min(4096) as usize;
        let keys = u64::from_le_bytes(b[0x10..0x18].try_into().unwrap());
        let values = u64::from_le_bytes(b[0x20..0x28].try_into().unwrap());
        if count == 0 || keys == 0 || values == 0 {
            continue;
        }
        let (Some(k), Some(v)) = (g.read_vec(keys, count * 8), g.read_vec(values, count * 4)) else { continue };
        for (kk, vv) in k.as_chunks::<8>().0.iter().zip(v.as_chunks::<4>().0) {
            let index = u32::from_le_bytes(*vv) & MODEL_INDEX_MASK;
            if index != MODEL_INDEX_MASK {
                out.push((u64::from_le_bytes(*kk), index));
            }
        }
    }
    out
}
