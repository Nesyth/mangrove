use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::HANDLE;

use mangrove_process::{log, Game};

const STUB: &[u8] = include_bytes!("hook_stub.bin");
const TRAMP: u64 = 0x1cb;
const VERSION: u64 = 0x5648_4b3c;
pub const PLAIN_NATIVE: u64 = 0x4d0_22c0;
const SITE_RVA: u64 = 0x3de_745c;
const GLOBAL_RVA: u64 = 0x98c_1810;
const ORIG: [u8; 7] = [0x4c, 0x03, 0x3d, 0xad, 0xa3, 0xad, 0x05];
const RING: u64 = 0x1000;
const SLOTS: u64 = 0x2000;
const RECORD: u64 = 128;

const TLS_PROBE_RVA: u64 = 0x4f6_1f00;

struct State {
    pid: u32,
    data: u64,
    handle: (u64, u64),
    owner: u32,
    main: Vec<u32>,
    found_at: Instant,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

pub struct HookLock(usize);

impl HookLock {
    pub fn take() -> HookLock {
        use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
        static MUTEX: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let m = *MUTEX.get_or_init(|| {
            let name: Vec<u16> = r"Local\MangroveHook".encode_utf16().chain(Some(0)).collect();
            unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) as usize }
        });
        if m != 0 {
            unsafe { WaitForSingleObject(m as HANDLE, windows_sys::Win32::System::Threading::INFINITE) };
        }
        HookLock(m)
    }
}

impl Drop for HookLock {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe { windows_sys::Win32::System::Threading::ReleaseMutex(self.0 as HANDLE) };
        }
    }
}

pub fn put(g: &Game, at: u64, v: u64) -> bool {
    g.write(at, &v.to_le_bytes())
}

fn install(g: &Game) -> Option<u64> {
    let site = g.base + SITE_RVA;
    let cur = g.read::<7>(site)?;
    if cur[0] == 0xe9 {
        let rel = i32::from_le_bytes(cur[1..5].try_into().unwrap()) as i64;
        let data = (site as i64 + 5 + rel) as u64 + 0x1000;
        if g.read::<8>(data + 0x3f8).map(u64::from_le_bytes) == Some(VERSION) {
            return Some(data);
        }
        log("hook: an older hook is in: replaced");
        g.patch_code(site, &ORIG);
    } else if cur != ORIG {
        log(&format!("hook: unexpected bytes at the site {cur:02x?}"));
        return None;
    }
    let cave = g.alloc_code_below_image(0x20_0000, 0x11_0000).unwrap_or(0);
    if cave == 0 || site.abs_diff(cave) > 0x7fff_0000 {
        log("hook: no memory near the image");
        return None;
    }
    let data = cave + 0x1000;
    let mut code = STUB.to_vec();
    for (ph, val) in [
        (0x1111_1111_1111_1111u64, g.base + GLOBAL_RVA),
        (0x2222_2222_2222_2222, data),
        (0x3333_3333_3333_3333, g.base),
        (0x4444_4444_4444_4444, site + 7),
        (0x5555_5555_5555_5555, cave + TRAMP),
    ] {
        let p = ph.to_le_bytes();
        let mut i = 0;
        while i + 8 <= code.len() {
            if code[i..i + 8] == p {
                code[i..i + 8].copy_from_slice(&val.to_le_bytes());
                i += 8;
            } else {
                i += 1;
            }
        }
    }
    if !g.write(cave, &code) || !g.write(data, &[0u8; 0x110]) || !put(g, data + 0x3f8, VERSION) {
        return None;
    }
    let mut jmp = [0xe9u8, 0, 0, 0, 0, 0x66, 0x90];
    jmp[1..5].copy_from_slice(&((cave as i64 - (site as i64 + 5)) as i32).to_le_bytes());
    let ok = g.patch_code(site, &jmp);
    log(&format!("hook: {} at 0x{site:x} -> 0x{cave:x}", if ok { "installed" } else { "NOT installed" }));
    ok.then_some(data)
}

pub fn call_plain(g: &Game, rva: u64, args: &[u64]) -> Option<u64> {
    let _lock = HookLock::take();
    let (data, _) = ready(g, false)?;
    put(g, data + 0x3c0, 0);
    put(g, data + 0x3e0, 0);
    let mut a = [0u64; 8];
    a[..args.len().min(8)].copy_from_slice(&args[..args.len().min(8)]);
    request(g, data, g.base + rva, true, &a, 1).map(|r| r[1])
}

