use super::*;
use mangrove_ui::Row;

impl Menu {
    pub(super) fn teleport_tab_rows(&self, r: &mut Vec<(Row, Act)>) {
        r.push((Row::section("GO TO"), Act::None));
        r.push((Row::item("MAP DESTINATION (GPS)", ""), Act::ToWaypoint));
        r.push((Row::item("PLACES", format!("{} ›", self.places.len())), Act::Open(Sub::Groups)));
        r.push((Row::item("SAVED POINTS", format!("{} ›", marks().len())), Act::Open(Sub::Points)));
        r.push((Row::item("SAVE THIS SPOT", ""), Act::Mark));
        r.push((Row::section("NUDGE"), Act::None));
        r.push((Row::item("FORWARD 10 M", ""), Act::Forward(10.0, 0.5)));
        r.push((Row::item("FORWARD 50 M", ""), Act::Forward(50.0, 0.5)));
        r.push((Row::item("UP 20 M", ""), Act::Forward(0.0, 20.0)));
        r.push((Row::item("UP 200 M", ""), Act::Forward(0.0, 200.0)));
    }

    pub(super) fn points_rows(&self, r: &mut Vec<(Row, Act)>) {
        let m = marks();
        if m.is_empty() {
            r.push((Row::off("NO POINTS YET", ""), Act::None));
        }
        for (n, p) in &m {
            r.push((Row::item(n.to_uppercase(), ""), Act::To(*p)));
        }
        if !m.is_empty() {
            r.push((Row::section("DELETE"), Act::None));
            for (n, _) in &m {
                r.push((Row::item(n.to_uppercase(), ""), Act::DeleteMark(n.clone())));
            }
        }
    }

    pub(super) fn groups_rows(&self, r: &mut Vec<(Row, Act)>) {
        for (n, k) in self.groups() {
            r.push((Row::item(n.to_uppercase(), format!("{k} ›")), Act::Open(Sub::Places(n))));
        }
    }

    pub(super) fn places_rows(&self, r: &mut Vec<(Row, Act)>, g: &String) {
        for p in self.places.iter().filter(|p| &p.group == g && matches(&p.name, &self.query)) {
            r.push((Row::item(p.name.to_uppercase(), ""), Act::To([p.at[0], p.at[1], p.at[2] + 1.0])));
        }
        if r.is_empty() {
            r.push((Row::off("NOTHING MATCHES", "⌫ CLEARS"), Act::None));
        }
    }

    pub(super) fn run_teleport(&mut self, act: Act, g: Option<&Game>) -> Option<Act> {
        match act {
            Act::DeleteMark(name) => {
                self.message = delete_mark(&name);
                self.settle();
            }
            Act::Forward(m, up) => self.message = forward(g.unwrap(), m, up),
            Act::Mark => self.message = save_mark(g.unwrap()),
            Act::To(p) => self.message = teleport(g.unwrap(), p),
            Act::ToWaypoint => self.message = to_waypoint(g.unwrap()),
            other => return Some(other),
        }
        None
    }
}
