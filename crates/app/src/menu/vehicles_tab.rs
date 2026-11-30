use super::*;
use mangrove_ui::Row;

impl Menu {
    pub(super) fn vehicles_tab_rows(&self, r: &mut Vec<(Row, Act)>) {
        r.push((Row::section("SPAWN AND GET IN"), Act::None));
        r.push((
            Row::item("SEARCH ALL VEHICLES", format!("{} ›", vehicles::MODELS.len())),
            Act::Open(Sub::Vehicles(None)),
        ));
        for (k, name) in vehicles::KINDS.iter().enumerate() {
            let n = vehicles::MODELS.iter().filter(|m| m.kind as usize == k).count();
            if n > 0 {
                r.push((Row::item(*name, format!("{n} ›")), Act::Open(Sub::Vehicles(Some(k as u8)))));
            }
        }
        r.push((Row::section("THE VEHICLE YOU ARE IN"), Act::None));
        r.push((Row::item("AUTO REPAIR", on_off(AUTO_REPAIR.load(Ordering::Relaxed))), Act::AutoRepair));
        r.push((Row::item("REPAIR NOW", ""), Act::RepairVehicle));
        r.push((Row::item("BOOST", ""), Act::VehicleSpeed(100.0 / 3.6)));
        r.push((Row::item("BIG BOOST", ""), Act::VehicleSpeed(250.0 / 3.6)));
        r.push((Row::item("HORN BOOST", on_off(HORN_BOOST.load(Ordering::Relaxed))), Act::HornBoost));
        r.push((Row::item("STOP DEAD", ""), Act::VehicleSpeed(0.0)));
        r.push((Row::item("INFINITE FUEL", on_off(INFINITE_FUEL.load(Ordering::Relaxed))), Act::InfiniteFuel));
        r.push((Row::item("HITS LAUNCH TARGETS", on_off(RAM_LAUNCH.load(Ordering::Relaxed))), Act::RamLaunch));
        soon(r, &["DRIVE ON WATER", "INFINITE NITROUS", "INVISIBLE VEHICLE", "NO COLLISION", "SEATBELT"]);
        r.push((Row::section("CUSTOMIZE"), Act::None));
        r.push((Row::item("PRIMARY COLOUR", format!("{} ›", paint::PRIMARY.len())), Act::Open(Sub::Paint(true))));
        r.push((Row::item("SECONDARY COLOUR", format!("{} ›", paint::SECONDARY.len())), Act::Open(Sub::Paint(false))));
        r.push((Row::item("PAINT FINISH", format!("{} ›", paint::FINISH.len())), Act::Open(Sub::Finish)));
        let game_now = find_game();
        for (k, part) in paint::PARTS.iter().enumerate() {
            let n = game_now.as_ref().map_or(0, |g| game::catalog_items(g, part.kinds[0]).len());
            r.push((Row::item(part.row, format!("{n} ›")), Act::Open(Sub::Part(k))));
        }
        r.push((Row::item("RANDOM PAINT", ""), Act::RandomPaint));
        r.push((Row::item("RAINBOW PAINT", on_off(RAINBOW_PAINT.load(Ordering::Relaxed))), Act::RainbowPaint));
        soon(r, &["PEARL", "WHEEL COLOUR", "PLATE TEXT", "PERFORMANCE PARTS"]);
    }

    pub(super) fn vehicle_models_rows(&self, r: &mut Vec<(Row, Act)>, kind: &Option<u8>) {
        for (i, m) in vehicles::MODELS.iter().enumerate() {
            if kind.is_none_or(|k| m.kind == k) && matches(m.name, &self.query) {
                let tag = if kind.is_none() { vehicles::KINDS[m.kind as usize] } else { "" };
                r.push((Row::item(m.name, tag), Act::Spawn(i)));
            }
        }
        if r.is_empty() {
            r.push((Row::off("NO VEHICLE MATCHES", "⌫ CLEARS"), Act::None));
        }
    }

    pub(super) fn primary_paint_rows(&self, r: &mut Vec<(Row, Act)>) {
        for (i, c) in paint::PRIMARY.iter().enumerate() {
            r.push((Row::colour(c.name, "", c.rgb), Act::Paint(true, i)));
        }
    }

    pub(super) fn part_rows(&self, r: &mut Vec<(Row, Act)>, k: &usize) {
        let part = &paint::PARTS[*k];
        let n = find_game().map_or(0, |g| game::catalog_items(&g, part.kinds[0]).len());
        if n == 0 {
            r.push((Row::off("NOTHING FOUND IN THE GAME'S CATALOG", ""), Act::None));
        }
        for i in 0..n {
            r.push((Row::item(format!("{} {}", part.name, i + 1), ""), Act::PartItem(*k, i)));
        }
    }

    pub(super) fn secondary_paint_rows(&self, r: &mut Vec<(Row, Act)>) {
        for i in 0..paint::SECONDARY.len() {
            r.push((Row::item(format!("SECONDARY COLOUR {}", i + 1), ""), Act::Paint(false, i)));
        }
    }

    pub(super) fn finish_rows(&self, r: &mut Vec<(Row, Act)>) {
        for i in 0..paint::FINISH.len() {
            r.push((Row::item(format!("PAINT FINISH {}", i + 1), ""), Act::Finish(i)));
        }
    }