pub fn call_native(g: &Game, rva: u64, args: &[u64], retc: u32) -> Option<[u64; 8]> {
    let head = g.read::<24>(g.base + rva)?;
    if !head.windows(4).any(|w| w == [0x83, 0x79, 0x10, 0x00]) {
        log(&format!("hook: 0x{rva:x} is not a native, not called"));
        return None;
    }
    let _lock = HookLock::take();
    let (data, _) = ready(g, false)?;
    put(g, data + 0x3c0, 0);
    put(g, data + 0x3e0, 0);
    request(g, data, g.base + rva, false, args, retc)
}

type Found = (u64, (u64, u64), u32, Vec<u32>);

fn find_player(g: &Game, data: u64) -> Option<Found> {
    put(g, data + 8, 1);
    std::thread::sleep(Duration::from_millis(1500));
    let count = u64::from_le_bytes(g.read::<8>(data)?);
    let ring = g.read_vec(data + RING, (SLOTS * RECORD) as usize)?;
    put(g, data + 8, 0);
    let n = count.min(SLOTS);
    let rec = |i: u64| {
        let o = ((i % SLOTS) * RECORD) as usize;
        let r = &ring[o..o + RECORD as usize];
        let q = |k: usize| u64::from_le_bytes(r[k..k + 8].try_into().unwrap());
        (r[4], q(8), q(16), q(24))
    };
    let is_id = |v: u64| v >> 52 == 0 && v >> 48 != 0;
    let mut keys: HashMap<u64, u32> = HashMap::new();
    for i in count - n..count {
        let (argc, _, a0, a1) = rec(i);
        if argc >= 2 && a0 >> 40 != 0 && is_id(a1) {
            *keys.entry(a0).or_default() += 1;
        }
    }
    let key = keys.into_iter().max_by_key(|&(_, c)| c)?.0;
    let mut pairs: HashMap<u64, u32> = HashMap::new();
    let mut threads: HashMap<u64, u32> = HashMap::new();
    for i in count - n..count {
        let (argc, tid, a0, a1) = rec(i);
        if argc >= 2 && a0 == key && is_id(a1) {
            *pairs.entry(a1).or_default() += 1;
            *threads.entry(tid).or_default() += 1;
        }
    }
    let hi = pairs.into_iter().max_by_key(|&(_, c)| c)?.0;
    let mut plain: HashMap<u64, u32> = HashMap::new();
    let mut owners: HashMap<u32, u32> = HashMap::new();
    let mut calls: Vec<(u32, u32)> = Vec::new();
    for i in count - n..count {
        let o = ((i % SLOTS) * RECORD) as usize;
        let rva = u32::from_le_bytes(ring[o..o + 4].try_into().unwrap()) as u64;
        let thread = u32::from_le_bytes(ring[o + 8..o + 12].try_into().unwrap());
        if rva == PLAIN_NATIVE {
            *plain.entry(u64::from(thread)).or_default() += 1;
        }
        let inst = u32::from_le_bytes(ring[o + 12..o + 16].try_into().unwrap());
        if inst != 0 {
            *owners.entry(inst).or_default() += 1;
            calls.push((thread, inst));
        }
    }
    let main = phase_order(&calls);
    let tid = plain
        .into_iter()
        .max_by_key(|&(_, c)| c)
        .map(|t| t.0)
        .or_else(|| threads.into_iter().max_by_key(|&(_, c)| c).map(|t| t.0))?;
    let owner = owners.into_iter().max_by_key(|&(_, c)| c).map_or(0, |t| t.0);
    Some((tid, (key, hi), owner, main))
}

fn phase_order(calls: &[(u32, u32)]) -> Vec<u32> {
    let mut owners: HashMap<u32, u32> = HashMap::new();
    let mut thread_scripts: HashMap<u32, std::collections::HashSet<u32>> = HashMap::new();
    let mut script_threads: HashMap<u32, std::collections::HashSet<u32>> = HashMap::new();
    for &(thread, inst) in calls.iter().filter(|c| c.1 != 0) {
        *owners.entry(inst).or_default() += 1;
        thread_scripts.entry(thread).or_default().insert(inst);
        script_threads.entry(inst).or_default().insert(thread);
    }
    let in_phase = |s: &u32| {
        script_threads
            .get(s)
            .is_some_and(|ts| ts.len() >= 2 || ts.iter().any(|t| thread_scripts.get(t).is_some_and(|ss| ss.len() > 2)))
    };
    let mut main: Vec<(u32, u32)> = owners.iter().filter(|(s, _)| in_phase(s)).map(|(&s, &c)| (s, c)).collect();
    main.sort_by_key(|&(s, c)| (std::cmp::Reverse(c), s));
    main.into_iter().map(|(s, _)| s).collect()
}

