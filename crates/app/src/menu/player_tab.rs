use super::*;
use mangrove_ui::Row;

impl Menu {
    pub(super) fn player_tab_rows(&self, r: &mut Vec<(Row, Act)>) {
        r.push((Row::section("ABILITIES"), Act::None));
        let fly = FLY.load(Ordering::Relaxed);
        r.push((Row::item("NOCLIP", on_off(fly)), Act::Fly));
        r.push((Row::item("GOD MODE", on_off(GOD.load(Ordering::Relaxed))), Act::God));
        r.push((
            Row::item("HEALTH, ARMOR AND REPAIR", ""),
            Act::Effect("HEALTH, ARMOR AND REPAIR", game::EFFECT_HEALTH_ARMOR),
        ));
        r.push((Row::item("NEVER WANTED", on_off(NEVER_WANTED.load(Ordering::Relaxed))), Act::NeverWanted));
        r.push((Row::item("SUPER JUMP", on_off(SUPER_JUMP.load(Ordering::Relaxed))), Act::SuperJump));
        r.push((Row::item("SUPER RUN", on_off(SUPER_RUN.load(Ordering::Relaxed))), Act::SuperRun));
        r.push((Row::item("FAST SWIM", on_off(FAST_SWIM.load(Ordering::Relaxed))), Act::FastSwim));

        r.push((Row::item("WANTED LEVEL", "›"), Act::Open(Sub::Wanted)));
        soon(r, &["INFINITE FOCUS", "INFINITE STAMINA", "INVISIBLE", "NO RAGDOLL"]);
        r.push((Row::section("MONEY"), Act::None));
        for amount in [10_000i64, 100_000, 1_000_000, 10_000_000] {
            r.push((Row::item(format!("ADD ${}", thousands(amount)), ""), Act::Cash(amount)));
        }
        r.push((Row::section("CHARACTER"), Act::None));
        if game::switched() {
            r.push((Row::item("BACK TO YOURSELF", ""), Act::BackHome));
        }
        r.push((Row::item("BECOME BRIAN", ""), Act::BecomeCharacter("BRIAN")));
        r.push((Row::item("BECOME JASON", ""), Act::BecomeCharacter("JASON")));
        r.push((Row::item("BECOME LUCIA", ""), Act::BecomeCharacter("LUCIA")));
        r.push((Row::item("BECOME MANDY", ""), Act::BecomeCharacter("MANDY")));
        r.push((Row::item("BECOME ANY PERSON", "›"), Act::Open(Sub::Models("PERSON"))));
        r.push((Row::item("BECOME A RANDOM PERSON", ""), Act::RandomPerson));
        r.push((Row::item("BECOME AN ANIMAL", "›"), Act::Open(Sub::Kinds)));
        r.push((
            Row::item("MANDY REPLACES LUCIA", on_off(MANDY_REPLACES_LUCIA.load(Ordering::Relaxed))),
            Act::MandyReplacesLucia,
        ));
        r.push((Row::section("LOOK"), Act::None));
        r.push((Row::item("CLOTHES OFF", on_off(CLOTHES_OFF.load(Ordering::Relaxed))), Act::Clothes));
        r.push((Row::item("OTHER CHARACTERS' CLOTHES", "›"), Act::Open(Sub::Wardrobes)));
        r.push((Row::item("RESTORE MY LOOK", ""), Act::RestoreLook));
        r.push((Row::item("WARDROBE", "›"), Act::Open(Sub::Wardrobe)));
        soon(r, &["ANIMATIONS", "DRUNK", "TATTOOS", "WALKING STYLE"]);
    }

