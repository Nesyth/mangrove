use crate::*;
use std::time::{Duration, Instant};

use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FindClose, FindFirstFileW, FindNextFileW, FlushFileBuffers, ReadFile, WriteFile, FILE_GENERIC_READ,
    FILE_GENERIC_WRITE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, WIN32_FIND_DATAW,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, WaitNamedPipeW, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};

const PREFIX: &str = "mangrove-";

const MAX_REQUEST: usize = 1 << 16;

fn pipe_path(name: &str) -> String {
    format!(r"\\.\pipe\{name}")
}

fn read_exact(h: HANDLE, out: &mut [u8]) -> bool {
    let mut at = 0;
    while at < out.len() {
        let mut got = 0u32;
        let ok =
            unsafe { ReadFile(h, out[at..].as_mut_ptr(), (out.len() - at) as u32, &mut got, std::ptr::null_mut()) };
        if ok == 0 || got == 0 {
            return false;
        }
        at += got as usize;
    }
    true
}

fn write_all(h: HANDLE, bytes: &[u8]) -> bool {
    let mut at = 0;
    while at < bytes.len() {
        let mut put = 0u32;
        let chunk = (bytes.len() - at).min(1 << 20) as u32;
        let ok = unsafe { WriteFile(h, bytes[at..].as_ptr(), chunk, &mut put, std::ptr::null_mut()) };
        if ok == 0 || put == 0 {
            return false;
        }
        at += put as usize;
    }
    true
}

fn serve(h: HANDLE) {
    let mut len = [0u8; 4];
    if read_exact(h, &mut len) {
        let n = u32::from_le_bytes(len) as usize;
        let mut body = vec![0u8; n.min(MAX_REQUEST)];
        if n <= MAX_REQUEST && read_exact(h, &mut body) {
            let args: Vec<String> =
                String::from_utf8_lossy(&body).split('\0').filter(|s| !s.is_empty()).map(String::from).collect();
            log(&format!("pipe: {}", args.join(" ")));
            let out = capture(|| {
                if !cli::run(&args) {
                    log(&format!("unknown command: {}", args.join(" ")));
                }
            });
            write_all(h, out.as_bytes());
            unsafe { FlushFileBuffers(h) };
        }
    }
    unsafe {
        DisconnectNamedPipe(h);
        CloseHandle(h);
    }
}

pub(crate) fn pipe_loop() {
    let name = wide(&pipe_path(&format!("{PREFIX}{}", std::process::id())));
    loop {
        let h = unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                1 << 16,
                1 << 16,
                0,
                std::ptr::null(),
            )
        };
        if h == INVALID_HANDLE_VALUE {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }
        let connected = unsafe { ConnectNamedPipe(h, std::ptr::null_mut()) } != 0
            || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
        if !connected {
            unsafe { CloseHandle(h) };
            continue;
        }
        let raw = h as usize;
        std::thread::spawn(move || serve(raw as HANDLE));
    }
}

fn mangrove_pipes() -> Vec<String> {
    let mut out = Vec::new();
    let pattern = wide(&pipe_path("*"));
    let mut d: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let f = unsafe { FindFirstFileW(pattern.as_ptr(), &mut d) };
    if f == INVALID_HANDLE_VALUE {
        return out;
    }
    loop {
        let len = d.cFileName.iter().position(|&c| c == 0).unwrap_or(0);
        let name = String::from_utf16_lossy(&d.cFileName[..len]);
        if name.starts_with(PREFIX) {
            out.push(name);
        }
        if unsafe { FindNextFileW(f, &mut d) } == 0 {
            break;
        }
    }
    unsafe { FindClose(f) };
    out
}

fn open_pipe(name: &str) -> Option<HANDLE> {
    let path = wide(&pipe_path(name));
    let started = Instant::now();
    loop {
        let h = unsafe {
            CreateFileW(
                path.as_ptr(),
                FILE_GENERIC_READ | FILE_GENERIC_WRITE,
                0,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if h != INVALID_HANDLE_VALUE {
            return Some(h);
        }
        if unsafe { GetLastError() } != ERROR_PIPE_BUSY || started.elapsed() > Duration::from_secs(10) {
            return None;
        }
        unsafe { WaitNamedPipeW(path.as_ptr(), 2000) };
    }
}

pub(crate) fn send(args: &[String]) -> Option<String> {
    let h = mangrove_pipes().into_iter().find_map(|n| open_pipe(&n))?;
    let body = args.join("\0");
    let mut msg = (body.len() as u32).to_le_bytes().to_vec();
    msg.extend_from_slice(body.as_bytes());
    let mut reply = Vec::new();
    if write_all(h, &msg) {
        let mut buf = vec![0u8; 1 << 16];
        loop {
            let mut got = 0u32;
            let ok = unsafe { ReadFile(h, buf.as_mut_ptr(), buf.len() as u32, &mut got, std::ptr::null_mut()) };
            if ok == 0 || got == 0 {
                break;
            }
            reply.extend_from_slice(&buf[..got as usize]);
        }
    }
    unsafe { CloseHandle(h) };
    Some(String::from_utf8_lossy(&reply).into_owned())
}