pub fn ready(g: &Game, fresh: bool) -> Option<(u64, (u64, u64))> {
    let _lock = HookLock::take();
    {
        let st = STATE.lock().ok()?;
        if let Some(s) = st.as_ref().filter(|s| s.pid == g.pid && !fresh) {
            let found = (s.data, s.handle);
            drop(st);
            return settle(g, found.0).then_some(found);
        }
    }
    let known = STATE.lock().ok()?.as_ref().filter(|s| s.pid == g.pid).map(|s| s.data);
    let data = match known {
        Some(d) => d,
        None => install(g)?,
    };
    let at = g.base + TLS_PROBE_RVA;
    let tls = match g.read::<5>(at) {
        Some(b) if b[0] == 0xe8 => {
            let thunk = (at as i64 + 5 + i64::from(i32::from_le_bytes(b[1..5].try_into().unwrap()))) as u64;
            g.read::<4>(thunk + 12).map_or(0, |d| u64::from(u32::from_le_bytes(d)))
        }
        _ => 0,
    };
    put(g, data + 0x3c8, tls);
    let (_, handle, owner, main) = find_player(g, data)?;
    put(g, data + 0x28, 0);
    put(g, data + 0x38, g.base + PLAIN_NATIVE);
    let before = STATE.lock().ok()?.as_ref().filter(|s| s.pid == g.pid).map(|s| (s.handle, s.owner));
    if before.is_none_or(|(h, o)| o != owner || h.1 & 0xffff_ffff != handle.1 & 0xffff_ffff) {
        log(&format!(
            "hook: image TLS 0x{tls:x}, player handle 0x{:x} 0x{:x}, owner script {owner}, script phase {main:?}",
            handle.0, handle.1
        ));
    }
    *STATE.lock().ok()? = Some(State { pid: g.pid, data, handle, owner, main, found_at: Instant::now() });
    Some((data, handle))
}

pub fn set_player_handle(g: &Game, handle: (u64, u64)) {
    if let Ok(mut st) = STATE.lock() {
        if let Some(s) = st.as_mut().filter(|s| s.pid == g.pid) {
            s.handle = handle;
        }
    }
}

pub fn prepare(g: &Game) -> bool {
    let _lock = HookLock::take();
    ready(g, true).is_some()
}

pub struct NativeCall {
    pub rva: u32,
    pub argc: u8,
    pub thread: u32,
    pub script: u32,
    pub args: [u64; 14],
}

pub fn watch(g: &Game, seconds: u64, only: &[u32]) -> Option<(u64, Vec<NativeCall>)> {
    let mut out = Vec::new();
    let total = watch_each(g, seconds, |c| {
        if only.is_empty() || only.contains(&c.rva) {
            out.push(c);
        }
    })?;
    Some((total, out))
}

static WATCHERS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn watch_each(g: &Game, seconds: u64, mut each: impl FnMut(NativeCall)) -> Option<u64> {
    let (data, mut seen) = {
        let _lock = HookLock::take();
        let (data, _) = ready(g, false)?;
        let seen = g.u64_at(data)?;
        WATCHERS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        put(g, data + 8, 1);
        (data, seen)
    };
    let started = Instant::now();
    let mut total = 0u64;
    while started.elapsed() < Duration::from_secs(seconds) {
        std::thread::sleep(Duration::from_millis(20));
        let Some(now) = g.u64_at(data) else { break };
        let new = now.saturating_sub(seen);
        total += new;
        let from = now - new.min(SLOTS);
        if let Some(ring) = g.read_vec(data + RING, (SLOTS * RECORD) as usize) {
            for i in from..now {
                let o = ((i % SLOTS) * RECORD) as usize;
                let r = &ring[o..o + RECORD as usize];
                let rva = u32::from_le_bytes(r[0..4].try_into().unwrap());
                let mut args = [0u64; 14];
                for (k, a) in args.iter_mut().enumerate() {
                    *a = u64::from_le_bytes(r[16 + k * 8..24 + k * 8].try_into().unwrap());
                }
                each(NativeCall {
                    rva,
                    argc: r[4],
                    thread: u32::from_le_bytes(r[8..12].try_into().unwrap()),
                    script: u32::from_le_bytes(r[12..16].try_into().unwrap()),
                    args,
                });
            }
        }
        seen = now;
    }
    let _lock = HookLock::take();
    if WATCHERS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst) == 1 {
        put(g, data + 8, 0);
    }
    Some(total)
}

