use super::*;
use mangrove_ui::Row;

impl Menu {
    pub(super) fn peds_tab_rows(&self, r: &mut Vec<(Row, Act)>) {
        r.push((Row::section("PICK A PED"), Act::None));
        r.push((Row::item("THE PED YOU LOOK AT", "›"), Act::PedInSight));
        r.push((Row::item("PEDS NEARBY", "›"), Act::Open(Sub::Peds)));
        r.push((Row::item("ANIMALS NEARBY", "›"), Act::Open(Sub::Animals)));
        r.push((Row::section("EVERYONE NEARBY"), Act::None));
        r.push((Row::item("UNDRESS PEDS NEARBY", ""), Act::UndressNearby));
        soon(r, &["DELETE PEDS NEARBY", "KILL PEDS NEARBY", "RIOT"]);
        r.push((Row::section("NEW PEDS"), Act::None));
        r.push((Row::item("CLONE ME", ""), Act::CloneMe));
        r.push((Row::item("SPAWN A PERSON", "›"), Act::OpenSpawn("PERSON")));
        r.push((Row::item("SPAWN AN ANIMAL", "›"), Act::OpenSpawnAnimals));
        soon(r, &["BODYGUARDS", "SPECTATE A PED"]);
    }

    pub(super) fn peds_rows(&self, r: &mut Vec<(Row, Act)>) {
        r.push((Row::section("PICK ONE: BECOME IT, CLOTHES, BRING"), Act::None));
        if self.peds.is_empty() {
            r.push((Row::item("NO PEDS WITHIN 50 M", ""), Act::None));
        }
        for (i, p) in self.peds.iter().enumerate() {
            r.push((
                Row::item(format!("{} {:08X}", p.kind, p.model as u32), format!("{:.0} M ›", p.distance)),
                Act::Open(Sub::Ped(i)),
            ));
        }
    }

