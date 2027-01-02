//! Apple's frameworks, loaded when the app needs them. The program links none, because macOS
//! would load all of them for every command too.

use std::ffi::{CStr, c_char, c_int, c_void};

use objc2::{Message, rc::Retained, runtime::AnyObject};
use objc2_core_graphics::{CGColor, CGContext, CGEvent, CGImage, CGMutablePath};
use objc2_foundation::{NSAttributedString, NSRange, NSRect, NSString, NSURL};

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// Loads a framework, once however often it is asked for. What it has works from then on.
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

pub const FOUNDATION: &CStr = c"/System/Library/Frameworks/Foundation.framework/Foundation";
/// Brings CoreText, CoreGraphics and QuartzCore with it.
pub const APP_KIT: &CStr = c"/System/Library/Frameworks/AppKit.framework/AppKit";
/// Reads pictures in every form they come in.
pub const IMAGE_IO: &CStr = c"/System/Library/Frameworks/ImageIO.framework/ImageIO";
pub const GRAPHICS: &CStr = c"/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics";
pub const NOTIFICATIONS: &CStr =
    c"/System/Library/Frameworks/UserNotifications.framework/UserNotifications";
pub const SERVICES: &CStr =
    c"/System/Library/Frameworks/ServiceManagement.framework/ServiceManagement";

/// Has macOS connect this program to the window server and find the graphics chip, which AppKit
/// would otherwise do later while everything waits.
pub fn greet_the_screen() {
    load(GRAPHICS);
    // SAFETY: a plain question, which any thread may ask.
    unsafe { CGMainDisplayID() };
    load(c"/System/Library/Frameworks/Metal.framework/Metal");
    // SAFETY: returns a new list, which is let go again; what macOS found out stays.
    drop(unsafe { Retained::from_raw(MTLCopyAllDevices()) });
}

/// Where something of a loaded framework's is.
fn place(symbol: &CStr) -> *mut c_void {
    const ANYWHERE: *mut c_void = -2_isize as *mut c_void;
    // SAFETY: only looks a name up.
    let place = unsafe { dlsym(ANYWHERE, symbol.as_ptr()) };
    assert!(
        !place.is_null(),
        "macOS has no {}",
        symbol.to_string_lossy()
    );
    place
}

/// One of Apple's named strings, such as the key for a font.
pub fn name(symbol: &CStr) -> &'static NSString {
    // SAFETY: every caller names an `NSString *const` or a `CFStringRef`, which are the same
    // thing and live as long as the program.
    unsafe { &**place(symbol).cast::<*const NSString>() }
}

/// Takes over what a function with `Create` or `Copy` in its name returned.
///
/// # Safety
/// `made` must be such an object, of type `T`, or null.
pub unsafe fn owned<T: Message>(made: *mut T) -> Retained<T> {
    // SAFETY: as the caller promises.
    unsafe { Retained::from_raw(made) }.expect("macOS makes what it is asked for")
}

/// Declares C functions of Apple's that are looked up by name at their first use.
macro_rules! functions {
    ($(fn $name:ident($($arg:ident: $type:ty),*) $(-> $out:ty)?;)*) => { $(
        /// # Safety
        /// The same as Apple documents for the function.
        #[allow(non_snake_case, clippy::too_many_arguments)]
        pub unsafe fn $name($($arg: $type),*) $(-> $out)? {
            static PLACE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
            let at = *PLACE.get_or_init(|| {
                let name = concat!(stringify!($name), "\0").as_bytes();
                place(CStr::from_bytes_with_nul(name).expect("a name has no gap")).addr()
            });
            // SAFETY: the types are those of the function in Apple's headers.
            unsafe {
                let function: unsafe extern "C" fn($($type),*) $(-> $out)? =
                    std::mem::transmute(at as *const c_void);
                function($($arg),*)
            }
        }
    )* };
}

type Object = AnyObject;
/// A transform, which is always left out here.
type Turn = *const c_void;

