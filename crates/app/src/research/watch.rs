use crate::*;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use windows_sys::Win32::Foundation::{CloseHandle, EXCEPTION_SINGLE_STEP};
use windows_sys::Win32::System::Diagnostics::Debug::{
    AddVectoredExceptionHandler, GetThreadContext, RemoveVectoredExceptionHandler, SetThreadContext, CONTEXT,
    EXCEPTION_POINTERS,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetCurrentThreadId, OpenThread, ResumeThread, SuspendThread,
};

const SLOTS: usize = 256;

const DEPTH: usize = 7;

const STACK_SCAN: usize = 0x80;

const CONTEXT_DEBUG_REGISTERS: u32 = 0x0010_0010;

const THREAD_ACCESS: u32 = 0x0002 | 0x0008 | 0x0010;

const EXCEPTION_CONTINUE_EXECUTION: i32 = -1;

const EXCEPTION_CONTINUE_SEARCH: i32 = 0;

const RESUME_FLAG: u32 = 0x1_0000;

static KEYS: [AtomicU64; SLOTS] = [const { AtomicU64::new(0) }; SLOTS];

static COUNTS: [AtomicU64; SLOTS] = [const { AtomicU64::new(0) }; SLOTS];

static CHAINS: [[AtomicU64; DEPTH]; SLOTS] = [const { [const { AtomicU64::new(0) }; DEPTH] }; SLOTS];

static IMAGE: AtomicU64 = AtomicU64::new(0);

static IMAGE_END: AtomicU64 = AtomicU64::new(0);

static EXECUTE: AtomicU64 = AtomicU64::new(0);

static NONZERO_AT: AtomicU64 = AtomicU64::new(0);

const LOG_CAP: usize = 16384;

static LOG_AT: AtomicU64 = AtomicU64::new(0);

static LOG_N: AtomicU64 = AtomicU64::new(0);

static LOG: [[AtomicU64; 7]; LOG_CAP] = [const { [const { AtomicU64::new(0) }; 7] }; LOG_CAP];

#[repr(C, align(16))]
struct Aligned(CONTEXT);

fn returns_here(q: u64) -> bool {
    let (lo, hi) = (IMAGE.load(Ordering::Relaxed), IMAGE_END.load(Ordering::Relaxed));
    if q < lo + 8 || q >= hi {
        return false;
    }
    let b = |back: u64| unsafe { *((q - back) as *const u8) };
    b(5) == 0xE8
        || (b(2) == 0xFF && b(1) & 0x38 == 0x10)
        || (b(3) == 0xFF && b(2) & 0x38 == 0x10)
        || (b(6) == 0xFF && b(5) & 0x38 == 0x10)
        || (b(7) == 0xFF && b(6) & 0x38 == 0x10)
}

fn note(chain: [u64; DEPTH]) {
    let key = chain.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, v| (h ^ v).wrapping_mul(0x100_0000_01b3)) | 1;
    let mut i = (key as usize) % SLOTS;
    for _ in 0..SLOTS {
        match KEYS[i].compare_exchange(0, key, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => {
                for (d, v) in chain.iter().enumerate() {
                    CHAINS[i][d].store(*v, Ordering::Relaxed);
                }
                COUNTS[i].fetch_add(1, Ordering::Relaxed);
                return;
            }
            Err(cur) if cur == key => {
                COUNTS[i].fetch_add(1, Ordering::Relaxed);
                return;
            }
            Err(_) => i = (i + 1) % SLOTS,
        }
    }
}