    pub(super) fn kinds_rows(&self, r: &mut Vec<(Row, Act)>) {
        r.push((Row::section("ANIMALS"), Act::None));
        let mut kinds: Vec<(&'static str, usize)> = Vec::new();
        for m in self.makeable.iter().filter(|m| m.kind != "PERSON") {
            match kinds.iter_mut().find(|(k, _)| *k == m.kind) {
                Some(k) => k.1 += 1,
                None => kinds.push((m.kind, 1)),
            }
        }
        if kinds.is_empty() {
            r.push((Row::item("NO ANIMALS IN THE GAME'S LIST", ""), Act::None));
        }
        for (k, n) in kinds {
            r.push((Row::item(k, format!("{n} ›")), Act::Open(Sub::Models(k))));
        }
    }

    pub(super) fn models_rows(&self, r: &mut Vec<(Row, Act)>, kind: &&'static str) {
        let kind = *kind;
        r.push((Row::section("PICK ONE"), Act::None));
        let mut n = 0;
        for (i, m) in self.makeable.iter().enumerate().filter(|(_, m)| m.kind == kind) {
            n += 1;
            let act = if self.spawning { Act::SpawnModel(i) } else { Act::BecomeModel(i) };
            r.push((Row::item(format!("{kind} {n:03} {:08X}", m.model as u32), ""), act));
        }
        if n == 0 {
            r.push((Row::item("NONE IN THE GAME'S LIST", ""), Act::None));
        }
    }

    pub(super) fn animals_rows(&self, r: &mut Vec<(Row, Act)>) {
        r.push((Row::section("PICK ONE"), Act::None));
        if self.peds.is_empty() {
            r.push((Row::item("NO ANIMALS WITHIN 400 M", ""), Act::None));
        }
        for (i, p) in self.peds.iter().enumerate() {
            r.push((
                Row::item(format!("{} {:08X}", p.kind, p.model as u32), format!("{:.0} M", p.distance)),
                Act::BecomePed(i),
            ));
        }
    }

    pub(super) fn ped_rows(&self, r: &mut Vec<(Row, Act)>, i: &usize) {
        let i = *i;
        r.push((Row::section("EDIT PED"), Act::None));
        r.push((Row::item("CLOTHES OFF / BACK ON", ""), Act::PedClothes(i)));
        r.push((Row::item("BRING TO ME", ""), Act::BringPed(i)));
        r.push((Row::item("BECOME THIS PED", ""), Act::BecomePed(i)));
    }

    pub(super) fn run_peds(&mut self, act: Act, g: Option<&Game>) -> Option<Act> {
        match act {
            Act::RandomPerson => {
                self.message = match g {
                    Some(g) => game::become_random_person(g).unwrap_or_else(|e| e),
                    None => "NO GAME".into(),
                };
            }
            Act::OpenSpawnAnimals => {
                if self.makeable.is_empty() {
                    self.makeable = g.map(game::makeable_models).unwrap_or_default();
                }
                self.spawning = true;
                self.open(Sub::Kinds);
            }
            Act::SpawnModel(i) => {
                self.message = match self.makeable.get(i) {
                    Some(m) => game::spawn_model(g.unwrap(), m.key, m.model).unwrap_or_else(|e| e),
                    None => "THAT MODEL IS GONE".into(),
                };
            }
            Act::CloneMe => self.message = game::clone_me(g.unwrap()).unwrap_or_else(|e| e),
            Act::Open(Sub::Kinds) => {
                self.spawning = false;
                self.makeable = g.map(game::makeable_models).unwrap_or_default();
                self.open(Sub::Kinds);
            }
            Act::Open(Sub::Models(k)) => {
                if !self.spawning || self.stack.last() != Some(&Sub::Kinds) {
                    self.spawning = self.spawning && self.stack.last() == Some(&Sub::Kinds);
                }
                if self.makeable.is_empty() {
                    self.makeable = g.map(game::makeable_models).unwrap_or_default();
                }
                self.open(Sub::Models(k));
            }
            Act::BecomeModel(i) => {
                self.message = match (g, self.makeable.get(i)) {
                    (Some(g), Some(m)) => game::become_key(g, m.key, m.model).unwrap_or_else(|e| e),
                    _ => "NO GAME".into(),
                };
            }
            Act::Open(Sub::Animals) => {
                self.peds = g
                    .map(|g| {
                        nearby_peds(g, 400.0).into_iter().filter(|p| game::is_animal(g, p.entity)).take(40).collect()
                    })
                    .unwrap_or_default();
                self.open(Sub::Animals);
            }
            Act::PedInSight => match g.and_then(|g| game::ped_in_sight(g, 120.0)) {
                Some(p) => {
                    self.peds = vec![p];
                    self.open(Sub::Ped(0));
                }
                None => self.message = "NO PED IN YOUR SIGHT, TURN THE CAMERA ONTO ONE".into(),
            },
            Act::Open(Sub::Peds) => {
                self.peds = g.map(|g| nearby_peds(g, 50.0).into_iter().take(30).collect()).unwrap_or_default();
                self.open(Sub::Peds);
            }
            Act::PedClothes(i) => {
                self.message = match (g, self.peds.get(i)) {
                    (Some(g), Some(p)) => game::toggle_ped_clothes(g, p).unwrap_or_else(|e| e),
                    _ => "THAT PED IS GONE".into(),
                };
            }
            Act::BringPed(i) => {
                self.message = match (g, self.peds.get(i)) {
                    (Some(g), Some(p)) => game::bring_ped(g, p.entity).unwrap_or_else(|e| e),
                    _ => "THAT PED IS GONE".into(),
                };
            }
            Act::BecomePed(i) => {
                self.message = match (g, self.peds.get(i)) {
                    (Some(g), Some(p)) => game::become_ped(g, p.entity).unwrap_or_else(|e| e),
                    _ => "THAT PED IS GONE".into(),
                };
            }
            Act::UndressNearby => {
                self.message = match g {
                    Some(g) => game::undress_all_nearby(g, 30.0).unwrap_or_else(|e| e),
                    None => "NO GAME".into(),
                };
            }
            other => return Some(other),
        }
        None
    }
}
