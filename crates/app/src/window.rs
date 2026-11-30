use crate::*;
use mangrove_ui as ui;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(crate) static OPEN: AtomicBool = AtomicBool::new(false);

pub(crate) static GAME_PID: AtomicU32 = AtomicU32::new(0);

pub(crate) static KEYS: Mutex<VecDeque<u32>> = Mutex::new(VecDeque::new());

pub(crate) const VK_F4_: u32 = 0x73;

pub(crate) const TAB_PREV: u32 = 0x1_0051;

pub(crate) const TAB_NEXT: u32 = 0x1_0045;

pub(crate) static SEARCHING: AtomicBool = AtomicBool::new(false);

pub(crate) static MENU_SHOT: Mutex<Option<(String, Option<String>)>> = Mutex::new(None);

pub(crate) const NAV: [u32; 8] = [0x26, 0x28, 0x25, 0x27, 0x0D, 0x08, 0x51, 0x45];

pub(crate) fn foreground_is_game() -> bool {
    let pid = GAME_PID.load(Ordering::Relaxed);
    if pid == 0 {
        return false;
    }
    let mut p = 0u32;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut p) };
    p == pid
}

pub(crate) fn game_window(pid: u32) -> Option<HWND> {
    let mut f = Found { pid, best: std::ptr::null_mut(), area: 0 };
    unsafe { EnumWindows(Some(each_window), &mut f as *mut Found as LPARAM) };
    (!f.best.is_null()).then_some(f.best)
}

