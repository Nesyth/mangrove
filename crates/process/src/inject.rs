use std::ffi::c_void;
use std::path::Path;

use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::{
    VirtualAllocEx, VirtualFreeEx, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE,
};
use windows_sys::Win32::System::Threading::{
    CreateRemoteThread, GetExitCodeThread, OpenMutexW, OpenProcess, WaitForSingleObject, PROCESS_CREATE_THREAD,
    PROCESS_QUERY_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
};

use crate::wide;

const SYNCHRONIZE: u32 = 0x0010_0000;

pub fn loaded_marker(pid: u32) -> String {
    format!(r"Local\MangroveInProcess.{pid}")
}

pub fn is_loaded_in(pid: u32) -> bool {
    let name = wide(&loaded_marker(pid));
    let m = unsafe { OpenMutexW(SYNCHRONIZE, 0, name.as_ptr()) };
    if m.is_null() {
        return false;
    }
    unsafe { CloseHandle(m) };
    true
}

pub fn inject(pid: u32, dll: &Path) -> Result<(), String> {
    if !dll.exists() {
        return Err(format!("{} is missing", dll.display()));
    }
    if is_loaded_in(pid) {
        return Ok(());
    }
    let path: Vec<u16> = dll.as_os_str().encode_wide_nul();
    let bytes = path.len() * 2;
    unsafe {
        let p = OpenProcess(
            PROCESS_CREATE_THREAD
                | PROCESS_QUERY_INFORMATION
                | PROCESS_VM_OPERATION
                | PROCESS_VM_READ
                | PROCESS_VM_WRITE,
            0,
            pid,
        );
        if p.is_null() {
            return Err(format!("cannot open process {pid}"));
        }
        let result = (|| {
            let at = VirtualAllocEx(p, std::ptr::null(), bytes, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
            if at.is_null() {
                return Err("no memory in the game process".to_string());
            }
            let mut put = 0usize;
            let wrote = WriteProcessMemory(p, at, path.as_ptr().cast(), bytes, &mut put) != 0 && put == bytes;
            let kernel = GetModuleHandleW(wide("kernel32.dll").as_ptr());
            let load = GetProcAddress(kernel, c"LoadLibraryW".as_ptr().cast());
            let r = match (wrote, load) {
                (true, Some(load)) => {
                    let start: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(load);
                    let t = CreateRemoteThread(p, std::ptr::null(), 0, Some(start), at, 0, std::ptr::null_mut());
                    if t.is_null() {
                        Err("the loader thread did not start".to_string())
                    } else {
                        let done = WaitForSingleObject(t, 15_000) == WAIT_OBJECT_0;
                        let mut code = 0u32;
                        GetExitCodeThread(t, &mut code);
                        CloseHandle(t);
                        match (done, code) {
                            (false, _) => Err("the loader thread did not finish".to_string()),
                            (true, 0) => Err("the game did not load the DLL".to_string()),
                            _ => Ok(()),
                        }
                    }
                }
                _ => Err("cannot write the DLL path".to_string()),
            };
            VirtualFreeEx(p, at, 0, MEM_RELEASE);
            r
        })();
        CloseHandle(p);
        result
    }
}

trait WideNul {
    fn encode_wide_nul(&self) -> Vec<u16>;
}

impl WideNul for std::ffi::OsStr {
    fn encode_wide_nul(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().chain(std::iter::once(0)).collect()
    }
}