unsafe extern "system" fn handler(info: *mut EXCEPTION_POINTERS) -> i32 {
    let rec = unsafe { &*(*info).ExceptionRecord };
    if rec.ExceptionCode != EXCEPTION_SINGLE_STEP {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    let ctx = unsafe { &mut *(*info).ContextRecord };
    if ctx.Dr6 & 0xF == 0 {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    let watched = NONZERO_AT.load(Ordering::Relaxed);
    if watched != 0 && unsafe { *(watched as *const u8) } == 0 {
        ctx.Dr6 = 0;
        return EXCEPTION_CONTINUE_EXECUTION;
    }
    let log_at = LOG_AT.load(Ordering::Relaxed);
    if log_at != 0 {
        let i = LOG_N.fetch_add(1, Ordering::Relaxed) as usize;
        if i < LOG_CAP {
            let row = &LOG[i];
            row[0].store(unsafe { core::arch::x86_64::_rdtsc() }, Ordering::Relaxed);
            row[1].store(ctx.Rip, Ordering::Relaxed);
            let block = log_at & !0xf;
            row[2].store(unsafe { *(block as *const u64) }, Ordering::Relaxed);
            row[3].store(unsafe { *((block + 8) as *const u64) }, Ordering::Relaxed);
            let mut n = 4;
            let sp = ctx.Rsp;
            for k in 0..STACK_SCAN {
                if n >= 7 {
                    break;
                }
                let q = unsafe { *((sp + k as u64 * 8) as *const u64) };
                if returns_here(q) {
                    row[n].store(q, Ordering::Relaxed);
                    n += 1;
                }
            }
            for slot in row.iter().take(7).skip(n) {
                slot.store(0, Ordering::Relaxed);
            }
        }
        ctx.Dr6 = 0;
        return EXCEPTION_CONTINUE_EXECUTION;
    }
    let mut chain = [0u64; DEPTH];
    chain[0] = ctx.Rip;
    let mut n = 1;
    let execute = EXECUTE.load(Ordering::Relaxed) != 0;
    if execute {
        chain[1] = ctx.Rcx;
        chain[2] = ctx.Rdx;
        chain[3] = ctx.Rsi;
        chain[4] = ctx.Rdi;
        n = 5;
    }
    let sp = ctx.Rsp;
    for k in 0..STACK_SCAN {
        if n >= DEPTH {
            break;
        }
        let q = unsafe { *((sp + k as u64 * 8) as *const u64) };
        if returns_here(q) {
            chain[n] = q;
            n += 1;
        }
    }
    note(chain);
    ctx.Dr6 = 0;
    if execute {
        ctx.EFlags |= RESUME_FLAG;
    }
    EXCEPTION_CONTINUE_EXECUTION
}

fn set_all(addr: u64, dr7: u64) -> usize {
    let mut done = 0;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snap.is_null() || snap as isize == -1 {
            return 0;
        }
        let me = GetCurrentProcessId();
        let this = GetCurrentThreadId();
        let mut e: THREADENTRY32 = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut ok = Thread32First(snap, &mut e) != 0;
        while ok {
            if e.th32OwnerProcessID == me && e.th32ThreadID != this {
                let t = OpenThread(THREAD_ACCESS, 0, e.th32ThreadID);
                if !t.is_null() {
                    if SuspendThread(t) != u32::MAX {
                        let mut c: Aligned = std::mem::zeroed();
                        c.0.ContextFlags = CONTEXT_DEBUG_REGISTERS;
                        if GetThreadContext(t, &mut c.0) != 0 {
                            c.0.Dr0 = addr;
                            c.0.Dr6 = 0;
                            c.0.Dr7 = dr7;
                            if SetThreadContext(t, &c.0) != 0 {
                                done += 1;
                            }
                        }
                        ResumeThread(t);
                    }
                    CloseHandle(t);
                }
            }
            ok = Thread32Next(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    done
}

fn image_range(g: &Game) -> (u64, u64) {
    let size = g.u32_at(g.base + 0x3c).and_then(|pe| g.u32_at(g.base + u64::from(pe) + 0x50)).unwrap_or(0);
    (g.base, g.base + u64::from(size))
}

pub(crate) fn watch_access(addr: u64, len: u64, seconds: u64) -> String {
    let writes_only = len & 0x30 != 0;
    let nonzero = len & 0x20 != 0;
    let len = len & 0xf;
    NONZERO_AT.store(if nonzero { addr } else { 0 }, Ordering::Relaxed);
    let execute = len == 0;
    if !execute && (!addr.is_multiple_of(len) || !matches!(len, 1 | 2 | 4 | 8)) {
        return "the address must be aligned to the length (1, 2, 4 or 8; 0 = execute)".into();
    }
    let Some(g) = find_game() else {
        return "no game".into();
    };
    let (lo, hi) = image_range(&g);
    if hi <= lo {
        return "cannot read the game's image size".into();
    }
    IMAGE.store(lo, Ordering::Relaxed);
    IMAGE_END.store(hi, Ordering::Relaxed);
    EXECUTE.store(u64::from(execute), Ordering::Relaxed);
    for i in 0..SLOTS {
        KEYS[i].store(0, Ordering::Relaxed);
        COUNTS[i].store(0, Ordering::Relaxed);
    }
    let size = match len {
        1 => 0b00,
        2 => 0b01,
        8 => 0b10,
        _ => 0b11,
    };
    let dr7 = if execute { 1 } else { 1 | ((if writes_only { 0b01 } else { 0b11 }) << 16) | (size << 18) };
    let veh = unsafe { AddVectoredExceptionHandler(1, Some(handler)) };
    if veh.is_null() {
        return "no exception handler".into();
    }
    let armed = set_all(addr, dr7);
    std::thread::sleep(Duration::from_secs(seconds));
    let cleared = set_all(0, 0);
    std::thread::sleep(Duration::from_millis(200));
    unsafe { RemoveVectoredExceptionHandler(veh) };
    let mut hits: Vec<(Vec<u64>, u64)> = (0..SLOTS)
        .filter(|&i| KEYS[i].load(Ordering::Relaxed) != 0)
        .map(|i| {
            ((0..DEPTH).map(|d| CHAINS[i][d].load(Ordering::Relaxed)).collect(), COUNTS[i].load(Ordering::Relaxed))
        })
        .collect();
    hits.sort_by_key(|h| std::cmp::Reverse(h.1));
    let show = |v: u64| {
        if v >= lo && v < hi {
            format!("0x{:x}", v - lo + 0x1_4000_0000)
        } else {
            format!("0x{v:x}")
        }
    };
    let list: Vec<String> = hits
        .iter()
        .take(60)
        .map(|(c, n)| {
            format!("x{n} {}", c.iter().filter(|&&v| v != 0).map(|&v| show(v)).collect::<Vec<_>>().join(" < "))
        })
        .collect();
    format!("{armed} threads armed, {cleared} cleared; {} chains: {}", hits.len(), list.join("; "))
}

pub(crate) fn watch_log(addr: u64, seconds: u64) -> String {
    if !addr.is_multiple_of(4) {
        return "the address must be aligned to 4".into();
    }
    let Some(g) = find_game() else {
        return "no game".into();
    };
    let (lo, hi) = image_range(&g);
    if hi <= lo {
        return "cannot read the game's image size".into();
    }
    IMAGE.store(lo, Ordering::Relaxed);
    IMAGE_END.store(hi, Ordering::Relaxed);
    EXECUTE.store(0, Ordering::Relaxed);
    NONZERO_AT.store(0, Ordering::Relaxed);
    LOG_N.store(0, Ordering::Relaxed);
    LOG_AT.store(addr, Ordering::Relaxed);
    let dr7 = 1 | (0b01 << 16) | (0b11 << 18);
    let veh = unsafe { AddVectoredExceptionHandler(1, Some(handler)) };
    if veh.is_null() {
        LOG_AT.store(0, Ordering::Relaxed);
        return "no exception handler".into();
    }
    let t0 = unsafe { core::arch::x86_64::_rdtsc() };
    let w0 = std::time::Instant::now();
    let armed = set_all(addr, dr7);
    std::thread::sleep(Duration::from_secs(seconds));
    let cleared = set_all(0, 0);
    std::thread::sleep(Duration::from_millis(200));
    unsafe { RemoveVectoredExceptionHandler(veh) };
    LOG_AT.store(0, Ordering::Relaxed);
    let ticks_per_ms = (unsafe { core::arch::x86_64::_rdtsc() } - t0) as f64 / w0.elapsed().as_secs_f64() / 1000.0;
    let n = (LOG_N.load(Ordering::Relaxed) as usize).min(LOG_CAP);
    let show = |v: u64| {
        if v >= lo && v < hi {
            format!("0x{:x}", v - lo + 0x1_4000_0000)
        } else {
            format!("0x{v:x}")
        }
    };
    let mut out = String::from("ms\trip\tx\ty\tz\tw\tcallers\n");
    for row in LOG.iter().take(n) {
        let r: Vec<u64> = row.iter().map(|a| a.load(Ordering::Relaxed)).collect();
        let f = |v: u64, hi_half: bool| f32::from_bits(if hi_half { (v >> 32) as u32 } else { v as u32 });
        out.push_str(&format!(
            "{:.2}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}\n",
            r[0].wrapping_sub(t0) as f64 / ticks_per_ms,
            show(r[1]),
            f(r[2], false),
            f(r[2], true),
            f(r[3], false),
            f(r[3], true),
            r[4..].iter().filter(|&&v| v != 0).map(|&v| show(v)).collect::<Vec<_>>().join(" < ")
        ));
    }
    let path = data_dir().join(format!("watch-log-{:x}.tsv", addr));
    let wrote = std::fs::write(&path, out).is_ok();
    format!("{armed} threads armed, {cleared} cleared; {n} writes logged -> {} ({wrote})", path.display())
}
