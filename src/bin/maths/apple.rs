//! Apple's frameworks, loaded when the app needs them. The program links none, because macOS
//! would load all of them for every command too.

use std::ffi::{CStr, c_char, c_int, c_void};

use objc2_foundation::NSString;

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// Loads a framework, once however often it is asked for. Its classes work from then on.
pub fn load(framework: &CStr) {
    const NOW: c_int = 2;
    // SAFETY: a path to one of Apple's frameworks, whose start-up code is safe to run.
    let handle = unsafe { dlopen(framework.as_ptr(), NOW) };
    assert!(
        !handle.is_null(),
        "macOS has no {}",
        framework.to_string_lossy()
    );
}

pub const APP_KIT: &CStr = c"/System/Library/Frameworks/AppKit.framework/AppKit";
pub const NOTIFICATIONS: &CStr =
    c"/System/Library/Frameworks/UserNotifications.framework/UserNotifications";
pub const SERVICES: &CStr =
    c"/System/Library/Frameworks/ServiceManagement.framework/ServiceManagement";

/// One of AppKit's named strings, such as the key for a font.
pub fn name(symbol: &CStr) -> &'static NSString {
    const ANYWHERE: *mut c_void = -2_isize as *mut c_void;
    // SAFETY: every caller names an `NSString *const` of AppKit's, which lives as long as the
    // program. A null address is caught before it is read.
    unsafe {
        let place = dlsym(ANYWHERE, symbol.as_ptr()).cast::<*const NSString>();
        assert!(
            !place.is_null(),
            "AppKit has no {}",
            symbol.to_string_lossy()
        );
        &**place
    }
}