pub fn found_ago(g: &Game) -> Option<Duration> {
    STATE.lock().ok()?.as_ref().filter(|s| s.pid == g.pid).map(|s| s.found_at.elapsed())
}

pub fn phase_scripts(g: &Game) -> Vec<u32> {
    STATE.lock().ok().and_then(|s| s.as_ref().filter(|s| s.pid == g.pid).map(|s| s.main.clone())).unwrap_or_default()
}

pub fn owner(g: &Game) -> u32 {
    STATE.lock().ok().and_then(|s| s.as_ref().filter(|s| s.pid == g.pid).map(|s| s.owner)).unwrap_or(0)
}

pub fn request(g: &Game, data: u64, func: u64, plain: bool, args: &[u64], retc: u32) -> Option<[u64; 8]> {
    request_then(g, data, func, plain, args, retc, 0)
}

pub fn request_then(
    g: &Game,
    data: u64,
    func: u64,
    plain: bool,
    args: &[u64],
    retc: u32,
    then: u64,
) -> Option<[u64; 8]> {
    let _lock = HookLock::take();
    if !settle(g, data) {
        return None;
    }
    put(g, data + 0x3f0, then);
    let r = request_inner(g, data, func, plain, args, retc);
    put(g, data + 0x3f0, 0);
    r
}

const REQUEST_STATE: u64 = 0x10;

const IDLE: u64 = 0;

const ASKED: u64 = 1;

const DONE: u64 = 2;

const RUNNING: u64 = 3;

const CLAIM_WAIT: Duration = Duration::from_secs(10);

const WINDOW_WAIT: Duration = Duration::from_millis(250);

const RUN_WAIT: Duration = Duration::from_secs(30);