    pub(super) fn run_vehicles(&mut self, act: Act, g: Option<&Game>) -> Option<Act> {
        match act {
            Act::OpenSpawn(kind) => {
                if self.makeable.is_empty() {
                    self.makeable = g.map(game::makeable_models).unwrap_or_default();
                }
                self.spawning = true;
                self.open(Sub::Models(kind));
            }
            Act::Spawn(i) => {
                self.message = spawn(g.unwrap(), &vehicles::MODELS[i]);
                if self.message.ends_with("GO") {
                    OPEN.store(false, Ordering::Relaxed);
                }
            }
            Act::VehicleSpeed(s) => self.message = vehicle_speed(g.unwrap(), s),
            Act::RepairVehicle => {
                let g = g.unwrap();
                self.message = match body(g) {
                    Some(b) if b.vehicle => match game::repair_vehicle(g, b.at) {
                        Ok(()) => "VEHICLE REPAIRED".into(),
                        Err(e) => format!("Repair: {}", e.to_lowercase()),
                    },
                    _ => "GET IN A VEHICLE FIRST".into(),
                };
            }
            Act::Paint(primary, i) => {
                let g = g.unwrap();
                let (item, name) = if primary {
                    (paint::PRIMARY[i].item, paint::PRIMARY[i].name.to_string())
                } else {
                    (paint::SECONDARY[i], format!("SECONDARY COLOUR {}", i + 1))
                };
                self.message = match body(g) {
                    Some(b) if b.vehicle => match game::add_vehicle_item(g, b.at, item) {
                        Ok(()) => format!("PAINTED: {name}"),
                        Err(e) => format!("Paint: {}", e.to_lowercase()),
                    },
                    _ => "GET IN A VEHICLE FIRST".into(),
                };
            }
            Act::PartItem(k, i) => {
                let g = g.unwrap();
                let part = &paint::PARTS[k];
                self.message = match body(g) {
                    Some(b) if b.vehicle => {
                        let mut done = 0;
                        let mut err = String::new();
                        for &kind in part.kinds {
                            let items = game::catalog_items(g, kind);
                            if let Some(&item) = items.get(i) {
                                match game::add_vehicle_item(g, b.at, item) {
                                    Ok(()) => done += 1,
                                    Err(e) => err = e,
                                }
                            }
                        }
                        if done > 0 {
                            format!("{} {}", part.name, i + 1)
                        } else {
                            format!("{}: {}", part.name, err.to_lowercase())
                        }
                    }
                    _ => "GET IN A VEHICLE FIRST".into(),
                };
            }
            Act::Finish(i) => {
                let g = g.unwrap();
                self.message = match body(g) {
                    Some(b) if b.vehicle => match game::add_vehicle_item(g, b.at, paint::FINISH[i]) {
                        Ok(()) => format!("PAINT FINISH {}", i + 1),
                        Err(e) => format!("Paint: {}", e.to_lowercase()),
                    },
                    _ => "GET IN A VEHICLE FIRST".into(),
                };
            }
            Act::RandomPaint => {
                let g = g.unwrap();
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(7, |d| d.as_nanos() as usize);
                let a = seed % paint::PRIMARY.len();
                let b = (seed / 7919) % paint::SECONDARY.len();
                self.message = match body(g) {
                    Some(v) if v.vehicle => {
                        match game::add_vehicle_item(g, v.at, paint::PRIMARY[a].item)
                            .and_then(|_| game::add_vehicle_item(g, v.at, paint::SECONDARY[b]))
                        {
                            Ok(()) => {
                                format!("PAINTED: {} + SECONDARY {}", paint::PRIMARY[a].name, b + 1)
                            }
                            Err(e) => format!("Paint: {}", e.to_lowercase()),
                        }
                    }
                    _ => "GET IN A VEHICLE FIRST".into(),
                };
            }
            Act::InfiniteFuel => {
                let on = !INFINITE_FUEL.load(Ordering::Relaxed);
                INFINITE_FUEL.store(on, Ordering::Relaxed);
                self.message = if on { "INFINITE FUEL ON".into() } else { "INFINITE FUEL OFF".into() };
            }
            Act::RamLaunch => {
                let on = !RAM_LAUNCH.load(Ordering::Relaxed);
                RAM_LAUNCH.store(on, Ordering::Relaxed);
                self.message = if on { "HITS LAUNCH TARGETS ON".into() } else { "HITS LAUNCH TARGETS OFF".into() };
            }
            Act::HornBoost => {
                let on = !HORN_BOOST.load(Ordering::Relaxed);
                HORN_BOOST.store(on, Ordering::Relaxed);
                self.message =
                    if on { "HORN BOOST ON, HOLD E OR CLICK THE LEFT STICK".into() } else { "HORN BOOST OFF".into() };
            }
            Act::RainbowPaint => {
                let on = !RAINBOW_PAINT.load(Ordering::Relaxed);
                RAINBOW_PAINT.store(on, Ordering::Relaxed);
                self.message = if on { "RAINBOW PAINT ON".into() } else { "RAINBOW PAINT OFF".into() };
            }
            Act::AutoRepair => {
                let on = !AUTO_REPAIR.load(Ordering::Relaxed);
                AUTO_REPAIR.store(on, Ordering::Relaxed);
                self.message = if on { "AUTO REPAIR ON".into() } else { "AUTO REPAIR OFF".into() };
            }
            other => return Some(other),
        }
        None
    }
}
