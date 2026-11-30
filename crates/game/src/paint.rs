use crate::*;

pub const ADD_VEHICLE_ITEM: u64 = 0x4a7_e390;

pub fn add_vehicle_item(g: &Game, node: u64, item: u32) -> Result<(), String> {
    let _lock = HookLock::take();
    let (data, _) = ready(g, false).ok_or("HOOK NOT READY")?;
    let (_, v0, v1) = vehicle_handle(g, data, node)?;
    request(g, data, g.base + ADD_VEHICLE_ITEM, false, &[v0, v1, u64::from(item)], 0)
        .ok_or("THE GAME DID NOT TAKE IT")?;
    Ok(())
}

pub const ITEM_CATALOG_RVA: u64 = 0xab8_3eb8;

pub const ITEM_BASE_RVA: u64 = 0xab8_3ec0;

static CATALOG_CACHE: std::sync::Mutex<Option<std::collections::HashMap<u32, Vec<u32>>>> = std::sync::Mutex::new(None);

pub fn catalog_items(g: &Game, kind: u32) -> Vec<u32> {
    let Ok(mut cache) = CATALOG_CACHE.lock() else { return Vec::new() };
    if cache.is_none() {
        let all = walk_catalog(g);
        if all.is_empty() {
            return Vec::new();
        }
        *cache = Some(all);
    }
    cache.as_ref().and_then(|c| c.get(&kind).cloned()).unwrap_or_default()
}

fn walk_catalog(g: &Game) -> std::collections::HashMap<u32, Vec<u32>> {
    let mut out: std::collections::HashMap<u32, Vec<u32>> = std::collections::HashMap::new();
    let Some(cat) = g.u64_at(g.base + ITEM_CATALOG_RVA).filter(|&c| c != 0) else { return out };
    let Some(base) = g.u64_at(g.base + ITEM_BASE_RVA).filter(|&b| b != 0) else { return out };
    let Some(count) = g.u32_at(cat + 0x14).filter(|&n| n > 0 && n < 400_000) else { return out };
    let Some(arr) = g.u64_at(cat + 0x18).filter(|&a| a != 0) else { return out };
    let Some(offs) = g.read_vec(arr, count as usize * 4) else { return out };
    for o in offs.as_chunks::<4>().0 {
        let it = base + u64::from(u32::from_le_bytes(*o));
        let Some(d) = g.u64_at(it + 0x10).filter(|&d| d != 0) else { continue };
        let (Some(kind), Some(h)) = (g.u32_at(d + 0xc), g.u32_at(it + 0x20)) else { continue };
        out.entry(kind).or_default().push(h);
    }
    for v in out.values_mut() {
        v.sort_unstable();
    }
    out
}
