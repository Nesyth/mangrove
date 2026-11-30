use super::*;

fn menu(tab: usize) -> Menu {
    let mut m = Menu::new(tab, Vec::new());
    m.settle();
    m
}

#[test]
fn every_tab_has_rows_without_a_game() {
    for (tab, name) in TABS.iter().enumerate() {
        let m = menu(tab);
        let rows = m.rows();
        assert!(!rows.is_empty(), "tab {name}");
        assert!(Menu::selectable(&rows, m.cursor), "tab {name} settles on a section");
    }
}

#[test]
fn stepping_skips_sections_and_wraps() {
    let mut m = menu(PLAYER_TAB);
    let rows = m.rows();
    let selectable: Vec<usize> = (0..rows.len()).filter(|&i| Menu::selectable(&rows, i)).collect();
    assert_eq!(m.cursor, selectable[0]);
    m.step(1);
    assert_eq!(m.cursor, selectable[1]);
    m.step(-1);
    m.step(-1);
    assert_eq!(m.cursor, *selectable.last().unwrap());
    m.step(1);
    assert_eq!(m.cursor, selectable[0]);
}

#[test]
fn the_cursor_stays_in_view_in_a_long_list() {
    let mut m = menu(VEHICLES_TAB);
    m.open(Sub::Vehicles(None));
    let n = m.rows().len();
    assert!(n > ui::VISIBLE_ROWS);
    for _ in 0..n + 5 {
        m.step(1);
        assert!(m.first <= m.cursor && m.cursor < m.first + ui::VISIBLE_ROWS, "cursor {} first {}", m.cursor, m.first);
    }
    m.step(-1);
    assert!(m.first <= m.cursor && m.cursor < m.first + ui::VISIBLE_ROWS);
}

#[test]
fn tabs_wrap_and_reset_the_stack() {
    let mut m = menu(PLAYER_TAB);
    m.open(Sub::Wanted);
    m.tab(-1);
    assert_eq!(m.tab, TABS.len() - 1);
    assert!(m.stack.is_empty());
    m.tab(1);
    assert_eq!(m.tab, PLAYER_TAB);
}

#[test]
fn the_crumb_names_the_path() {
    let mut m = menu(WORLD_TAB);
    assert_eq!(m.crumb(), "");
    m.open(Sub::Weather);
    assert!(m.crumb().starts_with("WORLD"), "{}", m.crumb());
    m.back();
    assert!(m.stack.is_empty());
}

#[test]
fn soon_rows_collapse_into_one() {
    let mut r = Vec::new();
    soon(&mut r, &["A", "B", "C", "D", "E"]);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].0.label, "A, B, C +2");
    assert_eq!(r[0].0.value, "SOON");
    assert!(!r[0].0.enabled);
    soon(&mut r, &["ONLY"]);
    assert_eq!(r[1].0.label, "ONLY");
    soon(&mut r, &[]);
    assert_eq!(r.len(), 2);
}

#[test]
fn search_matches_every_word() {
    assert!(matches("PEGASSI TORERO", "torero"));
    assert!(matches("PEGASSI TORERO", "peg tor"));
    assert!(!matches("PEGASSI TORERO", "peg zentorno"));
    assert!(matches("ANYTHING", ""));
}

#[test]
fn actions_that_need_the_game_say_so() {
    let mut m = menu(PLAYER_TAB);
    for act in [Act::God, Act::Cash(10), Act::Spawn(0), Act::GiveWeapon(0), Act::Hour(12), Act::ToWaypoint] {
        m.message.clear();
        m.run(act, None);
        assert_eq!(m.message, "The game is not running");
    }
}

#[test]
fn settings_actions_work_without_a_game() {
    let mut m = menu(SETTINGS_TAB);
    let before = MENU_CORNER.load(Ordering::Relaxed);
    m.run(Act::MenuCorner, None);
    assert_eq!(MENU_CORNER.load(Ordering::Relaxed), (before + 1) % CORNERS.len() as u32);
    MENU_CORNER.store(before, Ordering::Relaxed);
}

#[test]
fn active_options_follow_the_toggles() {
    assert!(!active_options().contains(&"NEVER WANTED".to_string()));
    NEVER_WANTED.store(true, Ordering::Relaxed);
    assert!(active_options().contains(&"NEVER WANTED".to_string()));
    NEVER_WANTED.store(false, Ordering::Relaxed);
    TIME_SCALE_STEP.store(1, Ordering::Relaxed);
    assert!(active_options().iter().any(|o| o.starts_with("SLOW MOTION")));
    TIME_SCALE_STEP.store(0, Ordering::Relaxed);
}

#[test]
fn the_view_carries_the_menu_state() {
    let m = menu(TELEPORT_TAB);
    let v = m.view();
    assert_eq!(v.tab, TELEPORT_TAB);
    assert_eq!(v.tabs.len(), TABS.len());
    assert_eq!(v.rows.len(), m.rows().len());
    assert!(v.panel.is_some());
}
