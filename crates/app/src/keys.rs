use crate::*;
use std::ffi::CStr;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_READWRITE};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

type AsyncKey = unsafe extern "system" fn(i32) -> i16;

static REAL: AtomicUsize = AtomicUsize::new(0);

static REAL_FOREGROUND: AtomicUsize = AtomicUsize::new(0);

static VIRTUAL_UNTIL_MS: AtomicU64 = AtomicU64::new(0);

static VIRTUAL_WINDOW: AtomicUsize = AtomicUsize::new(0);

static VIRTUAL_KEYS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

type Foreground = unsafe extern "system" fn() -> HWND;

fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

fn virtual_active() -> bool {
    let now = now_ms();
    now < VIRTUAL_UNTIL_MS.load(Ordering::Relaxed) || now < PAD_UNTIL_MS.load(Ordering::Relaxed)
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct XInputGamepad {
    pub(crate) buttons: u16,
    pub(crate) lt: u8,
    pub(crate) rt: u8,
    pub(crate) lx: i16,
    pub(crate) ly: i16,
    pub(crate) rx: i16,
    pub(crate) ry: i16,
}

#[repr(C)]
struct PadState {
    packet: u32,
    pad: XInputGamepad,
}

type PadRead = unsafe extern "system" fn(u32, *mut PadState) -> u32;

const PAD_NOT_CONNECTED: u32 = 1167;

static REAL_PAD: AtomicUsize = AtomicUsize::new(0);

static PAD_UNTIL_MS: AtomicU64 = AtomicU64::new(0);

static PAD_LAST_END_MS: AtomicU64 = AtomicU64::new(0);

const PAD_CONNECT: Duration = Duration::from_millis(1300);

const PAD_KEEP: Duration = Duration::from_millis(800);

static VIRTUAL_PAD: Mutex<Option<XInputGamepad>> = Mutex::new(None);

static PAD_PACKET: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

static REAL_PAD_BUTTONS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

const PAD_LS: u32 = 0x0040;

const VK_E: u32 = 0x45;

pub(crate) fn xinput_buttons() -> u32 {
    REAL_PAD_BUTTONS.load(Ordering::Relaxed)
}

pub(crate) static LAST_INPUT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub(crate) const INPUT_KEYBOARD: usize = 0;

pub(crate) const INPUT_XINPUT: usize = 1;

pub(crate) const INPUT_DUALSENSE: usize = 2;

pub(crate) fn last_input() -> ui::Input {
    match LAST_INPUT.load(Ordering::Relaxed) {
        INPUT_XINPUT => ui::Input::XInput,
        INPUT_DUALSENSE => ui::Input::DualSense,
        _ => ui::Input::Keyboard,
    }
}

pub(crate) fn horn_held() -> bool {
    let fake = virtual_active()
        && (VIRTUAL_KEYS.lock().is_ok_and(|k| k.contains(&VK_E))
            || VIRTUAL_PAD.lock().ok().and_then(|p| *p).is_some_and(|p| u32::from(p.buttons) & PAD_LS != 0));
    fake || (foreground_is_game() && (real(VK_E) || REAL_PAD_BUTTONS.load(Ordering::Relaxed) & PAD_LS != 0))
}

pub(crate) const PAD_BUTTONS: [(&str, u16); 14] = [
    ("UP", 0x0001),
    ("DOWN", 0x0002),
    ("LEFT", 0x0004),
    ("RIGHT", 0x0008),
    ("START", 0x0010),
    ("BACK", 0x0020),
    ("LS", 0x0040),
    ("RS", 0x0080),
    ("LB", 0x0100),
    ("RB", 0x0200),
    ("A", 0x1000),
    ("B", 0x2000),
    ("X", 0x4000),
    ("Y", 0x8000),
];

unsafe extern "system" fn game_pad(user: u32, state: *mut PadState) -> u32 {
    let real = REAL_PAD.load(Ordering::Relaxed);
    let r =
        if real == 0 { PAD_NOT_CONNECTED } else { unsafe { std::mem::transmute::<usize, PadRead>(real)(user, state) } };
    if user == 0 && !state.is_null() {
        let buttons = if r == 0 { u32::from(unsafe { (*state).pad.buttons }) } else { 0 };
        REAL_PAD_BUTTONS.store(buttons, Ordering::Relaxed);
        if r == 0 {
            let s = unsafe { &mut *state };
            if OPEN.load(Ordering::Relaxed) {
                s.pad = XInputGamepad::default();
            }
            if FLY.load(Ordering::Relaxed) {
                s.pad.lx = 0;
                s.pad.ly = 0;
                s.pad.lt = 0;
                s.pad.rt = 0;
                s.pad.buttons &= !(PAD_LS as u16);
            }
        }
    }
    if user != 0 || state.is_null() || now_ms() >= PAD_UNTIL_MS.load(Ordering::Relaxed) {
        return r;
    }
    let Some(v) = VIRTUAL_PAD.lock().ok().and_then(|p| *p) else {
        return r;
    };
    let s = unsafe { &mut *state };
    if r != 0 {
        s.pad = XInputGamepad::default();
    }
    s.pad.buttons |= v.buttons;
    s.pad.lt = s.pad.lt.max(v.lt);
    s.pad.rt = s.pad.rt.max(v.rt);
    for (dst, src) in [(&mut s.pad.lx, v.lx), (&mut s.pad.ly, v.ly), (&mut s.pad.rx, v.rx), (&mut s.pad.ry, v.ry)] {
        if src != 0 {
            *dst = src;
        }
    }
    s.packet = PAD_PACKET.fetch_add(1, Ordering::Relaxed);
    0
}

pub(crate) fn pad_sequence(steps: &[(XInputGamepad, Duration)]) -> Result<(), String> {
    if REAL_PAD.load(Ordering::Relaxed) == 0 {
        return Err("the game's pad import is not taken".into());
    }
    let window = game_window(std::process::id()).ok_or("no game window")?;
    VIRTUAL_WINDOW.store(window as usize, Ordering::Relaxed);
    let lead = if now_ms() > PAD_LAST_END_MS.load(Ordering::Relaxed) + PAD_KEEP.as_millis() as u64 {
        PAD_CONNECT
    } else {
        Duration::ZERO
    };
    if let Ok(mut p) = VIRTUAL_PAD.lock() {
        *p = Some(XInputGamepad::default());
    }
    let total: Duration = steps.iter().map(|(_, d)| *d).sum();
    PAD_UNTIL_MS.store(now_ms() + (lead + total).as_millis() as u64, Ordering::Relaxed);
    std::thread::sleep(lead);
    for (pad, hold) in steps {
        if let Ok(mut p) = VIRTUAL_PAD.lock() {
            *p = Some(*pad);
        }
        std::thread::sleep(*hold);
    }
    std::thread::sleep(Duration::from_millis(30));
    if let Ok(mut p) = VIRTUAL_PAD.lock() {
        *p = None;
    }
    PAD_LAST_END_MS.store(now_ms(), Ordering::Relaxed);
    Ok(())
}

pub(crate) fn press_for_game(keys: &[u32], hold: Duration) -> Result<(), String> {
    if REAL.load(Ordering::Relaxed) == 0 || REAL_FOREGROUND.load(Ordering::Relaxed) == 0 {
        return Err("the game's key imports are not taken".into());
    }
    let window = game_window(std::process::id()).ok_or("no game window")?;
    VIRTUAL_WINDOW.store(window as usize, Ordering::Relaxed);
    if let Ok(mut k) = VIRTUAL_KEYS.lock() {
        *k = keys.to_vec();
    }
    VIRTUAL_UNTIL_MS.store(now_ms() + hold.as_millis() as u64, Ordering::Relaxed);
    std::thread::sleep(hold + Duration::from_millis(30));
    if let Ok(mut k) = VIRTUAL_KEYS.lock() {
        k.clear();
    }
    Ok(())
}

unsafe extern "system" fn game_foreground() -> HWND {
    if virtual_active() {
        let w = VIRTUAL_WINDOW.load(Ordering::Relaxed);
        if w != 0 {
            return w as HWND;
        }
    }
    match REAL_FOREGROUND.load(Ordering::Relaxed) {
        0 => unsafe { GetForegroundWindow() },
        f => unsafe { std::mem::transmute::<usize, Foreground>(f)() },
    }
}

const REPEAT_AFTER: Duration = Duration::from_millis(400);

const REPEAT_EVERY: Duration = Duration::from_millis(70);

const REPEATS: [u32; 4] = [0x26, 0x28, 0x25, 0x27];

fn real(vk: u32) -> bool {
    let f = REAL.load(Ordering::Relaxed);
    let state = if f == 0 {
        unsafe { GetAsyncKeyState(vk as i32) }
    } else {
        unsafe { std::mem::transmute::<usize, AsyncKey>(f)(vk as i32) }
    };
    state < 0
}

fn typed(vk: u32) -> bool {
    vk == 0x20 || (0x30..=0x39).contains(&vk) || (0x41..=0x5a).contains(&vk)
}

const FLY_WASD: [(u32, u32); 7] = [(0x57, 8), (0x53, 5), (0x41, 4), (0x44, 6), (0x20, 9), (0xa2, 3), (0xa0, 0)];

fn swallowed(vk: u32) -> bool {
    vk == menu_key()
        || OPEN.load(Ordering::Relaxed)
        || (((0x60..=0x6d).contains(&vk) || FLY_WASD.iter().any(|&(k, _)| k == vk)) && FLY.load(Ordering::Relaxed))
        || (SEARCHING.load(Ordering::Relaxed) && typed(vk))
}

type CursorPos = unsafe extern "system" fn(*mut POINT) -> i32;

static REAL_CURSOR: AtomicUsize = AtomicUsize::new(0);

static HELD_CURSOR: Mutex<Option<(i32, i32)>> = Mutex::new(None);

unsafe extern "system" fn game_cursor(at: *mut POINT) -> i32 {
    let real = REAL_CURSOR.load(Ordering::Relaxed);
    let r = if real == 0 {
        unsafe { GetCursorPos(at) }
    } else {
        unsafe { std::mem::transmute::<usize, CursorPos>(real)(at) }
    };
    if at.is_null() || r == 0 {
        return r;
    }
    let Ok(mut held) = HELD_CURSOR.lock() else { return r };
    if OPEN.load(Ordering::Relaxed) && foreground_is_game() {
        let (x, y) = *held.get_or_insert(unsafe { ((*at).x, (*at).y) });
        unsafe {
            (*at).x = x;
            (*at).y = y;
        }
    } else {
        *held = None;
    }
    r
}

unsafe extern "system" fn game_async_key(vk: i32) -> i16 {
    if virtual_active() && VIRTUAL_KEYS.lock().is_ok_and(|k| k.contains(&(vk as u32))) {
        return i16::MIN;
    }
    if (0..256).contains(&vk) && swallowed(vk as u32) && foreground_is_game() {
        return 0;
    }
    match REAL.load(Ordering::Relaxed) {
        0 => unsafe { GetAsyncKeyState(vk) },
        f => unsafe { std::mem::transmute::<usize, AsyncKey>(f)(vk) },
    }
}

unsafe fn replace_import(module: usize, dll: &str, func: &[u8], new: usize) -> Option<usize> {
    unsafe {
        if *(module as *const u16) != 0x5a4d {
            return None;
        }
        let pe = module + *((module + 0x3c) as *const u32) as usize;
        let opt = pe + 24;
        if *(opt as *const u16) != 0x20b {
            return None;
        }
        let imports = *((opt + 112 + 8) as *const u32) as usize;
        if imports == 0 {
            return None;
        }
        let mut desc = module + imports;
        loop {
            let lookup = *(desc as *const u32) as usize;
            let name = *((desc + 12) as *const u32) as usize;
            let first = *((desc + 16) as *const u32) as usize;
            if name == 0 {
                return None;
            }
            let dll_name = CStr::from_ptr((module + name) as *const std::ffi::c_char).to_string_lossy();
            if dll_name.eq_ignore_ascii_case(dll) {
                let names = if lookup != 0 { lookup } else { first };
                let mut i = 0usize;
                loop {
                    let entry = *((module + names + i * 8) as *const u64);
                    if entry == 0 {
                        break;
                    }
                    if entry >> 63 == 0 {
                        let f = CStr::from_ptr((module + entry as usize + 2) as *const std::ffi::c_char);
                        if f.to_bytes() == func {
                            let slot = (module + first + i * 8) as *mut usize;
                            let mut old = 0u32;
                            if VirtualProtect(slot.cast(), 8, PAGE_READWRITE, &mut old) == 0 {
                                return None;
                            }
                            let was = std::ptr::read_volatile(slot);
                            std::ptr::write_volatile(slot, new);
                            VirtualProtect(slot.cast(), 8, old, &mut old);
                            return Some(was);
                        }
                    }
                    i += 1;
                }
            }
            desc += 20;
        }
    }
}

pub(crate) fn take_game_keys() -> bool {
    let host = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
    if host == 0 {
        return false;
    }
    match unsafe { replace_import(host, "user32.dll", b"GetAsyncKeyState", game_async_key as AsyncKey as usize) } {
        Some(was) => {
            REAL.store(was, Ordering::Relaxed);
            if let Some(fg) = unsafe {
                replace_import(host, "user32.dll", b"GetForegroundWindow", game_foreground as Foreground as usize)
            } {
                REAL_FOREGROUND.store(fg, Ordering::Relaxed);
            }
            if let Some(c) =
                unsafe { replace_import(host, "user32.dll", b"GetCursorPos", game_cursor as CursorPos as usize) }
            {
                REAL_CURSOR.store(c, Ordering::Relaxed);
            }
            log("keys: the game reads keys through Mangrove (no keyboard hook)");
            match unsafe { replace_import(host, "xinput1_4.dll", b"XInputGetState", game_pad as PadRead as usize) } {
                Some(p) => {
                    REAL_PAD.store(p, Ordering::Relaxed);
                    log("keys: the game reads the pad through Mangrove");
                }
                None => log("keys: the game does not import XInputGetState"),
            }
            true
        }
        None => false,
    }
}

pub(crate) fn key_loop() {
    let mut down = [false; 256];
    let mut held_since = [None::<Instant>; 256];
    let mut repeated = [None::<Instant>; 256];
    loop {
        std::thread::sleep(Duration::from_millis(8));
        if !foreground_is_game() {
            down = [false; 256];
            FLY_KEYS.store(0, Ordering::Relaxed);
            continue;
        }
        let push = |vk: u32| {
            if let Ok(mut q) = KEYS.lock() {
                q.push_back(vk);
            }
        };
        let mut fly_keys = 0u32;
        for vk in 0x60..=0x6du32 {
            if real(vk) {
                fly_keys |= 1 << (vk - 0x60);
            }
        }
        for (vk, bit) in FLY_WASD {
            if real(vk) {
                fly_keys |= 1 << bit;
            }
        }
        FLY_KEYS.store(fly_keys, Ordering::Relaxed);
        let open = OPEN.load(Ordering::Relaxed);
        let searching = SEARCHING.load(Ordering::Relaxed);
        for vk in 0x08..=0x7bu32 {
            let wanted = vk == menu_key() || (open && NAV.contains(&vk)) || (searching && typed(vk));
            let now = real(vk);
            let i = vk as usize;
            let was = down[i];
            down[i] = now;
            if !wanted || !now {
                held_since[i] = None;
                repeated[i] = None;
                continue;
            }
            if !was {
                held_since[i] = Some(Instant::now());
                LAST_INPUT.store(INPUT_KEYBOARD, Ordering::Relaxed);
                if vk == menu_key() {
                    push(VK_F4_);
                } else {
                    push(vk);
                }
                continue;
            }
            if REPEATS.contains(&vk)
                && held_since[i].is_some_and(|t| t.elapsed() >= REPEAT_AFTER)
                && repeated[i].is_none_or(|t| t.elapsed() >= REPEAT_EVERY)
            {
                repeated[i] = Some(Instant::now());
                push(vk);
            }
        }
    }
}