functions! {
    fn CGMainDisplayID() -> u32;
    fn MTLCopyAllDevices() -> *mut Object;
    fn CTFontCreateUIFontForLanguage(kind: u32, size: f64, language: *const NSString) -> *mut Object;
    fn CTFontCreateCopyWithAttributes(font: &Object, size: f64, turn: Turn, wanted: &Object) -> *mut Object;
    fn CTFontDescriptorCreateWithAttributes(wanted: *const Object) -> *mut Object;
    fn CTFontCreateWithFontDescriptor(wanted: &Object, size: f64, turn: Turn) -> *mut Object;
    fn CTFontGetAscent(font: &Object) -> f64;
    fn CTFontGetDescent(font: &Object) -> f64;
    fn CTFontGetUnderlinePosition(font: &Object) -> f64;
    fn CTFontGetUnderlineThickness(font: &Object) -> f64;
    fn CTLineCreateWithAttributedString(text: &NSAttributedString) -> *mut Object;
    fn CTLineCreateTruncatedLine(line: &Object, width: f64, end: u32, dots: &Object) -> *mut Object;
    fn CTLineGetTypographicBounds(line: &Object, up: *mut f64, down: *mut f64, gap: *mut f64) -> f64;
    fn CTLineGetTrailingWhitespaceWidth(line: &Object) -> f64;
    fn CTLineDraw(line: &Object, context: &CGContext);
    fn CTTypesetterCreateWithAttributedString(text: &NSAttributedString) -> *mut Object;
    fn CTTypesetterSuggestLineBreak(setter: &Object, start: usize, width: f64) -> usize;
    fn CTTypesetterCreateLine(setter: &Object, range: NSRange) -> *mut Object;
    fn CGColorCreateSRGB(red: f64, green: f64, blue: f64, alpha: f64) -> *mut CGColor;
    fn CGColorSpaceCreateWithName(name: &NSString) -> *mut Object;
    fn CGColorSpaceCopyPropertyList(space: &Object) -> *mut Object;
    fn CGBitmapContextCreate(base: *mut c_void, wide: isize, tall: isize, bits: isize, row: isize, space: &Object, order: u32) -> *mut CGContext;
    fn CGBitmapContextCreateImage(context: &CGContext) -> *mut CGImage;
    fn CGContextScaleCTM(context: &CGContext, x: f64, y: f64);
    fn CGContextTranslateCTM(context: &CGContext, x: f64, y: f64);
    fn CGContextSetTextPosition(context: &CGContext, x: f64, y: f64);
    fn CACurrentMediaTime() -> f64;
    fn CGEventCreateScrollWheelEvent2(source: *const c_void, unit: u32, wheels: u32, first: i32, second: i32, third: i32) -> *mut CGEvent;
    fn CGPathCreateMutable() -> *mut CGMutablePath;
    fn CGPathAddRoundedRect(path: &CGMutablePath, turn: Turn, at: NSRect, wide: f64, tall: f64);
    fn CGPathMoveToPoint(path: &CGMutablePath, turn: Turn, x: f64, y: f64);
    fn CGPathAddLineToPoint(path: &CGMutablePath, turn: Turn, x: f64, y: f64);
    fn CGContextDrawImage(context: &CGContext, at: NSRect, image: &CGImage) -> ();
    fn CGImageGetWidth(image: &CGImage) -> usize;
    fn CGImageGetHeight(image: &CGImage) -> usize;
    fn CGImageSourceCreateWithURL(place: &NSURL, wanted: *const Object) -> *mut Object;
    fn CGImageSourceCreateThumbnailAtIndex(source: &Object, index: usize, wanted: &Object) -> *mut CGImage;
    fn CGDataProviderCreateWithFilename(path: *const c_char) -> *mut c_void;
    fn CGDataProviderRelease(source: *mut c_void);
    fn CGPDFDocumentCreateWithProvider(source: *mut c_void) -> *mut c_void;
    fn CGPDFDocumentRelease(book: *mut c_void);
    fn CGPDFDocumentGetNumberOfPages(book: *mut c_void) -> usize;
    fn CGPDFDocumentGetCatalog(book: *mut c_void) -> *mut c_void;
    fn CGPDFDictionaryGetDictionary(of: *mut c_void, key: *const c_char, found: &mut *mut c_void) -> bool;
    fn CGPDFDictionaryGetArray(of: *mut c_void, key: *const c_char, found: &mut *mut c_void) -> bool;
    fn CGPDFDictionaryGetName(of: *mut c_void, key: *const c_char, found: &mut *mut c_char) -> bool;
    fn CGPDFDictionaryGetString(of: *mut c_void, key: *const c_char, found: &mut *mut c_void) -> bool;
    fn CGPDFDictionaryGetInteger(of: *mut c_void, key: *const c_char, found: &mut isize) -> bool;
    fn CGPDFStringGetLength(text: *mut c_void) -> usize;
    fn CGPDFArrayGetCount(list: *mut c_void) -> usize;
    fn CGPDFArrayGetInteger(list: *mut c_void, at: usize, found: &mut isize) -> bool;
    fn CGPDFArrayGetDictionary(list: *mut c_void, at: usize, found: &mut *mut c_void) -> bool;
    fn CGPathAddCurveToPoint(path: &CGMutablePath, turn: Turn, ax: f64, ay: f64, bx: f64, by: f64, x: f64, y: f64);
}
