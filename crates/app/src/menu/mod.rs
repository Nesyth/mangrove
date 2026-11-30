mod panel;
mod peds_tab;
mod player_tab;
mod settings_tab;
mod teleport_tab;
#[cfg(test)]
mod tests;
mod vehicles_tab;
mod weapons_tab;
mod world_tab;

use crate::*;
use mangrove_catalog::{paint, vehicles, weapons};
use mangrove_ui as ui;
use std::sync::atomic::Ordering;

pub(crate) const TABS: [&str; 7] = ["PLAYER", "VEHICLES", "WEAPONS", "PEDS", "WORLD", "TELEPORT", "SETTINGS"];

pub(crate) const PLAYER_TAB: usize = 0;

pub(crate) const VEHICLES_TAB: usize = 1;

pub(crate) const WEAPONS_TAB: usize = 2;

pub(crate) const PEDS_TAB: usize = 3;

pub(crate) const WORLD_TAB: usize = 4;

pub(crate) const TELEPORT_TAB: usize = 5;

pub(crate) const SETTINGS_TAB: usize = 6;

fn on_off(on: bool) -> &'static str {
    if on {
        "ON"
    } else {
        "OFF"
    }
}

fn soon(r: &mut Vec<(ui::Row, Act)>, labels: &[&str]) {
    if labels.is_empty() {
        return;
    }
    let shown = labels.len().min(3);
    let mut text = labels[..shown].join(", ");
    if labels.len() > shown {
        text.push_str(&format!(" +{}", labels.len() - shown));
    }
    r.push((ui::Row::off(text, "SOON"), Act::None));
}

pub(crate) fn active_options() -> Vec<String> {
    let flags: [(&str, &std::sync::atomic::AtomicBool); 16] = [
        ("NOCLIP", &FLY),
        ("GOD MODE", &GOD),
        ("NEVER WANTED", &NEVER_WANTED),
        ("SUPER JUMP", &SUPER_JUMP),
        ("SUPER RUN", &SUPER_RUN),
        ("FAST SWIM", &FAST_SWIM),
        ("MOON GRAVITY", &MOON_GRAVITY),
        ("INFINITE AMMO", &INFINITE_AMMO),
        ("MANDY REPLACES LUCIA", &MANDY_REPLACES_LUCIA),
        ("CLOTHES OFF", &CLOTHES_OFF),
        ("AUTO REPAIR", &AUTO_REPAIR),
        ("HORN BOOST", &HORN_BOOST),
        ("INFINITE FUEL", &INFINITE_FUEL),
        ("HITS LAUNCH TARGETS", &RAM_LAUNCH),
        ("RAINBOW PAINT", &RAINBOW_PAINT),
        ("FREEZE TIME", &FREEZE_TIME),
    ];
    let mut out: Vec<String> =
        flags.iter().filter(|(_, f)| f.load(Ordering::Relaxed)).map(|(n, _)| n.to_string()).collect();
    let step = TIME_SCALE_STEP.load(Ordering::Relaxed) % TIME_SCALES.len();
    if step != 0 {
        out.push(format!("SLOW MOTION {}", TIME_SCALES[step].1));
    }
    out
}

