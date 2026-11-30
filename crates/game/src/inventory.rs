use crate::*;
use crate::{log, Game};

pub const INVENTORY_COLUMN: u64 = 0x26;

pub const VT_INVENTORY: u64 = 0x639_3b60;

pub const VT_ITEM: u64 = 0x639_6a60;

pub const VT_AMMO: u64 = 0x639_66c0;

pub const LABEL_UNARMED: u32 = 0x5595_784f;

pub const NEW_GUID: u64 = 0x50e_1440;

pub const TOP_SLOT: u64 = 0x8f_a480;

pub const APPLY_ITEM: u64 = 0xce_e0b0;

pub const APPLY_CTX_RVA: u64 = 0xab3_cd80;

pub const ADD_REASON: u32 = 0x1772_2648;

pub const AMMO_SLOT: u32 = 0xb011_7842;

pub const SCRATCH: u64 = 0x240;

pub const DESC: u64 = 0x2c0;

pub struct Inventory {
    pub obj: u64,
    pub id: u32,
    pub db: u64,
    pub root: u64,
    pub weapons: u64,
}

pub fn player_inventory(g: &Game) -> Option<Inventory> {
    let ped = g.u64_at(g.base + PLAYER_PED_RVA).filter(|&p| p != 0)?;
    let id = g.u32_at(ped + 0x9c)?;
    if id & 0x3e_0000 != 0x6_0000 {
        return None;
    }
    let stride = u64::from(g.u32_at(g.base + 0xabb_eecc)?);
    let map = g.u64_at(g.base + 0xabb_eed8)?;
    let idx = u64::from(id & 0x1ffff) * stride + INVENTORY_COLUMN;
    let slot = u64::from(u16::from_le_bytes(g.read::<2>(map + idx * 2)?));
    if slot == 0xffff {
        return None;
    }
    let cols = g.u64_at(g.base + 0xabb_eee8)?;
    let comp = g.u64_at(cols + INVENTORY_COLUMN * 0x10)? + slot * g.u64_at(cols + INVENTORY_COLUMN * 0x10 + 8)?;
    let obj = g.u64_at(comp + 0x18).filter(|&o| o != 0)?;
    if g.u64_at(obj)? != g.base + VT_INVENTORY {
        return None;
    }
    Some(Inventory {
        obj,
        id: g.u32_at(obj + 8)?,
        db: g.u64_at(obj + 0x10)?,
        root: g.u64_at(obj + 0x70)?,
        weapons: g.u64_at(obj + 0x78)?,
    })
}

pub fn db_items(g: &Game, db: u64) -> Vec<([u8; 16], u64)> {
    let mut out = Vec::new();
    let (Some(n), Some(groups)) = (g.u32_at(db + 0x60), g.u64_at(db + 0x68)) else { return out };
    if n == 0 || n > 4096 {
        return out;
    }
    let Some(all) = g.read_vec(groups, n as usize * 0x190) else { return out };
    for gi in 0..n as usize {
        let base = gi * 0x190;
        for i in 0..16 {
            if all[base + i] < 0x80 {
                let e = base + 16 + i * 0x18;
                let guid: [u8; 16] = all[e..e + 16].try_into().unwrap();
                let rec = u64::from_le_bytes(all[e + 16..e + 24].try_into().unwrap());
                if rec != 0 {
                    out.push((guid, rec));
                }
            }
        }
    }
    out
}

pub fn item_hash(g: &Game, rec: u64) -> u32 {
    g.u64_at(rec + 0x38).filter(|&d| d != 0).and_then(|d| g.u32_at(d + 8)).unwrap_or(0)
}

pub fn apply_item(g: &Game, data: u64, inv: &Inventory, desc: &[u8]) -> bool {
    if !g.write(data + DESC, desc) {
        return false;
    }
    request(g, data, g.base + APPLY_ITEM, true, &[inv.db, inv.obj, g.base + APPLY_CTX_RVA, data + DESC], 0).is_some()
        && g.read::<1>(data + DESC + 0x58).is_some_and(|s| s[0] == 2)
}

#[allow(clippy::too_many_arguments)]
pub fn item_desc(
    g: &Game,
    data: u64,
    parent: u64,
    sibling: u64,
    item: u32,
    slot: u32,
    qty: u64,
    guid: Option<[u8; 16]>,
) -> Option<Vec<u8>> {
    let guid = match guid {
        Some(x) => x,
        None => {
            request(g, data, g.base + NEW_GUID, true, &[data + SCRATCH, 1], 0)?;
            g.read::<16>(data + SCRATCH)?
        }
    };
    request(g, data, g.base + TOP_SLOT, true, &[sibling, data + SCRATCH + 0x10], 0)?;
    let top = g.u32_at(data + SCRATCH + 0x10)?;
    let mut d = vec![0u8; 0xd8];
    d[0..16].copy_from_slice(&guid);
    d[0x10..0x20].copy_from_slice(&g.read::<16>(parent + 0x20)?);
    d[0x20..0x28].copy_from_slice(&qty.to_le_bytes());
    d[0x28..0x30].copy_from_slice(&0x3a_fff4_417fu64.to_le_bytes());
    d[0x30..0x34].copy_from_slice(&u32::MAX.to_le_bytes());
    d[0x34..0x38].copy_from_slice(&ADD_REASON.to_le_bytes());
    d[0x38..0x3c].copy_from_slice(&item.to_le_bytes());
    d[0x3c..0x40].copy_from_slice(&slot.to_le_bytes());
    d[0x40..0x44].copy_from_slice(&top.to_le_bytes());
    d[0x44] = 1;
    d[0x45] = g.read::<1>(sibling + 0x44).map_or(0, |b| b[0]);
    d[0x47] = 1;
    Some(d)
}