    pub(super) fn wardrobe_rows(&self, r: &mut Vec<(Row, Act)>) {
        let ready = self.wardrobe.iter().filter(|(_, ok)| *ok).count();
        r.push((Row::section(format!("{ready} OF {} READY", self.wardrobe.len())), Act::None));
        if self.wardrobe.is_empty() {
            r.push((Row::item("NO WARDROBE FOR THIS MODEL", ""), Act::None));
        }
        for (i, (w, ok)) in self.wardrobe.iter().enumerate() {
            let tag = match (ok, w.flags & 1 != 0) {
                (true, true) => "BASE",
                (true, false) => "",
                (false, _) => "NOT LOADED",
            };
            r.push((Row::item(format!("PIECE {:03} {:08X}", i + 1, w.key), tag), Act::WearSetItem(i)));
        }
    }

    pub(super) fn wardrobes_rows(&self, r: &mut Vec<(Row, Act)>) {
        r.push((Row::section("CLOTHES THE GAME HAS LOADED"), Act::None));
        if self.wardrobes.is_empty() {
            r.push((Row::item("NO OTHER WARDROBE LOADED", ""), Act::None));
        }
        for (i, w) in self.wardrobes.iter().enumerate() {
            r.push((Row::item(w.label.clone(), format!("{} ›", w.items.len())), Act::Open(Sub::OtherWardrobe(i))));
        }
    }

    pub(super) fn other_wardrobe_rows(&self, r: &mut Vec<(Row, Act)>, i: &usize) {
        let i = *i;
        r.push((Row::section("PICK A PIECE"), Act::None));
        if let Some(w) = self.wardrobes.get(i) {
            for (j, item) in w.items.iter().enumerate() {
                let tag = if item.flags & 1 != 0 { "BASE" } else { "" };
                r.push((Row::item(format!("PIECE {:03} {:08X}", j + 1, item.key), tag), Act::WearOther(i, j)));
            }
        }
    }

    pub(super) fn wanted_rows(&self, r: &mut Vec<(Row, Act)>) {
        r.push((Row::section("WANTED LEVEL"), Act::None));
        r.push((Row::item("CLEAR WANTED LEVEL", ""), Act::Wanted(0)));
        for n in 1..=6u32 {
            r.push((
                Row::item(format!("{n} {}", if n == 1 { "STAR" } else { "STARS" }), "★".repeat(n as usize)),
                Act::Wanted(n),
            ));
        }
    }

