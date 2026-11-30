use std::ffi::c_void;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::{
    VirtualAllocEx, VirtualFreeEx, VirtualProtectEx, VirtualQueryEx, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_RELEASE,
    MEM_RESERVE, PAGE_EXECUTE_READWRITE, PAGE_READWRITE,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, OpenThread, ResumeThread, SuspendThread,
    THREAD_SUSPEND_RESUME,
};

pub struct Game {
    h: HANDLE,
    pub pid: u32,
    pub base: u64,
    local: bool,
}

unsafe impl Send for Game {}

impl Drop for Game {
    fn drop(&mut self) {
        if !self.local {
            unsafe { CloseHandle(self.h) };
        }
    }
}

pub struct Region {
    pub base: u64,
    pub size: u64,
    pub committed: bool,
    pub allocation_start: bool,
    pub executable: bool,
}

impl Game {
    pub(crate) fn remote(h: HANDLE, pid: u32) -> Game {
        Game { h, pid, base: 0, local: false }
    }

    pub(crate) fn local() -> Game {
        Game { h: unsafe { GetCurrentProcess() }, pid: unsafe { GetCurrentProcessId() }, base: 0, local: true }
    }

    pub fn in_process(&self) -> bool {
        self.local
    }

    pub fn read<const N: usize>(&self, at: u64) -> Option<[u8; N]> {
        let mut b = [0u8; N];
        self.read_into(at, &mut b).then_some(b)
    }

    pub fn read_into(&self, at: u64, out: &mut [u8]) -> bool {
        let mut got = 0usize;
        let ok =
            unsafe { ReadProcessMemory(self.h, at as *const c_void, out.as_mut_ptr().cast(), out.len(), &mut got) };
        ok != 0 && got == out.len()
    }

    pub fn read_vec(&self, at: u64, len: usize) -> Option<Vec<u8>> {
        let mut v = vec![0u8; len];
        self.read_into(at, &mut v).then_some(v)
    }

    pub fn write(&self, at: u64, bytes: &[u8]) -> bool {
        let mut put = 0usize;
        let ok =
            unsafe { WriteProcessMemory(self.h, at as *const c_void, bytes.as_ptr().cast(), bytes.len(), &mut put) };
        ok != 0 && put == bytes.len()
    }

    pub fn cas_u64(&self, at: u64, current: u64, new: u64) -> Option<u64> {
        if self.local {
            if at == 0 || !at.is_multiple_of(8) || self.read::<8>(at).is_none() {
                return None;
            }
            let cell = unsafe { std::sync::atomic::AtomicU64::from_ptr(at as *mut u64) };
            return Some(
                match cell.compare_exchange(
                    current,
                    new,
                    std::sync::atomic::Ordering::SeqCst,
                    std::sync::atomic::Ordering::SeqCst,
                ) {
                    Ok(v) | Err(v) => v,
                },
            );
        }
        let was = self.u64_at(at)?;
        if was == current && !self.write(at, &new.to_le_bytes()) {
            return None;
        }
        Some(was)
    }

    pub fn u64_at(&self, at: u64) -> Option<u64> {
        self.read::<8>(at).map(u64::from_le_bytes)
    }

    pub fn u32_at(&self, at: u64) -> Option<u32> {
        self.read::<4>(at).map(u32::from_le_bytes)
    }

    pub fn read_f32x3_at(&self, at: u64) -> Option<[f32; 3]> {
        let b = self.read::<12>(at)?;
        Some([0, 4, 8].map(|o| f32::from_le_bytes(b[o..o + 4].try_into().unwrap())))
    }

    pub fn alive(&self) -> bool {
        self.read::<2>(self.base).is_some_and(|b| &b == b"MZ")
    }

    pub fn region(&self, at: u64) -> Option<Region> {
        let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        let n = unsafe {
            VirtualQueryEx(self.h, at as *const c_void, &mut mbi, std::mem::size_of::<MEMORY_BASIC_INFORMATION>())
        };
        (n != 0).then(|| Region {
            base: mbi.BaseAddress as u64,
            size: mbi.RegionSize as u64,
            committed: mbi.State == MEM_COMMIT,
            allocation_start: mbi.BaseAddress == mbi.AllocationBase,
            executable: mbi.Protect & 0xf0 != 0,
        })
    }

    pub fn alloc(&self, size: usize) -> Option<u64> {
        let a = unsafe { VirtualAllocEx(self.h, std::ptr::null(), size, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) };
        (!a.is_null()).then_some(a as u64)
    }

    pub fn alloc_code_below_image(&self, step: u64, size: usize) -> Option<u64> {
        (1..512u64).find_map(|k| {
            let want = (self.base - k * step) & !0xffff;
            let a = unsafe {
                VirtualAllocEx(self.h, want as *const c_void, size, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE)
            };
            (!a.is_null()).then_some(a as u64)
        })
    }

    pub fn free(&self, at: u64) {
        unsafe { VirtualFreeEx(self.h, at as *mut c_void, 0, MEM_RELEASE) };
    }

    pub fn patch_code(&self, at: u64, bytes: &[u8]) -> bool {
        let mut old = 0u32;
        if unsafe { VirtualProtectEx(self.h, at as *const c_void, bytes.len(), PAGE_EXECUTE_READWRITE, &mut old) } == 0
        {
            return false;
        }
        let ok = self.frozen(|| self.write(at, bytes));
        unsafe { VirtualProtectEx(self.h, at as *const c_void, bytes.len(), old, &mut old) };
        ok
    }

    pub fn frozen<T>(&self, f: impl FnOnce() -> T) -> T {
        if self.local {
            let held = suspend_other_threads();
            let r = f();
            for t in held {
                unsafe {
                    ResumeThread(t);
                    CloseHandle(t);
                }
            }
            return r;
        }
        type Nt = unsafe extern "system" fn(HANDLE) -> i32;
        let ntdll = unsafe { GetModuleHandleW([110u16, 116, 100, 108, 108, 0].as_ptr()) };
        let find = |name: &std::ffi::CStr| -> Option<Nt> {
            unsafe { GetProcAddress(ntdll, name.as_ptr().cast()).map(|f| std::mem::transmute(f)) }
        };
        let (suspend, resume) = (find(c"NtSuspendProcess"), find(c"NtResumeProcess"));
        if let Some(s) = suspend {
            unsafe { s(self.h) };
        }
        let r = f();
        if let Some(r) = resume {
            unsafe { r(self.h) };
        }
        r
    }
}

fn suspend_other_threads() -> Vec<HANDLE> {
    let (me, pid) = unsafe { (GetCurrentThreadId(), GetCurrentProcessId()) };
    let mut held = Vec::with_capacity(4096);
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snap == INVALID_HANDLE_VALUE {
            return held;
        }
        let mut e: THREADENTRY32 = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut more = Thread32First(snap, &mut e) != 0;
        while more {
            if e.th32OwnerProcessID == pid && e.th32ThreadID != me {
                let t = OpenThread(THREAD_SUSPEND_RESUME, 0, e.th32ThreadID);
                if !t.is_null() {
                    if SuspendThread(t) != u32::MAX {
                        held.push(t);
                    } else {
                        CloseHandle(t);
                    }
                }
            }
            more = Thread32Next(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    held
}