pub fn give_parts(g: &Game, data: u64, inv: &Inventory, parent: u64, parts: &[weapons::Part]) -> usize {
    let mut made = 0;
    for p in parts {
        let Some(d) = item_desc(g, data, parent, parent, p.item, p.slot, 1, None) else { continue };
        let guid: [u8; 16] = d[0..16].try_into().unwrap();
        if !apply_item(g, data, inv, &d) {
            continue;
        }
        made += 1;
        if !p.kids.is_empty() {
            if let Some(rec) = db_items(g, inv.db).into_iter().find(|(gd, _)| *gd == guid).map(|x| x.1) {
                made += give_parts(g, data, inv, rec, p.kids);
            }
        }
    }
    made
}

pub fn give_weapon(g: &Game, w: &weapons::Weapon) -> Result<String, String> {
    let inv = player_inventory(g).ok_or("NO PLAYER INVENTORY")?;
    let items = db_items(g, inv.db);
    let under = |rec: u64, parent: u64| g.u64_at(rec + 0x30) == Some(parent);
    let ids = (u64::from(inv.id) << 32) | u64::from(inv.id);
    if let Some(&(_, rec)) = items.iter().find(|(_, r)| under(*r, inv.weapons) && item_hash(g, *r) == w.label) {
        let carried = g.u32_at(rec + 0x58).is_some_and(|c| c == inv.id);
        g.write(rec + 0x58, &ids.to_le_bytes());
        return Ok(format!("{}: {}", w.name, if carried { "ALREADY YOURS" } else { "BACK IN THE WEAPON WHEEL" }));
    }
    let sibling = items
        .iter()
        .map(|x| x.1)
        .find(|&r| under(r, inv.weapons) && g.u64_at(r) == Some(g.base + VT_ITEM) && item_hash(g, r) == LABEL_UNARMED)
        .ok_or("NO UNARMED ITEM TO COPY FROM")?;
    let slot = g.u32_at(sibling + 0x40).ok_or("UNREADABLE")?;
    let _lock = HookLock::take();
    let (data, _) = ready(g, false).ok_or("HOOK NOT READY")?;
    put(g, data + 0x3c0, 0);
    put(g, data + 0x3e0, 0);
    let d = item_desc(g, data, inv.weapons, sibling, w.label, slot, 1, None).ok_or("THE GAME DID NOT TAKE IT")?;
    let guid: [u8; 16] = d[0..16].try_into().unwrap();
    if !apply_item(g, data, &inv, &d) {
        return Err("THE GAME DID NOT TAKE IT".into());
    }
    let rec = db_items(g, inv.db).into_iter().find(|(gd, _)| *gd == guid).map(|x| x.1).ok_or("NOT FOUND AFTER")?;
    g.write(rec + 0x58, &ids.to_le_bytes());
    let parts = give_parts(g, data, &inv, rec, w.parts);
    log(&format!("weapons: gave {} (0x{:08x}) record 0x{rec:x}, {parts} parts", w.name, w.label));
    Ok(format!("{} IN THE WEAPON WHEEL", w.name))
}

pub const MONEY_ITEM: u32 = 0x7c40_7083;

pub const BANK_SLOT: u32 = 0xf824_8dc6;

pub fn bank_money(g: &Game) -> Option<(u64, u64)> {
    let inv = player_inventory(g)?;
    db_items(g, inv.db)
        .iter()
        .find(|(_, r)| item_hash(g, *r) == MONEY_ITEM && g.u32_at(r + 0x40) == Some(BANK_SLOT))
        .and_then(|(_, r)| Some((g.u64_at(r + 0x18)?, *r)))
}

