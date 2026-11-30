use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

thread_local! {
    static CAPTURE: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub fn capture(f: impl FnOnce()) -> String {
    CAPTURE.with(|c| *c.borrow_mut() = Some(String::new()));
    f();
    CAPTURE.with(|c| c.borrow_mut().take().unwrap_or_default())
}

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn use_data_dir_of(module_path: &Path) {
    if let Some(dir) = module_path.parent() {
        let _ = DATA_DIR.set(dir.to_path_buf());
    }
}

pub fn data_dir() -> PathBuf {
    if let Some(d) = DATA_DIR.get() {
        return d.clone();
    }
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_default()
}

pub fn log(text: &str) {
    use std::io::Write;
    CAPTURE.with(|c| {
        if let Some(s) = c.borrow_mut().as_mut() {
            s.push_str(text);
            s.push('\n');
        }
    });
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("mangrove.log")) {
        let _ = writeln!(f, "{text}");
    }
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
