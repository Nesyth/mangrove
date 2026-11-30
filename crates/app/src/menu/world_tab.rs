use super::*;
use mangrove_ui::Row;

impl Menu {
    pub(super) fn world_tab_rows(&self, r: &mut Vec<(Row, Act)>) {
        r.push((Row::section("TIME AND WEATHER"), Act::None));
        r.push((Row::item("TIME OF DAY", "›"), Act::Open(Sub::Time)));
        r.push((Row::item("WEATHER", format!("{} ›", game::WEATHERS.len())), Act::Open(Sub::Weather)));
        let step = TIME_SCALE_STEP.load(Ordering::Relaxed) % TIME_SCALES.len();
        r.push((Row::item("SLOW MOTION", TIME_SCALES[step].1), Act::SlowMotion));
        r.push((Row::section("WORLD"), Act::None));
        r.push((Row::item("MOON GRAVITY", on_off(MOON_GRAVITY.load(Ordering::Relaxed))), Act::MoonGravity));
        soon(
            r,
            &[
                "BLACKOUT",
                "CLEAR AREA",
                "EXPLODING BALLS AND BOTTLES",
                "PED DENSITY",
                "SCREEN FILTERS",
                "TRAFFIC DENSITY",
            ],
        );
    }

    pub(super) fn weather_rows(&self, r: &mut Vec<(Row, Act)>) {
        r.push((Row::section("SET THE WEATHER NOW"), Act::None));
        for (i, (n, _)) in game::WEATHERS.iter().enumerate() {
            r.push((Row::item(*n, ""), Act::Weather(i)));
        }
    }

    pub(super) fn time_rows(&self, r: &mut Vec<(Row, Act)>) {
        let frozen = FREEZE_TIME.load(Ordering::Relaxed);
        r.push((Row::item("FREEZE TIME", if frozen { "ON" } else { "OFF" }), Act::FreezeTime));
        r.push((Row::section("SET THE TIME (THE CLOCK GOES FORWARD TO IT)"), Act::None));
        for h in 0..24u32 {
            let label = match h {
                0 => "MIDNIGHT",
                6 => "DAWN",
                9 => "MORNING",
                12 => "NOON",
                17 => "EVENING",
                20 => "SUNSET",
                22 => "NIGHT",
                _ => "",
            };
            r.push((
                Row::item(if label.is_empty() { format!("{h:02}:00") } else { format!("{h:02}:00 {label}") }, ""),
                Act::Hour(h),
            ));
        }
    }

    pub(super) fn run_world(&mut self, act: Act, g: Option<&Game>) -> Option<Act> {
        match act {
            Act::SlowMotion => {
                let step = (TIME_SCALE_STEP.load(Ordering::Relaxed) + 1) % TIME_SCALES.len();
                let (scale, label) = TIME_SCALES[step];
                self.message = if game::set_time_scale(g.unwrap(), scale) {
                    TIME_SCALE_STEP.store(step, Ordering::Relaxed);
                    format!("SLOW MOTION: {label}")
                } else {
                    "SLOW MOTION: THE GAME DID NOT TAKE IT".into()
                };
            }
            Act::Weather(i) => {
                let (n, h) = game::WEATHERS[i];
                self.message = if game::set_weather(g.unwrap(), h) {
                    format!("WEATHER: {n}")
                } else {
                    "Weather: the game did not take it".into()
                };
            }
            Act::Hour(h) => {
                self.message = if game::set_time_of_day(g.unwrap(), h, 0) {
                    format!("TIME: {h:02}:00")
                } else {
                    "Time: the game did not take it".into()
                };
            }
            Act::FreezeTime => {
                let on = !FREEZE_TIME.load(Ordering::Relaxed);
                FREEZE_TIME.store(on, Ordering::Relaxed);
                game::pause_clock(g.unwrap(), on);
                self.message = match (on, game::time_of_day(g.unwrap())) {
                    (true, Some((h, m))) => format!("TIME FROZEN AT {h:02}:{m:02}"),
                    (true, None) => "TIME FROZEN".into(),
                    (false, _) => "TIME RUNS AGAIN".into(),
                };
            }
            Act::Effect(name, rva) => {
                self.message = match hook::call_plain(g.unwrap(), rva, &[]) {
                    Some(_) => name.to_string(),
                    None => format!("{name}: the game did not take it"),
                };
            }
            other => return Some(other),
        }
        None
    }
}
