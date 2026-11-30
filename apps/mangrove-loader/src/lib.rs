use std::ffi::{c_void, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{DisableThreadLibraryCalls, GetModuleFileNameW, LoadLibraryW};
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows_sys::Win32::System::Threading::CreateThread;

include!(concat!(env!("OUT_DIR"), "/directives.rs"));

const TRAINER: &str = "mangrove_dll.dll";

fn module_path(module: HMODULE) -> PathBuf {
    let mut buf = vec![0u16; 2048];
    let n = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    PathBuf::from(OsString::from_wide(&buf[..n]))
}

unsafe extern "system" fn start(module: *mut c_void) -> u32 {
    let me = module_path(module as HMODULE);
    let Some(here) = me.parent() else { return 0 };
    let dir = std::env::var_os("MANGROVE_DIR").map(PathBuf::from).unwrap_or_else(|| here.join("mangrove"));
    let dll = dir.join(TRAINER);
    let note = here.join("mangrove-loader.txt");
    if !dll.exists() {
        let _ = std::fs::write(&note, format!("Mangrove was not loaded: {} is missing.\r\n", dll.display()));
        return 0;
    }
    let wide: Vec<u16> = dll.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let loaded = unsafe { LoadLibraryW(wide.as_ptr()) };
    if loaded.is_null() {
        let _ = std::fs::write(&note, format!("Mangrove was not loaded: Windows refused {}.\r\n", dll.display()));
    } else if note.exists() {
        let _ = std::fs::remove_file(&note);
    }
    0
}

#[no_mangle]
#[allow(clippy::missing_safety_doc)]
pub unsafe extern "system" fn DllMain(module: HMODULE, reason: u32, _reserved: *mut c_void) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        unsafe {
            DisableThreadLibraryCalls(module);
            CreateThread(std::ptr::null(), 0, Some(start), module, 0, std::ptr::null_mut());
        }
    }
    1
}