#[derive(Clone)]
pub(crate) enum Act {
    None,
    GiveSet(&'static [&'static str]),
    MenuCorner,
    MenuTheme,
    MenuKey,
    OpenSpawn(&'static str),
    OpenSpawnAnimals,
    SpawnModel(usize),
    CloneMe,
    SlowMotion,
    PedInSight,
    Open(Sub),
    Forward(f32, f32),
    Mark,
    To([f32; 3]),
    Cash(i64),
    Fly,
    Spawn(usize),
    God,
    Wanted(u32),
    NeverWanted,
    Weather(usize),
    Effect(&'static str, u64),
    Hour(u32),
    FreezeTime,
    VehicleSpeed(f32),
    GiveWeapon(usize),
    FillAmmo(u64),
    GiveItem(usize),
    RepairVehicle,
    AutoRepair,
    ToWaypoint,
    SuperJump,
    SuperRun,
    FastSwim,
    MoonGravity,
    InfiniteAmmo,
    MandyReplacesLucia,
    Clothes,
    PedClothes(usize),
    WearSetItem(usize),
    BringPed(usize),
    BecomePed(usize),
    BecomeCharacter(&'static str),
    BecomeModel(usize),
    WearOther(usize, usize),
    RestoreLook,
    RandomPerson,
    BackHome,
    UndressNearby,
    Paint(bool, usize),
    Finish(usize),
    RandomPaint,
    PartItem(usize, usize),
    RainbowPaint,
    HornBoost,
    RamLaunch,
    InfiniteFuel,
    DeleteMark(String),
}

pub(crate) const TIME_SCALES: [(f32, &str); 4] = [(1.0, "OFF"), (0.5, "1/2"), (0.25, "1/4"), (0.1, "1/10")];

pub(crate) static TIME_SCALE_STEP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub(crate) const EXPLOSIVES: [&str; 5] =
    ["DEEVER TECH GLR40", "FRAG GRENADE", "HAUNERS H-AT", "MOLOTOV", "STICKY BOMB"];

pub(crate) const ITEMS: [(&str, u32, u32, u64); 3] = [
    ("ZOMBIX (HEALTH)", 0x2d06_662e, 0xdfb3_5a06, 10),
    ("ADRENALINE", 0x11b5_2f05, 0xdfb3_5a06, 10),
    ("PARACHUTE", 0x0287_4ce7, 0xc4de_1c03, 1),
];

#[derive(Clone, PartialEq)]
pub(crate) enum Sub {
    Points,
    Groups,
    Places(String),
    Vehicles(Option<u8>),
    Wanted,
    Weather,
    Time,
    Weapons,
    Peds,
    Ped(usize),
    Wardrobe,
    Animals,
    Kinds,
    Models(&'static str),
    Wardrobes,
    OtherWardrobe(usize),
    Paint(bool),
    Finish,
    Part(usize),
}

pub(crate) struct Menu {
    pub(crate) tab: usize,
    pub(crate) stack: Vec<Sub>,
    pub(crate) cursor: usize,
    pub(crate) first: usize,
    pub(crate) message: String,
    pub(crate) status: String,
    pub(crate) places: Vec<Place>,
    pub(crate) query: String,
    pub(crate) info: Vec<(String, String)>,
    pub(crate) peds: Vec<game::Ped>,
    pub(crate) wardrobe: Vec<(game::SetItem, bool)>,
    pub(crate) makeable: Vec<game::Makeable>,
    pub(crate) wardrobes: Vec<game::Wardrobe>,
    pub(crate) spawning: bool,
}

impl Menu {
    pub(crate) fn new(tab: usize, places: Vec<Place>) -> Menu {
        Menu {
            tab,
            stack: Vec::new(),
            cursor: 0,
            first: 0,
            message: String::new(),
            status: String::new(),
            places,
            query: String::new(),
            info: Vec::new(),
            peds: Vec::new(),
            wardrobe: Vec::new(),
            makeable: Vec::new(),
            wardrobes: Vec::new(),
            spawning: false,
        }
    }
}

pub(crate) fn matches(name: &str, query: &str) -> bool {
    let n = name.to_uppercase();
    query.split_whitespace().all(|w| n.contains(&w.to_uppercase()))
}

impl Menu {
    pub(crate) fn searchable(&self) -> bool {
        false
    }

    pub(crate) fn groups(&self) -> Vec<(String, usize)> {
        let mut c: Vec<(String, usize)> = Vec::new();
        for p in &self.places {
            match c.iter_mut().find(|(n, _)| *n == p.group) {
                Some(e) => e.1 += 1,
                None => c.push((p.group.clone(), 1)),
            }
        }
        c.sort_by_key(|t| std::cmp::Reverse(t.1));
        c
    }

    pub(crate) fn rows(&self) -> Vec<(ui::Row, Act)> {
        let mut r: Vec<(ui::Row, Act)> = Vec::new();
        match self.stack.last() {
            None => match self.tab {
                PLAYER_TAB => self.player_tab_rows(&mut r),
                VEHICLES_TAB => self.vehicles_tab_rows(&mut r),
                WEAPONS_TAB => self.weapons_tab_rows(&mut r),
                PEDS_TAB => self.peds_tab_rows(&mut r),
                WORLD_TAB => self.world_tab_rows(&mut r),
                TELEPORT_TAB => self.teleport_tab_rows(&mut r),
                SETTINGS_TAB => self.settings_tab_rows(&mut r),
                _ => {}
            },
            Some(Sub::Points) => self.points_rows(&mut r),
            Some(Sub::Groups) => self.groups_rows(&mut r),
            Some(Sub::Places(g)) => self.places_rows(&mut r, g),
            Some(Sub::Vehicles(kind)) => self.vehicle_models_rows(&mut r, kind),
            Some(Sub::Wardrobe) => self.wardrobe_rows(&mut r),
            Some(Sub::Wardrobes) => self.wardrobes_rows(&mut r),
            Some(Sub::OtherWardrobe(i)) => self.other_wardrobe_rows(&mut r, i),
            Some(Sub::Peds) => self.peds_rows(&mut r),
            Some(Sub::Kinds) => self.kinds_rows(&mut r),
            Some(Sub::Models(kind)) => self.models_rows(&mut r, kind),
            Some(Sub::Animals) => self.animals_rows(&mut r),
            Some(Sub::Ped(i)) => self.ped_rows(&mut r, i),
            Some(Sub::Paint(true)) => self.primary_paint_rows(&mut r),
            Some(Sub::Part(k)) => self.part_rows(&mut r, k),
            Some(Sub::Paint(false)) => self.secondary_paint_rows(&mut r),
            Some(Sub::Finish) => self.finish_rows(&mut r),
            Some(Sub::Weather) => self.weather_rows(&mut r),
            Some(Sub::Weapons) => self.weapons_rows(&mut r),
            Some(Sub::Time) => self.time_rows(&mut r),
            Some(Sub::Wanted) => self.wanted_rows(&mut r),
        }
        r
    }

    pub(crate) fn crumb(&self) -> String {
        if self.stack.is_empty() {
            return String::new();
        }
        let mut s = TABS[self.tab].to_string();
        for sub in &self.stack {
            s.push_str("  ›  ");
            s.push_str(&match sub {
                Sub::Points => "SAVED POINTS".to_string(),
                Sub::Groups => "PLACES".to_string(),
                Sub::Places(g) => g.to_uppercase(),
                Sub::Vehicles(None) => "ALL".to_string(),
                Sub::Vehicles(Some(k)) => vehicles::KINDS[*k as usize].to_string(),
                Sub::Wanted => "WANTED LEVEL".to_string(),
                Sub::Weather => "WEATHER".to_string(),
                Sub::Time => "TIME OF DAY".to_string(),
                Sub::Weapons => "ALL WEAPONS".to_string(),
                Sub::Peds => "PEDS NEARBY".to_string(),
                Sub::Animals => "ANIMALS NEARBY".to_string(),
                Sub::Kinds => "ANIMALS".to_string(),
                Sub::Wardrobes => "OTHER CLOTHES".to_string(),
                Sub::OtherWardrobe(i) => self.wardrobes.get(*i).map_or("CLOTHES".to_string(), |w| w.label.clone()),
                Sub::Models(k) => k.to_string(),
                Sub::Wardrobe => "WARDROBE".to_string(),
                Sub::Paint(true) => "PRIMARY COLOUR".to_string(),
                Sub::Paint(false) => "SECONDARY COLOUR".to_string(),
                Sub::Finish => "PAINT FINISH".to_string(),
                Sub::Part(k) => paint::PARTS[*k].name.to_string(),
                Sub::Ped(i) => {
                    self.peds.get(*i).map_or("PED".to_string(), |p| format!("{} {:08X}", p.kind, p.model as u32))
                }
            });
        }
        s
    }

    pub(crate) fn selectable(rows: &[(ui::Row, Act)], i: usize) -> bool {
        rows.get(i).is_some_and(|(r, _)| !r.section)
    }

    pub(crate) fn settle(&mut self) {
        let rows = self.rows();
        if rows.is_empty() {
            self.cursor = 0;
            self.first = 0;
            return;
        }
        self.cursor = self.cursor.min(rows.len() - 1);
        if !Self::selectable(&rows, self.cursor) {
            if let Some(i) = (self.cursor..rows.len()).chain(0..self.cursor).find(|&i| Self::selectable(&rows, i)) {
                self.cursor = i;
            }
        }
        let first_row = if self.cursor > 0 && rows[self.cursor - 1].0.section { self.cursor - 1 } else { self.cursor };
        if first_row < self.first {
            self.first = first_row;
        }
        if self.cursor >= self.first + ui::VISIBLE_ROWS {
            self.first = self.cursor + 1 - ui::VISIBLE_ROWS;
        }
    }

    pub(crate) fn step(&mut self, by: isize) {
        let rows = self.rows();
        let n = rows.len() as isize;
        if n == 0 {
            return;
        }
        let mut i = self.cursor as isize;
        for _ in 0..n {
            i = (i + by.signum()).rem_euclid(n);
            if Self::selectable(&rows, i as usize) {
                break;
            }
        }
        if by.abs() > 1 {
            i = (self.cursor as isize + by).clamp(0, n - 1);
        }
        self.cursor = i as usize;
        self.settle();
    }

    pub(crate) fn tab(&mut self, by: isize) {
        self.tab = (self.tab as isize + by).rem_euclid(TABS.len() as isize) as usize;
        self.stack.clear();
        self.cursor = 0;
        self.first = 0;
        self.message.clear();
        self.settle();
    }

    pub(crate) fn back(&mut self) {
        self.message.clear();
        if !self.query.is_empty() {
            self.query.pop();
            self.cursor = 0;
            self.first = 0;
            self.settle();
            return;
        }
        self.stack.pop();
        self.cursor = 0;
        self.first = 0;
        self.settle();
    }

    pub(crate) fn open(&mut self, s: Sub) {
        self.query.clear();
        self.stack.push(s);
        self.cursor = 0;
        self.first = 0;
        self.message.clear();
        self.settle();
    }

    pub(crate) fn pick(&mut self, g: Option<&Game>) {
        let rows = self.rows();
        let Some((row, act)) = rows.get(self.cursor) else {
            return;
        };
        if !row.section {
            log(&format!("menu: {} [{}]", row.label, row.value));
        }
        if !row.enabled {
            if !row.value.is_empty() {
                self.message = format!("{}: {}", row.label, row.value.to_lowercase());
            }
            return;
        }
        self.run(act.clone(), g);
    }

    pub(crate) fn run(&mut self, act: Act, g: Option<&Game>) {
        let needs_game = matches!(
            act,
            Act::Forward(..)
                | Act::Mark
                | Act::To(_)
                | Act::Cash(_)
                | Act::Fly
                | Act::Spawn(_)
                | Act::God
                | Act::Wanted(_)
                | Act::Effect(..)
                | Act::NeverWanted
                | Act::Weather(_)
                | Act::Hour(_)
                | Act::FreezeTime
                | Act::VehicleSpeed(_)
                | Act::GiveWeapon(_)
                | Act::FillAmmo(_)
                | Act::GiveItem(_)
                | Act::RepairVehicle
                | Act::Paint(..)
                | Act::Finish(_)
                | Act::RandomPaint
                | Act::AutoRepair
                | Act::ToWaypoint
                | Act::SuperJump
                | Act::SuperRun
                | Act::FastSwim
                | Act::MoonGravity
                | Act::InfiniteAmmo
                | Act::GiveSet(_)
                | Act::SpawnModel(_)
                | Act::CloneMe
                | Act::SlowMotion
        );
        if needs_game && g.is_none() {
            self.message = "The game is not running".into();
            return;
        }
        let Some(act) = self.run_player(act, g) else { return };
        let Some(act) = self.run_vehicles(act, g) else { return };
        let Some(act) = self.run_weapons(act, g) else { return };
        let Some(act) = self.run_peds(act, g) else { return };
        let Some(act) = self.run_world(act, g) else { return };
        let Some(act) = self.run_teleport(act, g) else { return };
        let Some(act) = self.run_settings(act, g) else { return };
        match act {
            Act::None => {}
            Act::Open(s) => self.open(s),
            _ => {}
        }
    }

    pub(crate) fn view(&self) -> ui::View {
        ui::View {
            tabs: TABS.to_vec(),
            tab: self.tab,
            corner: MENU_CORNER.load(Ordering::Relaxed) as usize % 4,
            input: keys::last_input(),
            crumb: self.crumb(),
            rows: self.rows().into_iter().map(|(r, _)| r).collect(),
            cursor: self.cursor,
            first: self.first,
            message: self.message.clone(),
            search: None,
            panel: self.panel(),
        }
    }
}