pub(crate) fn present(overlay: HWND, surface: &ui::Surface, x: i32, y: i32) {
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let pos = POINT { x, y };
        let size = SIZE { cx: surface.w, cy: surface.h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(overlay, screen, &pos, &size, surface.dc, &src, 0, &blend, ULW_ALPHA);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
}

pub(crate) fn worker(overlay: usize) {
    let overlay = overlay as HWND;
    let mut owner: HWND = std::ptr::null_mut();
    dpi_aware_thread();
    ui::start();
    let Some(mut surface) = ui::Surface::new(1920, 1080) else {
        log("cannot make the drawing surface");
        return;
    };
    let mut game: Option<Game> = None;
    let mut menu = Menu::new(PLAYER_TAB, places());
    menu.settle();
    let mut status_at = Instant::now() - Duration::from_secs(2);
    let mut search_at = Instant::now() - Duration::from_secs(10);
    let mut shown = false;
    let mut at = (i32::MIN, i32::MIN);
    loop {
        std::thread::sleep(Duration::from_millis(30));
        if game.as_ref().is_none_or(|g| !g.alive()) {
            game = None;
            if !is_in_process() {
                GAME_PID.store(0, Ordering::Relaxed);
            }
            if search_at.elapsed() > Duration::from_secs(3) {
                search_at = Instant::now();
                game = find_game();
                if let Some(g) = &game {
                    GAME_PID.store(g.pid, Ordering::Relaxed);
                    let pos = body(g).and_then(|b| position(g, &b));
                    log(&format!("found the game: pid {} image 0x{:x} player {:?}", g.pid, g.base, pos));
                }
            }
        }
        let mut dirty = false;
        let keys: Vec<u32> = KEYS.lock().map(|mut q| q.drain(..).collect()).unwrap_or_default();
        for vk in keys {
            dirty = true;
            match vk {
                VK_F4_ => OPEN.store(!OPEN.load(Ordering::Relaxed), Ordering::Relaxed),
                0x26 => menu.step(-1),
                0x28 => menu.step(1),
                0x25 if !menu.stack.is_empty() => menu.step(-(ui::VISIBLE_ROWS as isize)),
                0x27 if !menu.stack.is_empty() => menu.step(ui::VISIBLE_ROWS as isize),
                k if menu.searchable() && (k == 0x20 || (0x30..=0x39).contains(&k) || (0x41..=0x5a).contains(&k)) => {
                    if menu.query.len() < 24 && !(k == 0x20 && menu.query.is_empty()) {
                        menu.query.push(char::from_u32(k).unwrap_or(' '));
                        menu.cursor = 0;
                        menu.first = 0;
                        menu.message.clear();
                        menu.settle();
                    }
                }
                0x25 | 0x51 | TAB_PREV => {
                    menu.query.clear();
                    menu.tab(-1)
                }
                0x27 | 0x45 | TAB_NEXT => {
                    menu.query.clear();
                    menu.tab(1)
                }
                0x08 => menu.back(),
                0x0D => {
                    menu.message = "...".into();
                    let v = menu.view();
                    surface.draw(&v);
                    if shown {
                        present(overlay, &surface, at.0, at.1);
                    }
                    menu.pick(game.as_ref());
                    if menu.message == "..." {
                        menu.message.clear();
                    }
                    save_settings();
                }
                _ => {}
            }
        }
        SEARCHING.store(OPEN.load(Ordering::Relaxed) && menu.searchable(), Ordering::Relaxed);
        if let Ok(mut shot) = MENU_SHOT.lock() {
            if let Some((path, None)) = shot.clone() {
                let v = menu.view();
                surface.draw(&v);
                let ok = surface.save_png(&path);
                *shot = Some((path, Some(if ok { "written".into() } else { "could not write".into() })));
            }
        }
        if OPEN.load(Ordering::Relaxed) && status_at.elapsed() > Duration::from_millis(500) {
            status_at = Instant::now();
            menu.info = match &game {
                None => vec![(
                    "GAME".into(),
                    match other_version() {
                        Some(s) => format!("OTHER VERSION {s:08X}"),
                        None => "LOOKING FOR IT".into(),
                    },
                )],
                Some(g) => {
                    let mut l = Vec::new();
                    if let Some(b) = body(g) {
                        l.push(("STATE".into(), if b.vehicle { "IN A VEHICLE".into() } else { "ON FOOT".into() }));
                        if let Some(p) = position(g, &b) {
                            l.push(("X COORD".into(), format!("{:.3}", p[0])));
                            l.push(("Y COORD".into(), format!("{:.3}", p[1])));
                            l.push(("Z COORD".into(), format!("{:.3}", p[2])));
                        }
                    }
                    if let Some((m, _)) = game::bank_money(g) {
                        l.push(("BANK".into(), format!("${}", thousands(m as i64))));
                    }
                    if let Some(w) = game::wanted_level(g) {
                        l.push(("WANTED".into(), if w == 0 { "NONE".into() } else { "★".repeat(w as usize) }));
                    }
                    l
                }
            };
            menu.status = match &game {
                None => match other_version() {
                    Some(_) => "THIS GAME VERSION IS NOT SUPPORTED".into(),
                    None => "LOOKING FOR THE GAME...".into(),
                },
                Some(g) => match body(g).and_then(|b| position(g, &b).map(|p| (p, b.vehicle))) {
                    Some((p, v)) => {
                        format!("{}  {:.0}  {:.0}  {:.0}", if v { "IN A VEHICLE" } else { "ON FOOT" }, p[0], p[1], p[2])
                    }
                    None => "NO PLAYER YET".into(),
                },
            };
            dirty = true;
        }
        if owner.is_null() && is_in_process() {
            if let Some(gw) = game.as_ref().and_then(|g| game_window(g.pid)) {
                unsafe { SetWindowLongPtrW(overlay, GWLP_HWNDPARENT, gw as isize) };
                owner = gw;
            }
        }
        let want = OPEN.load(Ordering::Relaxed) && (game.is_some() || is_in_process()) && foreground_is_game();
        if want {
            if let Some(gw) = game_window(GAME_PID.load(Ordering::Relaxed)) {
                let mut client: RECT = unsafe { std::mem::zeroed() };
                unsafe { GetClientRect(gw, &mut client) };
                let (cw, ch) = (client.right.max(64), client.bottom.max(64));
                if (surface.w, surface.h) != (cw, ch) {
                    if let Some(s) = ui::Surface::new(cw, ch) {
                        surface = s;
                        dirty = true;
                    }
                }
                let mut pt = POINT { x: 0, y: 0 };
                unsafe { ClientToScreen(gw, &mut pt) };
                if (pt.x, pt.y) != at {
                    at = (pt.x, pt.y);
                    dirty = true;
                }
            }
            if dirty || !shown {
                let v = menu.view();
                surface.draw(&v);
                present(overlay, &surface, at.0, at.1);
                unsafe {
                    SetWindowPos(
                        overlay,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
            }
            shown = true;
        } else if shown {
            unsafe { ShowWindow(overlay, SW_HIDE) };
            shown = false;
        }
    }
}
