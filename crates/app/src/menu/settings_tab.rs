use super::*;
use mangrove_ui::Row;

impl Menu {
    pub(super) fn settings_tab_rows(&self, r: &mut Vec<(Row, Act)>) {
        r.push((Row::section("MENU"), Act::None));
        r.push((
            Row::item("COLOURS", ui::THEMES[MENU_THEME.load(Ordering::Relaxed) as usize % ui::THEMES.len()].0),
            Act::MenuTheme,
        ));
        r.push((
            Row::item("MENU KEY", MENU_KEYS[MENU_KEY.load(Ordering::Relaxed) as usize % MENU_KEYS.len()].1),
            Act::MenuKey,
        ));
        r.push((
            Row::item("POSITION", CORNERS[MENU_CORNER.load(Ordering::Relaxed) as usize % CORNERS.len()]),
            Act::MenuCorner,
        ));
        r.push((Row::section("ABOUT"), Act::None));
        r.push((Row::item("VERSION", "1.0"), Act::None));
        r.push((Row::item("MADE BY", "NESYTH"), Act::None));
    }

    pub(super) fn run_settings(&mut self, act: Act, _g: Option<&Game>) -> Option<Act> {
        match act {
            Act::MenuCorner => {
                let v = (MENU_CORNER.load(Ordering::Relaxed) + 1) % CORNERS.len() as u32;
                MENU_CORNER.store(v, Ordering::Relaxed);
                self.message = format!("MENU: {}", CORNERS[v as usize]);
            }
            Act::MenuTheme => {
                let v = (MENU_THEME.load(Ordering::Relaxed) + 1) % ui::THEMES.len() as u32;
                MENU_THEME.store(v, Ordering::Relaxed);
                ui::set_theme(v as usize);
                self.message = format!("COLOURS: {}", ui::THEMES[v as usize].0);
            }
            Act::MenuKey => {
                let v = (MENU_KEY.load(Ordering::Relaxed) + 1) % MENU_KEYS.len() as u32;
                MENU_KEY.store(v, Ordering::Relaxed);
                self.message = format!("THE MENU OPENS WITH {} NOW", MENU_KEYS[v as usize].1);
            }
            other => return Some(other),
        }
        None
    }
}