    pub(super) fn run_player(&mut self, act: Act, g: Option<&Game>) -> Option<Act> {
        match act {
            Act::Open(Sub::Wardrobe) => {
                self.wardrobe =
                    g.and_then(|g| entity_of(g).map(|e| game::character_wardrobe(g, e))).unwrap_or_default();
                self.open(Sub::Wardrobe);
            }
            Act::WearSetItem(i) => {
                self.message = match (g, self.wardrobe.get(i)) {
                    (Some(g), Some((w, _))) => game::wear_set_item(g, w.key).unwrap_or_else(|e| e),
                    _ => "NO GAME".into(),
                };
            }
            Act::Open(Sub::Wardrobes) => {
                self.wardrobes = g.map(game::other_wardrobes).unwrap_or_default();
                self.open(Sub::Wardrobes);
            }
            Act::WearOther(i, j) => {
                self.message = match (g, self.wardrobes.get(i).and_then(|w| w.items.get(j).map(|it| (w.model, it.key))))
                {
                    (Some(g), Some((model, key))) => {
                        game::wear_character_outfits(g, model, &[key]).unwrap_or_else(|e| e)
                    }
                    _ => "NO GAME".into(),
                };
            }
            Act::RestoreLook => {
                self.message = match g {
                    Some(g) => game::restore_look(g).unwrap_or_else(|e| e),
                    None => "NO GAME".into(),
                };
            }
            Act::BecomeCharacter(name) => {
                if name == "LUCIA" && MANDY_REPLACES_LUCIA.swap(false, Ordering::Relaxed) {
                    save_settings();
                }
                self.message = match g {
                    Some(g) => game::become_character(g, name).unwrap_or_else(|e| e),
                    None => "NO GAME".into(),
                };
            }
            Act::BackHome => {
                self.message = match g {
                    Some(g) => game::back_home(g).unwrap_or_else(|e| e),
                    None => "NO GAME".into(),
                };
            }
            Act::SuperJump => {
                let on = !SUPER_JUMP.load(Ordering::Relaxed);
                SUPER_JUMP.store(on, Ordering::Relaxed);
                self.message = if on { "SUPER JUMP ON".into() } else { "SUPER JUMP OFF".into() };
            }
            Act::SuperRun => {
                let on = !SUPER_RUN.load(Ordering::Relaxed);
                SUPER_RUN.store(on, Ordering::Relaxed);
                self.message = if on { "SUPER RUN ON".into() } else { "SUPER RUN OFF".into() };
            }
            Act::FastSwim => {
                let on = !FAST_SWIM.load(Ordering::Relaxed);
                FAST_SWIM.store(on, Ordering::Relaxed);
                self.message = if on { "FAST SWIM ON".into() } else { "FAST SWIM OFF".into() };
            }
            Act::MoonGravity => {
                let on = !MOON_GRAVITY.load(Ordering::Relaxed);
                MOON_GRAVITY.store(on, Ordering::Relaxed);
                self.message = if on { "MOON GRAVITY ON".into() } else { "MOON GRAVITY OFF".into() };
            }
            Act::Cash(n) => self.message = add_cash(g.unwrap(), n),
            Act::God => {
                let on = !GOD.load(Ordering::Relaxed);
                GOD.store(on, Ordering::Relaxed);
                self.message = if on { "GOD MODE ON".into() } else { "GOD MODE OFF".into() };
            }
            Act::Clothes => {
                let Some(g) = g else {
                    self.message = "NO GAME".into();
                    return None;
                };
                let off = !game::clothes_are_off(g);
                let r = if off { game::clothes_off(g) } else { game::clothes_on(g) };
                CLOTHES_OFF.store(game::clothes_are_off(g), Ordering::Relaxed);
                self.message = r.unwrap_or_else(|e| e);
            }
            Act::MandyReplacesLucia => {
                let on = !MANDY_REPLACES_LUCIA.load(Ordering::Relaxed);
                MANDY_REPLACES_LUCIA.store(on, Ordering::Relaxed);
                save_settings();
                if let Some(g) = g {
                    let _ = game::restore_model(g, LUCIA_MODEL);
                }
                self.message = if on {
                    "ON, WHEN YOU ARE LUCIA YOU BECOME MANDY".into()
                } else {
                    "OFF, BECOME LUCIA TO GO BACK".into()
                };
            }
            Act::NeverWanted => {
                let on = !NEVER_WANTED.load(Ordering::Relaxed);
                NEVER_WANTED.store(on, Ordering::Relaxed);
                self.message = if on { "NEVER WANTED ON".into() } else { "NEVER WANTED OFF".into() };
            }
            Act::Wanted(n) => {
                let g = g.unwrap();
                if n > 0 && NEVER_WANTED.swap(false, Ordering::Relaxed) {
                    game::never_wanted(g, false);
                }
                self.message = match game::set_wanted(g, n) {
                    Ok(()) if n == 0 => "WANTED LEVEL CLEARED".into(),
                    Ok(()) => format!("WANTED LEVEL {n} {}", "★".repeat(n as usize)),
                    Err(e) => format!("Wanted level: {e}"),
                };
                log(&format!("wanted {n}: {} (now {:?})", self.message, game::wanted_level(g)));
            }
            Act::Fly => {
                let on = !FLY.load(Ordering::Relaxed);
                FLY.store(on, Ordering::Relaxed);
                if on {
                    OPEN.store(false, Ordering::Relaxed);
                }
                self.message =
                    if on { "FLYING, WASD OR NUMPAD TO MOVE".into() } else { "LANDING: YOU FALL FROM HERE".into() };
            }
            other => return Some(other),
        }
        None
    }
}
