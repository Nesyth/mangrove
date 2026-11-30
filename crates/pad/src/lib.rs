use std::sync::Mutex;
use std::time::Duration;

use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_List_SizeW, CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CR_SUCCESS,
};
use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Threading::{CreateEventW, ResetEvent, SetEvent};

const HID: GUID = GUID::from_u128(0x4d1e55b2_f16f_11cf_88cb_001111000030);
const NAMES: [&str; 2] = ["vid_054c&pid_0ce6", "vid_054c&pid_0df2"];

pub const UP: u32 = 1 << 0;
pub const DOWN: u32 = 1 << 1;
pub const LEFT: u32 = 1 << 2;
pub const RIGHT: u32 = 1 << 3;
pub const CROSS: u32 = 1 << 4;
pub const CIRCLE: u32 = 1 << 5;
pub const SQUARE: u32 = 1 << 6;
pub const TRIANGLE: u32 = 1 << 7;
pub const L1: u32 = 1 << 8;
pub const R1: u32 = 1 << 9;
pub const L3: u32 = 1 << 10;
pub const R3: u32 = 1 << 11;
pub const HOME: u32 = 1 << 12;
pub const MIC: u32 = 1 << 13;
pub const TOUCH: u32 = 1 << 14;
pub const OPTIONS: u32 = 1 << 15;

#[derive(Clone, Copy, Default, Debug)]
pub struct Pad {
    pub buttons: u32,
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    pub l2: f32,
    pub r2: f32,
}

static LAST: Mutex<Option<Pad>> = Mutex::new(None);

pub fn latest() -> Option<Pad> {
    static START: std::sync::Once = std::sync::Once::new();
    START.call_once(|| {
        std::thread::spawn(reader);
    });
    *LAST.lock().unwrap_or_else(|e| e.into_inner())
}

fn reader() {
    loop {
        let Some(path) = find() else {
            std::thread::sleep(Duration::from_secs(2));
            continue;
        };
        let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        let h = unsafe {
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE || h.is_null() {
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        let mut buf = [0u8; 128];
        loop {
            let mut got = 0u32;
            let ok = unsafe { ReadFile(h, buf.as_mut_ptr(), buf.len() as u32, &mut got, std::ptr::null_mut()) };
            if ok == 0 {
                break;
            }
            if let Some(p) = parse(&buf[..got as usize]) {
                *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(p);
            }
        }
        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
        unsafe { CloseHandle(h) };
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn find() -> Option<String> {
    let mut len = 0u32;
    if unsafe {
        CM_Get_Device_Interface_List_SizeW(&mut len, &HID, std::ptr::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT)
    } != CR_SUCCESS
        || len < 2
    {
        return None;
    }
    let mut list = vec![0u16; len as usize];
    if unsafe {
        CM_Get_Device_Interface_ListW(
            &HID,
            std::ptr::null(),
            list.as_mut_ptr(),
            len,
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        )
    } != CR_SUCCESS
    {
        return None;
    }
    list.split(|&c| c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).find(|p| {
        let l = p.to_ascii_lowercase();
        NAMES.iter().any(|n| l.contains(n))
    })
}

fn parse(r: &[u8]) -> Option<Pad> {
    let (s, l2, r2, b) = match (r.first()?, r.len()) {
        (0x01, n) if n >= 64 => (&r[1..5], r[5], r[6], [r[8], r[9], r[10]]),
        (0x31, n) if n >= 12 => (&r[2..6], r[6], r[7], [r[9], r[10], r[11]]),
        (0x01, n) if n >= 10 => (&r[1..5], r[8], r[9], [r[5], r[6], r[7]]),
        _ => return None,
    };
    let axis = |v: u8| ((f32::from(v) - 127.5) / 127.5).clamp(-1.0, 1.0);
    let mut buttons = match b[0] & 0x0f {
        0 => UP,
        1 => UP | RIGHT,
        2 => RIGHT,
        3 => DOWN | RIGHT,
        4 => DOWN,
        5 => DOWN | LEFT,
        6 => LEFT,
        7 => UP | LEFT,
        _ => 0,
    };
    for (byte, bit, x) in [
        (0, 0x10, SQUARE),
        (0, 0x20, CROSS),
        (0, 0x40, CIRCLE),
        (0, 0x80, TRIANGLE),
        (1, 0x01, L1),
        (1, 0x02, R1),
        (1, 0x20, OPTIONS),
        (1, 0x40, L3),
        (1, 0x80, R3),
        (2, 0x01, HOME),
        (2, 0x02, TOUCH),
        (2, 0x04, MIC),
    ] {
        if b[byte] & bit != 0 {
            buttons |= x;
        }
    }
    Some(Pad {
        buttons,
        lx: axis(s[0]),
        ly: -axis(s[1]),
        rx: axis(s[2]),
        ry: -axis(s[3]),
        l2: f32::from(l2) / 255.0,
        r2: f32::from(r2) / 255.0,
    })
}

pub struct Flag(HANDLE);
unsafe impl Send for Flag {}
unsafe impl Sync for Flag {}

impl Flag {
    pub fn new(name: &str) -> Flag {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        Flag(unsafe { CreateEventW(std::ptr::null(), 1, 0, wide.as_ptr()) })
    }
    pub fn set(&self, on: bool) {
        if !self.0.is_null() {
            unsafe {
                if on {
                    SetEvent(self.0);
                } else {
                    ResetEvent(self.0);
                }
            }
        }
    }
}
