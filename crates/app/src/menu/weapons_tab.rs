use super::*;
use mangrove_ui::Row;

impl Menu {
    pub(super) fn weapons_tab_rows(&self, r: &mut Vec<(Row, Act)>) {
        r.push((Row::section("GIVE"), Act::None));
        r.push((Row::item("SEARCH ALL WEAPONS", format!("{} ›", weapons::WEAPONS.len())), Act::Open(Sub::Weapons)));
        r.push((Row::item("ALL EXPLOSIVES", ""), Act::GiveSet(&EXPLOSIVES)));
        r.push((Row::section("AMMO"), Act::None));
        r.push((Row::item("FILL ALL AMMO", ""), Act::FillAmmo(999)));
        r.push((Row::item("INFINITE AMMO", on_off(INFINITE_AMMO.load(Ordering::Relaxed))), Act::InfiniteAmmo));
        r.push((Row::item("TOP UP ALL AMMO", ""), Act::FillAmmo(250)));
        soon(r, &["EXPLOSIVE AMMO", "FIRE AMMO", "HITS LAUNCH TARGETS", "ONE-SHOT KILL", "RAPID FIRE"]);
        r.push((Row::section("ITEMS"), Act::None));
        for (i, it) in ITEMS.iter().enumerate() {
            r.push((Row::item(format!("{} × {}", it.0, it.3), ""), Act::GiveItem(i)));
        }
        r.push((Row::section("SPECIAL GUNS"), Act::None));
        soon(r, &["DELETE GUN", "GRAVITY GUN", "TELEPORT GUN", "VEHICLE GUN", "WEAPON TINTS"]);
    }

    pub(super) fn weapons_rows(&self, r: &mut Vec<(Row, Act)>) {
        for (i, w) in weapons::WEAPONS.iter().enumerate() {
            if matches(w.name, &self.query) {
                r.push((Row::item(w.name, ""), Act::GiveWeapon(i)));
            }
        }
        if r.is_empty() {
            r.push((Row::off("NO WEAPON MATCHES", "⌫ CLEARS"), Act::None));
        }
    }

    pub(super) fn run_weapons(&mut self, act: Act, g: Option<&Game>) -> Option<Act> {
        match act {
            Act::GiveSet(names) => {
                let mut said = Vec::new();
                for n in names {
                    if let Some(k) = weapons::WEAPONS.iter().position(|w| w.name == *n) {
                        self.run(Act::GiveWeapon(k), g);
                        said.push(std::mem::take(&mut self.message));
                    }
                }
                self.run(Act::FillAmmo(999), g);
                self.message = format!("GIVEN {} WITH FULL AMMO", said.len());
            }
            Act::InfiniteAmmo => {
                let on = !INFINITE_AMMO.load(Ordering::Relaxed);
                INFINITE_AMMO.store(on, Ordering::Relaxed);
                self.message = if on { "INFINITE AMMO ON".into() } else { "INFINITE AMMO OFF".into() };
            }
            Act::GiveWeapon(i) => {
                self.message = game::give_weapon(g.unwrap(), &weapons::WEAPONS[i])
                    .unwrap_or_else(|e| format!("Weapon: {}", e.to_lowercase()));
            }
            Act::GiveItem(i) => {
                let (name, hash, slot, n) = ITEMS[i];
                self.message = game::give_root_item(g.unwrap(), hash, slot, n, name)
                    .unwrap_or_else(|e| format!("Item: {}", e.to_lowercase()));
            }
            Act::FillAmmo(n) => {
                self.message = game::fill_ammo(g.unwrap(), n).unwrap_or_else(|e| format!("Ammo: {}", e.to_lowercase()));
            }
            other => return Some(other),
        }
        None
    }
}