fn settle(g: &Game, data: u64) -> bool {
    let at = data + REQUEST_STATE;
    let started = Instant::now();
    loop {
        match g.u64_at(at) {
            None => return false,
            Some(IDLE) => return true,
            Some(DONE) => {
                g.cas_u64(at, DONE, IDLE);
            }
            Some(ASKED) => {
                if g.cas_u64(at, ASKED, IDLE) == Some(ASKED) {
                    log("hook: an earlier request was never taken, withdrawn");
                    return true;
                }
            }
            Some(_) => {
                if started.elapsed() > RUN_WAIT {
                    log("hook: an earlier request is still running, nothing sent");
                    return false;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

const WINDOWS_TRIED: usize = 6;

enum Sent {
    Done([u64; 8]),
    NotTaken,
    Failed,
}

fn request_inner(g: &Game, data: u64, func: u64, plain: bool, args: &[u64], retc: u32) -> Option<[u64; 8]> {
    let _lock = HookLock::take();
    if !settle(g, data) {
        return None;
    }
    let asked = g.u64_at(data + 0x3c0).unwrap_or(0) as u32;
    let mut phase = phase_scripts(g);
    if phase.is_empty() {
        log("hook: no script of the game's script phase known, looking again");
        ready(g, true);
        phase = phase_scripts(g);
        put(g, data + 0x3c0, u64::from(asked));
    }
    let mut windows: Vec<u32> = Vec::new();
    if asked != 0 && phase.contains(&asked) {
        windows.push(asked);
    }
    windows.extend(phase.iter().copied().filter(|&s| s != asked).take(WINDOWS_TRIED));
    if windows.is_empty() {
        log(&format!("hook: request 0x{func:x}: no script of the game's script phase known yet, nothing sent"));
        return None;
    }
    if asked != 0 && windows[0] != asked {
        log(&format!(
            "hook: request 0x{func:x}: script {asked} runs outside the script phase, script {} takes it",
            windows[0]
        ));
    }
    put(g, data + 0x28, 0);
    put(g, data + 0x38, 0);
    let started = Instant::now();
    let mut out = None;
    'windows: loop {
        for &s in &windows {
            put(g, data + 0x3c0, u64::from(s));
            match send(g, data, func, plain, args, retc) {
                Sent::Done(r) => {
                    out = Some(r);
                    break 'windows;
                }
                Sent::NotTaken => {}
                Sent::Failed => break 'windows,
            }
            if started.elapsed() > CLAIM_WAIT {
                log(&format!(
                    "hook: request 0x{func:x} not taken by scripts {windows:?} in {} s, withdrawn",
                    CLAIM_WAIT.as_secs()
                ));
                break 'windows;
            }
        }
    }
    let waited = started.elapsed();
    if out.is_some() && waited > Duration::from_secs(1) {
        log(&format!("hook: request 0x{func:x} taken after {} ms", waited.as_millis()));
    }
    put(g, data + 0x3c0, u64::from(asked));
    out
}

fn send(g: &Game, data: u64, func: u64, plain: bool, args: &[u64], retc: u32) -> Sent {
    let mut a = [0u8; 128];
    for (i, v) in args.iter().take(16).enumerate() {
        a[i * 8..i * 8 + 8].copy_from_slice(&v.to_le_bytes());
    }
    g.write(data + 0x80, &a);
    g.write(data + 0x100, &[0u8; 64]);
    let mut ctx = [0u8; 0x40];
    ctx[0..8].copy_from_slice(&(data + 0x80).to_le_bytes());
    ctx[8..16].copy_from_slice(&(data + 0x100).to_le_bytes());
    ctx[16..20].copy_from_slice(&(args.len() as u32).to_le_bytes());
    ctx[20..24].copy_from_slice(&retc.to_le_bytes());
    g.write(data + 0x40, &ctx);
    put(g, data + 0x18, func);
    put(g, data + 0x20, plain as u64);
    put(g, data + REQUEST_STATE, ASKED);
    let started = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(2));
        let Some(st) = g.u64_at(data + REQUEST_STATE) else { return Sent::Failed };
        if st == DONE {
            g.cas_u64(data + REQUEST_STATE, DONE, IDLE);
            break;
        }
        if st == ASKED && started.elapsed() > WINDOW_WAIT {
            if g.cas_u64(data + REQUEST_STATE, ASKED, IDLE) == Some(ASKED) {
                return Sent::NotTaken;
            }
            continue;
        }
        if st == RUNNING && started.elapsed() > RUN_WAIT {
            log(&format!("hook: request 0x{func:x} still running after {} s", RUN_WAIT.as_secs()));
            return Sent::Failed;
        }
        if st == IDLE {
            log(&format!("hook: request 0x{func:x} was withdrawn by someone else"));
            return Sent::Failed;
        }
        if started.elapsed() > RUN_WAIT + WINDOW_WAIT {
            log(&format!("hook: request 0x{func:x} gave up in state {st}"));
            return Sent::Failed;
        }
    }
    let Some(r) = g.read::<64>(data + 0x100) else { return Sent::Failed };
    let mut out = [0u64; 8];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u64::from_le_bytes(r[i * 8..i * 8 + 8].try_into().unwrap());
    }
    Sent::Done(out)
}

pub fn pack(a: f32, b: f32) -> u64 {
    u64::from(a.to_bits()) | (u64::from(b.to_bits()) << 32)
}

#[cfg(test)]
mod tests {
    use super::phase_order;

    #[test]
    fn a_script_on_one_quiet_thread_is_not_a_phase_script() {
        assert!(phase_order(&[(1, 10), (1, 10), (1, 10)]).is_empty());
        assert!(phase_order(&[(1, 10), (1, 11), (2, 12)]).is_empty());
    }

    #[test]
    fn a_script_seen_on_two_threads_is_a_phase_script() {
        assert_eq!(phase_order(&[(1, 10), (2, 10), (3, 11)]), vec![10]);
    }

    #[test]
    fn a_thread_running_more_than_two_scripts_makes_them_all_phase_scripts() {
        assert_eq!(phase_order(&[(1, 10), (1, 11), (1, 12), (1, 12), (2, 13)]), vec![12, 10, 11]);
    }

    #[test]
    fn busiest_first_then_by_id() {
        let calls = [(1, 30), (2, 30), (1, 20), (2, 20), (1, 20), (3, 40), (4, 40), (5, 50)];
        assert_eq!(phase_order(&calls), vec![20, 30, 40]);
    }

    #[test]
    fn script_zero_is_ignored() {
        assert!(phase_order(&[(1, 0), (2, 0), (3, 0)]).is_empty());
        assert_eq!(phase_order(&[(1, 0), (1, 0), (1, 5), (2, 5)]), vec![5]);
    }
}