pub fn add_money(g: &Game, amount: i64) -> Result<u64, String> {
    let inv = player_inventory(g).ok_or("NO PLAYER INVENTORY")?;
    let items = db_items(g, inv.db);
    let (guid, rec) = items
        .iter()
        .find(|(_, r)| item_hash(g, *r) == MONEY_ITEM && g.u32_at(r + 0x40) == Some(BANK_SLOT))
        .map(|(gd, r)| (*gd, *r))
        .ok_or("NO BANK ACCOUNT YET (THE STORY GIVES ONE)")?;
    let now = g.u64_at(rec + 0x18).unwrap_or(0);
    let new = (now as i64 + amount).clamp(0, 999_999_999) as u64;
    let parent = g.u64_at(rec + 0x30).filter(|&p| p != 0).unwrap_or(inv.root);
    let _lock = HookLock::take();
    let (data, _) = ready(g, false).ok_or("HOOK NOT READY")?;
    put(g, data + 0x3c0, 0);
    put(g, data + 0x3e0, 0);
    let d =
        item_desc(g, data, parent, rec, MONEY_ITEM, BANK_SLOT, new, Some(guid)).ok_or("THE GAME DID NOT TAKE IT")?;
    if !apply_item(g, data, &inv, &d) {
        return Err("THE GAME DID NOT TAKE IT".into());
    }
    log(&format!("money: bank {now} -> {new}"));
    Ok(new)
}

pub fn ammo_stacks(g: &Game) -> Vec<(u32, u64, u64)> {
    let Some(inv) = player_inventory(g) else { return Vec::new() };
    db_items(g, inv.db)
        .iter()
        .filter(|(_, r)| g.u64_at(*r) == Some(g.base + VT_AMMO) && g.u64_at(r + 0x30) == Some(inv.root))
        .map(|(_, r)| (item_hash(g, *r), g.u64_at(r + 0x18).unwrap_or(0), *r))
        .collect()
}

pub fn lowest_ammo(g: &Game) -> Option<u64> {
    let known: Vec<u32> = weapons::AMMO.iter().map(|a| a.1).collect();
    ammo_stacks(g).into_iter().filter(|(h, _, _)| known.contains(h)).map(|(_, q, _)| q).min()
}

pub fn fill_ammo(g: &Game, rounds: u64) -> Result<String, String> {
    let inv = player_inventory(g).ok_or("NO PLAYER INVENTORY")?;
    let items = db_items(g, inv.db);
    let stacks: Vec<(u64, [u8; 16], u32)> = items
        .iter()
        .filter(|(_, r)| g.u64_at(*r) == Some(g.base + VT_AMMO) && g.u64_at(r + 0x30) == Some(inv.root))
        .map(|(gd, r)| (*r, *gd, item_hash(g, *r)))
        .collect();
    let _lock = HookLock::take();
    let (data, _) = ready(g, false).ok_or("HOOK NOT READY")?;
    put(g, data + 0x3c0, 0);
    put(g, data + 0x3e0, 0);
    let mut done = 0;
    for (_, hash) in weapons::AMMO.iter() {
        let existing = stacks.iter().find(|s| s.2 == *hash);
        let sibling = existing.map(|s| s.0).or(stacks.first().map(|s| s.0)).unwrap_or(inv.root);
        let slot = existing.or(stacks.first()).and_then(|s| g.u32_at(s.0 + 0x40)).unwrap_or(AMMO_SLOT);
        let Some(d) = item_desc(g, data, inv.root, sibling, *hash, slot, rounds, existing.map(|s| s.1)) else {
            continue;
        };
        if apply_item(g, data, &inv, &d) {
            done += 1;
        }
    }
    log(&format!("weapons: ammo to {rounds}: {done} of {} types", weapons::AMMO.len()));
    if done == 0 {
        return Err("THE GAME DID NOT TAKE IT".into());
    }
    Ok(format!("ALL AMMO SET TO {rounds} ROUNDS ({done} TYPES)"))
}

pub fn give_root_item(g: &Game, hash: u32, slot: u32, qty: u64, name: &str) -> Result<String, String> {
    let inv = player_inventory(g).ok_or("NO PLAYER INVENTORY")?;
    let items = db_items(g, inv.db);
    let under_root: Vec<(u64, [u8; 16])> =
        items.iter().filter(|(_, r)| g.u64_at(r + 0x30) == Some(inv.root)).map(|(gd, r)| (*r, *gd)).collect();
    let existing = under_root.iter().find(|(r, _)| item_hash(g, *r) == hash);
    let sibling = existing.map(|x| x.0).or(under_root.first().map(|x| x.0)).ok_or("NO ROOT ITEM TO COPY FROM")?;
    let qty = existing.and_then(|(r, _)| g.u64_at(r + 0x18)).map_or(qty, |have| have.max(qty));
    let _lock = HookLock::take();
    let (data, _) = ready(g, false).ok_or("HOOK NOT READY")?;
    put(g, data + 0x3c0, 0);
    put(g, data + 0x3e0, 0);
    let slot = existing.and_then(|(r, _)| g.u32_at(r + 0x40)).unwrap_or(slot);
    let d = item_desc(g, data, inv.root, sibling, hash, slot, qty, existing.map(|x| x.1))
        .ok_or("THE GAME DID NOT TAKE IT")?;
    if !apply_item(g, data, &inv, &d) {
        return Err("THE GAME DID NOT TAKE IT".into());
    }
    log(&format!("items: {name} (0x{hash:08x}) to {qty}"));
    Ok(format!("{name} × {qty}"))
}
