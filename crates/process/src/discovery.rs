use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Instant;

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SUSPEND_RESUME, PROCESS_VM_OPERATION,
    PROCESS_VM_READ, PROCESS_VM_WRITE,
};

use crate::{data_dir, log, Game};

pub const STAMP: u32 = 0x6af7_83d4;

fn preferred(name: &str) -> bool {
    std::env::var("MANGROVE_PROCESS").is_ok_and(|want| want.split(',').any(|w| w.trim().eq_ignore_ascii_case(name)))
}

static IN_PROCESS: AtomicBool = AtomicBool::new(false);

static LOCAL_BASE: AtomicU64 = AtomicU64::new(0);

static REMOTE: AtomicBool = AtomicBool::new(false);

static LAST_MISS_MS: AtomicU64 = AtomicU64::new(0);

static OTHER_STAMP: AtomicU32 = AtomicU32::new(0);

const RESCAN_MS: u64 = 2000;

const TITLE_MIN_IMAGE: u32 = 0x800_0000;

fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

pub fn allow_remote() {
    REMOTE.store(true, Ordering::Relaxed);
}

pub fn other_version() -> Option<u32> {
    match OTHER_STAMP.load(Ordering::Relaxed) {
        0 => None,
        s => Some(s),
    }
}

pub fn set_in_process() {
    IN_PROCESS.store(true, Ordering::Relaxed);
}

pub fn is_in_process() -> bool {
    IN_PROCESS.load(Ordering::Relaxed)
}

pub fn find_game() -> Option<Game> {
    if IN_PROCESS.load(Ordering::Relaxed) {
        let mut g = Game::local();
        let known = LOCAL_BASE.load(Ordering::Relaxed);
        if known != 0 {
            g.base = known;
            return Some(g);
        }
        let missed = LAST_MISS_MS.load(Ordering::Relaxed);
        if missed != 0 && now_ms().saturating_sub(missed) < RESCAN_MS {
            return None;
        }
        let Some(base) = image_of(&g, usize::MAX) else {
            LAST_MISS_MS.store(now_ms(), Ordering::Relaxed);
            return None;
        };
        LOCAL_BASE.store(base, Ordering::Relaxed);
        g.base = base;
        return Some(g);
    }
    if !REMOTE.load(Ordering::Relaxed) {
        return None;
    }
    let me = unsafe { GetCurrentProcessId() };
    let mut pids: Vec<(u8, u32)> = processes()
        .into_iter()
        .filter(|&(pid, _)| pid != me && pid > 4)
        .map(|(pid, name)| (u8::from(!preferred(&name)), pid))
        .collect();
    pids.sort();
    let cache = data_dir().join("image.txt");
    let cached = std::fs::read_to_string(&cache).ok().and_then(|s| {
        let mut it = s.split_whitespace();
        Some((it.next()?.parse::<u32>().ok()?, u64::from_str_radix(it.next()?.trim_start_matches("0x"), 16).ok()?))
    });
    for (known, pid) in pids {
        let h = unsafe {
            OpenProcess(
                PROCESS_VM_READ
                    | PROCESS_VM_WRITE
                    | PROCESS_VM_OPERATION
                    | PROCESS_QUERY_INFORMATION
                    | PROCESS_SUSPEND_RESUME,
                0,
                pid,
            )
        };
        if h.is_null() {
            continue;
        }
        let mut g = Game::remote(h, pid);
        if let Some((cpid, cbase)) = cached {
            if cpid == pid && is_running_title(&g, cbase) {
                g.base = cbase;
                return Some(g);
            }
        }
        let found = image_of(&g, if known == 0 { usize::MAX } else { 400_000 });
        if known == 0 && std::env::var_os("MANGROVE_DEBUG").is_some() {
            log(&format!("find_game: pid {pid} image {found:x?}"));
        }
        if let Some(base) = found {
            g.base = base;
            let _ = std::fs::write(&cache, format!("{pid} 0x{base:x}"));
            return Some(g);
        }
    }
    None
}

pub fn processes() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut e) != 0;
        while more {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
            out.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..len]).to_lowercase()));
            more = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out
}

pub fn is_title_at(g: &Game, base: u64) -> bool {
    let Some(head) = g.read::<0x200>(base) else { return false };
    if &head[..2] != b"MZ" {
        return false;
    }
    let pe = u32::from_le_bytes(head[0x3c..0x40].try_into().unwrap()) as usize;
    pe + 12 <= head.len()
        && &head[pe..pe + 4] == b"PE\0\0"
        && u32::from_le_bytes(head[pe + 8..pe + 12].try_into().unwrap()) == STAMP
}

fn is_running_title(g: &Game, base: u64) -> bool {
    is_title_at(g, base) && g.region(base + 0x1000).is_some_and(|c| c.executable)
}

fn pe_stamp_and_size(g: &Game, base: u64) -> Option<(u32, u32)> {
    let head = g.read::<0x200>(base)?;
    if &head[..2] != b"MZ" {
        return None;
    }
    let pe = u32::from_le_bytes(head[0x3c..0x40].try_into().unwrap()) as usize;
    if pe + 0x58 > head.len() || &head[pe..pe + 4] != b"PE\0\0" || head[pe + 4..pe + 6] != [0x64, 0x86] {
        return None;
    }
    let stamp = u32::from_le_bytes(head[pe + 8..pe + 12].try_into().unwrap());
    let size = u32::from_le_bytes(head[pe + 0x50..pe + 0x54].try_into().unwrap());
    Some((stamp, size))
}

fn loaded_by_windows(g: &Game, base: u64) -> bool {
    if !g.in_process() {
        return false;
    }
    let mut module = std::ptr::null_mut();
    unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            base as *const u16,
            &mut module,
        ) != 0
    }
}

pub fn image_of(g: &Game, cap: usize) -> Option<u64> {
    let mut at: u64 = 0x10000;
    let mut regions = 0;
    while at < 0x7FFF_FFFF_0000 && regions < cap {
        let r = g.region(at)?;
        regions += 1;
        if r.committed && r.allocation_start && r.size >= 0x1000 {
            if is_running_title(g, r.base) {
                OTHER_STAMP.store(0, Ordering::Relaxed);
                return Some(r.base);
            }
            if let Some((stamp, size)) = pe_stamp_and_size(g, r.base) {
                if size >= TITLE_MIN_IMAGE && g.in_process() && !loaded_by_windows(g, r.base) {
                    OTHER_STAMP.store(stamp, Ordering::Relaxed);
                }
            }
        }
        at = r.base + r.size.max(0x1000);
    }
    None
}
