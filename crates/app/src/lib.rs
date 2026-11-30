pub(crate) mod cli;
mod input;
mod keys;
mod menu;
mod pipe;
mod places;
#[cfg(feature = "research")]
mod research;
mod settings;
mod toggles;
mod window;

use input::*;
use menu::*;
use places::*;
use settings::*;
use toggles::*;
use window::*;

use mangrove_game as game;
use mangrove_game::*;
use mangrove_hook as hook;
use mangrove_process::*;

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};

static OVERLAY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use mangrove_catalog::{vehicles, weapons};
use mangrove_ui as ui;

unsafe extern "system" fn keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && foreground_is_game() {
        let k = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        let down = wparam as u32 == WM_KEYDOWN || wparam as u32 == WM_SYSKEYDOWN;
        let vk = k.vkCode;
        if (0x60..=0x6d).contains(&vk) {
            let bit = 1u32 << (vk - 0x60);
            if down {
                FLY_KEYS.fetch_or(bit, Ordering::Relaxed);
            } else {
                FLY_KEYS.fetch_and(!bit, Ordering::Relaxed);
            }
            if FLY.load(Ordering::Relaxed) {
                return 1;
            }
        }
        let typed = SEARCHING.load(Ordering::Relaxed)
            && (vk == 0x20 || (0x30..=0x39).contains(&vk) || (0x41..=0x5a).contains(&vk));
        if vk == menu_key() || (OPEN.load(Ordering::Relaxed) && (NAV.contains(&vk) || typed)) {
            if down {
                if let Ok(mut q) = KEYS.lock() {
                    q.push_back(if vk == menu_key() { VK_F4_ } else { vk });
                }
            }
            return 1;
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

struct Found {
    pid: u32,
    best: HWND,
    area: i64,
}

unsafe extern "system" fn each_window(hwnd: HWND, lparam: LPARAM) -> i32 {
    let f = unsafe { &mut *(lparam as *mut Found) };
    let mut p = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut p) };
    if p == f.pid && hwnd as usize != OVERLAY.load(Ordering::Relaxed) && unsafe { IsWindowVisible(hwnd) } != 0 {
        let mut r: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetClientRect(hwnd, &mut r) };
        let area = (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
        if area > f.area {
            f.area = area;
            f.best = hwnd;
        }
    }
    1
}

const LOCAL_COMMANDS: [&str; 1] = ["--preview"];

pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--inject") => {
            allow_remote();
            match std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(DLL_NAME))) {
                Some(dll) if dll.exists() => inject_into_game(&dll),
                _ => log("--inject: mangrove_dll.dll is missing"),
            }
        }
        Some("--external") => {
            allow_remote();
            unsafe { SetProcessDPIAware() };
            overlay(unsafe { GetModuleHandleW(std::ptr::null()) });
        }
        None => match pipe::send(&["--where".to_string()]) {
            Some(reply) => print!("Mangrove runs in the game: {reply}"),
            None => println!("Mangrove is not running in a game. Put winmm.dll and the mangrove folder next to the runtime's exe and start the game."),
        },
        Some(first) => {
            if !LOCAL_COMMANDS.contains(&first) {
                if let Some(reply) = pipe::send(&args) {
                    print!("{reply}");
                    return;
                }
            }
            let out = capture(|| {
                if !cli::run(&args) {
                    log(&format!("unknown command: {}", args.join(" ")));
                }
            });
            print!("{out}");
        }
    }
}

const DLL_NAME: &str = "mangrove_dll.dll";

pub fn run_in_process(module: usize) {
    let path = module_file(module as HMODULE);
    use_data_dir_of(&path);
    set_in_process();
    GAME_PID.store(std::process::id(), Ordering::Relaxed);
    let marker = wide(&loaded_marker(std::process::id()));
    unsafe { CreateMutexW(std::ptr::null(), 0, marker.as_ptr()) };
    log(&format!("mangrove: in process {} from {}", std::process::id(), path.display()));
    dpi_aware_thread();
    std::thread::spawn(pipe::pipe_loop);
    overlay(module as HMODULE);
}

pub(crate) fn dpi_aware_thread() {
    if is_in_process() {
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    }
}

fn module_file(module: HMODULE) -> PathBuf {
    let mut buf = vec![0u16; 1024];
    let n = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buf[..n]))
}

fn inject_into_game(dll: &std::path::Path) {
    let started = Instant::now();
    let game = loop {
        if let Some(g) = find_game() {
            break g;
        }
        if started.elapsed() > Duration::from_secs(600) {
            log("--inject: no game in 10 minutes");
            return;
        }
        std::thread::sleep(Duration::from_secs(2));
    };
    match inject(game.pid, dll) {
        Ok(()) => log(&format!("--inject: Mangrove runs inside process {}", game.pid)),
        Err(e) => log(&format!("--inject: {e}")),
    }
}

fn overlay(instance: HMODULE) {
    ui::use_fonts_from(data_dir().join("fonts"));
    load_settings();
    unsafe {
        let class = wide("mangrove_trainer");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            wide("Mangrove").as_ptr(),
            WS_POPUP,
            40,
            40,
            1,
            1,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        OVERLAY.store(hwnd as usize, Ordering::Relaxed);
        let hook = if is_in_process() && keys::take_game_keys() {
            std::thread::spawn(keys::key_loop);
            std::ptr::null_mut()
        } else {
            if is_in_process() {
                log("keys: the host does not import GetAsyncKeyState; a keyboard hook instead");
            }
            SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), instance, 0)
        };
        let h = hwnd as usize;
        std::thread::spawn(move || worker(h));
        std::thread::spawn(fly_loop);
        std::thread::spawn(jump_loop);
        std::thread::spawn(pad_loop);
        std::thread::spawn(hook_loop);
        std::thread::spawn(god_loop);
        std::thread::spawn(rainbow_loop);
        std::thread::spawn(fall_guard_loop);
        std::thread::spawn(fuel_loop);
        std::thread::spawn(horn_boost_loop);
        std::thread::spawn(ram_launch_loop);
        std::thread::spawn(world_loop);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if !hook.is_null() {
            UnhookWindowsHookEx(hook);
        }
    }
}
