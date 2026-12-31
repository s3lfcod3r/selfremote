//! A few systems have no library for keyboards under X11. The program brings one along for them.
use std::ffi::CString;
use std::path::Path;

/// In the order they need each other.
const KEYBOARD: [&str; 3] = ["libxcb-xkb.so.1", "libxkbcommon.so.0", "libxkbcommon-x11.so.0"];

/// Libraries loaded here are found by their name later. All or none: the last two only work in the same version.
pub fn load() {
    // Looks at the last one first: with it the others are there as well.
    if open(KEYBOARD[2]) {
        return;
    }
    let Some(folder) = std::env::var_os("APPDIR") else { return };
    for name in KEYBOARD {
        let path = Path::new(&folder).join("usr/lib").join(name);
        if !path.to_str().is_some_and(open) {
            eprintln!("cannot load {}", path.display());
        }
    }
}

fn open(name: &str) -> bool {
    let Ok(name) = CString::new(name) else { return false };
    // SAFETY: loads well-known libraries, the text is valid during the call.
    !unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL) }.is_null()
}
