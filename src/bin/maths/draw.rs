//! Puts a page on the screen, or in a picture.
//!
//! A page is a tree of layers. Only its letters have pixels, all in one picture just large
//! enough for them; squares, lines and buttons are layers that macOS fills by itself. So
//! pointing at something changes a layer or two, and no letter is drawn again.
//!
//! Nothing here is AppKit's, so a page can be made on another thread while AppKit still starts.

use std::{
    cell::Cell,
    collections::HashMap,
    ffi::CStr,
    ptr::{null, null_mut},
    sync::Mutex,
};

use maths::{
    colours::{Colours, colours, heat, shelf},
    page::{CAPTION, Chart, Font, Grade, Ground, Ink, Item, Mark, Rect, Shape, Time, whole},
};
use objc2::{AnyThread, class, msg_send, rc::Retained, runtime::AnyObject};
use objc2_core_graphics::{CGColor, CGContext, CGImage, CGMutablePath, CGPath};
use objc2_foundation::{
    NSArray, NSAttributedString, NSDictionary, NSNumber, NSPoint, NSRange, NSRect, NSSize, NSString,
};
use objc2_quartz_core::{
    CABasicAnimation, CALayer, CAMediaTiming, CAMediaTimingFunction, CAShapeLayer, CATransaction,
};

use crate::{
    apple::{self, name, owned},
    covers,
};

pub fn colour(hex: u32) -> Retained<CGColor> {
    let part = |shift: u32| f64::from(hex >> shift & 0xff) / 255.0;
    // SAFETY: four numbers from 0 to 1.
    unsafe { owned(apple::CGColorCreateSRGB(part(16), part(8), part(0), 1.0)) }
}

pub fn rect(at: &Rect) -> NSRect {
    NSRect::new(NSPoint::new(at.x, at.y), NSSize::new(at.w, at.h))
}

fn grow(at: NSRect, by: f64) -> NSRect {
    NSRect::new(
        NSPoint::new(at.origin.x - by, at.origin.y - by),
        NSSize::new(at.size.width + 2.0 * by, at.size.height + 2.0 * by),
    )
}

// ---- Letters -----------------------------------------------------------------

/// A font and how high it stands in its line.
struct Set(Retained<AnyObject>, f64);

// SAFETY: CoreText's fonts never change, and Apple allows using one on several threads.
unsafe impl Send for Set {}
// SAFETY: as above.
unsafe impl Sync for Set {}

/// What names are set in. macOS has it for mathematics.
const SERIF: &str = "STIX Two Text";

/// A font at its size and weight, made when it is first needed and kept.
fn font(kind: Font) -> (&'static AnyObject, f64) {
    static FONTS: Mutex<Option<HashMap<Font, &'static Set>>> = Mutex::new(None);
    let mut fonts = FONTS.lock().expect("nothing panics while holding it");
    let fonts = fonts.get_or_insert_default();
    let set = *fonts.entry(kind).or_insert_with(|| {
        let font = make(kind);
        // SAFETY: plain questions to a font.
        let (up, down) = unsafe {
            (
                apple::CTFontGetAscent(&font),
                apple::CTFontGetDescent(&font),
            )
        };
        // The letters stand in the middle of their line.
        let base = (kind.line() - up - down) / 2.0 + up;
        // There are a dozen of them, and they stay until the app ends.
        Box::leak(Box::new(Set(font, base)))
    });
    (&set.0, set.1)
}

fn make(kind: Font) -> Retained<AnyObject> {
    const SYSTEM: u32 = 2;
    const SEMIBOLD: f64 = 0.3;
    const BOLD: f64 = 0.4;
    let (size, weight) = match kind {
        Font::Small => (12.0, None),
        Font::Body => (14.0, None),
        Font::Strong => (14.0, Some(SEMIBOLD)),
        Font::Serif(size) => (f64::from(size), Some(SEMIBOLD)),
        Font::Big(size) => (f64::from(size), Some(BOLD)),
    };
    // SAFETY: each call is given what CoreText documents for it and returns a new font.
    unsafe {
        let wanted = weight.map(|weight| {
            let weight = NSDictionary::from_retained_objects(
                &[name(c"kCTFontWeightTrait")],
                &[NSNumber::new_f64(weight)],
            );
            let mut keys = vec![name(c"kCTFontTraitsAttribute")];
            let mut values: Vec<Retained<AnyObject>> = vec![weight.into_super().into_super()];
            if matches!(kind, Font::Serif(_)) {
                keys.push(name(c"kCTFontFamilyNameAttribute"));
                values.push(NSString::from_str(SERIF).into_super().into_super());
            }
            let wanted = NSDictionary::from_retained_objects(&keys, &values);
            owned::<AnyObject>(apple::CTFontDescriptorCreateWithAttributes(
                (&raw const *wanted).cast(),
            ))
        });
        if let (Font::Serif(_), Some(wanted)) = (kind, &wanted) {
            return owned(apple::CTFontCreateWithFontDescriptor(wanted, size, null()));
        }
        let plain: Retained<AnyObject> =
            owned(apple::CTFontCreateUIFontForLanguage(SYSTEM, size, null()));
        match wanted {
            None => plain,
            Some(wanted) => owned(apple::CTFontCreateCopyWithAttributes(
                &plain,
                size,
                null(),
                &wanted,
            )),
        }
    }
}

/// How much closer than usual large letters stand, numbers most of all.
fn tight(text: &str, kind: Font) -> f64 {
    let Font::Big(size) = kind else { return 0.0 };
    let number = text.starts_with(|first: char| first.is_ascii_digit());
    f64::from(size) * if number { 0.035 } else { 0.026 }
}

/// How far large letters reach out of their line, above and below.
fn over(kind: Font) -> f64 {
    match kind {
        Font::Big(size) | Font::Serif(size) => (f64::from(size) * 0.1).ceil(),
        _ => 0.0,
    }
}

/// A line of letters and how long it is.
type Line = (Retained<AnyObject>, f64);

fn long(line: Retained<AnyObject>) -> Line {
    // SAFETY: plain questions to a line; the three places may be left out.
    let wide = unsafe {
        apple::CTLineGetTypographicBounds(&line, null_mut(), null_mut(), null_mut())
            - apple::CTLineGetTrailingWhitespaceWidth(&line)
    };
    (line, wide)
}

/// Sets a text in lines no longer than `width`, or in one that ends in an ellipsis.
fn set(text: &str, kind: Font, hex: u32, width: f64, wrap: bool) -> Vec<Line> {
    const END: u32 = 1;
    /// How much closer letters may stand so that more of a long name fits.
    const CLOSER: f64 = 0.45;
    // Measured and drawn with the same bit over, or rounding would cut the last letter.
    let width = width + 2.0;
    let coloured = |text: &str, closer: f64| {
        // SAFETY: each key is paired with the type it wants.
        unsafe {
            let keys = [
                name(c"kCTFontAttributeName"),
                name(c"kCTForegroundColorAttributeName"),
                name(c"kCTTrackingAttributeName"),
            ];
            // Left out, it is what the font itself wants.
            let closer = closer + tight(text, kind);
            let used = if closer == 0.0 { 2 } else { 3 };
            let (ink, closer) = (colour(hex), NSNumber::new_f64(-closer));
            let values: [&AnyObject; 3] = [font(kind).0, (*ink).as_ref(), &closer];
            NSAttributedString::initWithString_attributes(
                NSAttributedString::alloc(),
                &NSString::from_str(text),
                Some(&NSDictionary::from_slices(&keys[..used], &values[..used])),
            )
        }
    };
    let words = coloured(text, 0.0);
    // SAFETY: every object is what its function documents, and each range lies in the text.
    unsafe {
        let whole = long(owned(apple::CTLineCreateWithAttributedString(&words)));
        if whole.1 <= width {
            return vec![whole];
        }
        if !wrap {
            #[expect(clippy::cast_precision_loss, reason = "a name has few letters")]
            let closer = ((whole.1 - width) / words.length() as f64).min(CLOSER);
            let near = coloured(text, closer);
            let near = long(owned(apple::CTLineCreateWithAttributedString(&near)));
            if near.1 <= width + 0.1 {
                return vec![near];
            }
            let dots: Retained<AnyObject> = owned(apple::CTLineCreateWithAttributedString(
                &coloured("…", closer),
            ));
            let cut =
                Retained::from_raw(apple::CTLineCreateTruncatedLine(&near.0, width, END, &dots));
            return cut.map(long).into_iter().collect();
        }
        let setter: Retained<AnyObject> =
            owned(apple::CTTypesetterCreateWithAttributedString(&words));
        let mut lines = Vec::new();
        let mut start = 0;
        while start < words.length() {
            let count = apple::CTTypesetterSuggestLineBreak(&setter, start, width).max(1);
            let line = apple::CTTypesetterCreateLine(&setter, NSRange::new(start, count));
            lines.push(long(owned(line)));
            start += count;
        }
        lines
    }
}

/// How much room a text takes, no wider than `width`.
pub fn measure(text: &str, kind: Font, width: f64) -> (f64, f64) {
    let lines = set(text, kind, 0, width, true);
    #[expect(clippy::cast_precision_loss, reason = "a text has few lines")]
    let tall = lines.len().max(1) as f64 * kind.line();
    (lines.iter().map(|line| line.1).fold(0.0, f64::max), tall)
}

/// Lines of letters that wait to be drawn, and where they go on the page.
pub struct Words {
    lines: Vec<Line>,
    kind: Font,
    at: NSPoint,
    /// They come up from under their line the first time they are seen.
    rise: bool,
}

impl Words {
    fn new(text: &str, kind: Font, hex: u32, at: NSPoint, width: f64) -> Self {
        Self {
            lines: set(text, kind, hex, width, false),
            kind,
            at,
            rise: false,
        }
    }

    /// On as many lines as the text needs, but no more than `most`.
    pub fn wrapped(text: &str, kind: Font, hex: u32, at: NSPoint, width: f64, most: usize) -> Self {
        let mut lines = set(text, kind, hex, width, true);
        lines.truncate(most);
        Self {
            lines,
            kind,
            at,
            rise: false,
        }
    }

    /// Whole points, with room for letters that lean out of their line.
    fn size(&self) -> (f64, f64) {
        let wide = self.lines.iter().map(|line| line.1).fold(0.0, f64::max);
        #[expect(clippy::cast_precision_loss, reason = "a text has few lines")]
        let tall = self.lines.len() as f64 * self.kind.line() + 2.0 * over(self.kind);
        (wide.ceil() + 2.0 * LEAN, tall)
    }
}

const LEAN: f64 = 2.0;
/// The corners of a button.
const BUTTON: f64 = 8.0;

/// The corners of a tile, smaller on small ones. One that is as wide as the page has none.
fn corners(at: NSRect, width: f64) -> f64 {
    match at.size.height {
        _ if at.size.width >= width => 0.0,
        h if h < 24.0 => 4.0,
        h if h < 40.0 => 8.0,
        _ => 12.0,
    }
}

/// Draws all the letters into one picture and gives each text a layer that shows its part.
fn letters(mut texts: Vec<Words>, width: f64, scale: f64) -> Vec<Retained<CALayer>> {
    // Rows of texts equally tall leave the least empty.
    texts.retain(|words| !words.lines.is_empty());
    texts.sort_by(|a, b| b.size().1.total_cmp(&a.size().1));
    let widest = texts
        .iter()
        .map(|words| words.size().0)
        .fold(width, f64::max);
    let (mut x, mut y, mut below) = (0.0, 0.0, 0.0);
    let mut places = Vec::new();
    for words in &texts {
        let (wide, tall) = words.size();
        if x + wide > widest {
            (x, y) = (0.0, below);
        }
        places.push(NSPoint::new(x, y));
        x += wide;
        below = below.max(y + tall);
    }
    if texts.is_empty() {
        return Vec::new();
    }
    let sheet = NSSize::new(widest, below);
    let picture = surface(sheet, scale, |context| {
        for (words, place) in texts.iter().zip(&places) {
            let mut base = place.y + over(words.kind) + font(words.kind).1;
            // Letters keep the part of a pixel they start at; their feet stand on whole ones.
            let start = place.x + LEAN + words.at.x - snap(words.at.x, scale);
            for (line, _) in &words.lines {
                // SAFETY: a line and the context it is drawn in.
                unsafe {
                    apple::CGContextSetTextPosition(context, start, below - snap(base, scale));
                    apple::CTLineDraw(line, context);
                }
                base += words.kind.line();
            }
        }
    });
    let shown = |(words, place): (&Words, &NSPoint)| {
        let (wide, tall) = words.size();
        let layer = CALayer::new();
        let corner = NSPoint::new(
            snap(words.at.x, scale) - LEAN,
            snap(words.at.y, scale) - over(words.kind),
        );
        let at = NSRect::new(corner, NSSize::new(wide, tall));
        layer.setFrame(at);
        layer.setContentsScale(scale);
        layer.setContentsRect(NSRect::new(
            NSPoint::new(place.x / sheet.width, place.y / sheet.height),
            NSSize::new(wide / sheet.width, tall / sheet.height),
        ));
        // SAFETY: a surface is one of the things a layer can show.
        unsafe { layer.setContents(Some(&picture)) };
        if !words.rise {
            return layer;
        }
        let window = CALayer::new();
        window.setFrame(at);
        window.setMasksToBounds(true);
        layer.setFrame(NSRect::new(NSPoint::ZERO, at.size));
        appear(&layer, c"transform.translation.y", tall, 0.9, 0.04);
        fill(&window, std::slice::from_ref(&layer));
        window
    };
    texts.iter().zip(&places).map(shown).collect()
}

fn snap(at: f64, scale: f64) -> f64 {
    (at * scale).round() / scale
}

/// A picture in memory that the screen shows as it is, without a copy.
pub fn surface(size: NSSize, scale: f64, draw: impl FnOnce(&CGContext)) -> Retained<AnyObject> {
    const BGRA: u32 = u32::from_be_bytes(*b"BGRA");
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a page is far smaller than the limit"
    )]
    let (wide, tall) = (
        (size.width * scale).ceil() as isize,
        (size.height * scale).ceil() as isize,
    );
    let keys = [
        name(c"IOSurfacePropertyKeyWidth"),
        name(c"IOSurfacePropertyKeyHeight"),
        name(c"IOSurfacePropertyKeyBytesPerElement"),
        name(c"IOSurfacePropertyKeyPixelFormat"),
    ];
    let values = [wide, tall, 4, BGRA as isize].map(NSNumber::new_isize);
    let wanted = NSDictionary::from_retained_objects(&keys, &values);
    // SAFETY: the class and its methods exist since macOS 10.12. The memory is only written
    // between the lock and the unlock, by a context that ends before the unlock.
    unsafe {
        let class = class!(IOSurface);
        let made: Option<Retained<AnyObject>> =
            msg_send![msg_send![class, alloc], initWithProperties: &*wanted];
        let made = made.expect("there is memory for one page");
        let _: i32 = msg_send![&*made, lockWithOptions: 0_u32, seed: null_mut::<u32>()];
        let base: *mut std::ffi::c_void = msg_send![&*made, baseAddress];
        let row: isize = msg_send![&*made, bytesPerRow];
        let context = canvas(base, wide, tall, row);
        apple::CGContextScaleCTM(&context, scale, scale);
        draw(&context);
        drop(context);
        let _: i32 = msg_send![&*made, unlockWithOptions: 0_u32, seed: null_mut::<u32>()];
        // Without its colours' name, the screen would show them as its own, which are stronger.
        let space: Retained<AnyObject> = owned(apple::CGColorSpaceCopyPropertyList(&srgb()));
        let _: () =
            msg_send![&*made, setAttachment: &*space, forKey: name(c"kIOSurfaceColorSpace")];
        made
    }
}

fn srgb() -> Retained<AnyObject> {
    // SAFETY: one of the names Apple gives its colour spaces.
    unsafe {
        owned(apple::CGColorSpaceCreateWithName(name(
            c"kCGColorSpaceSRGB",
        )))
    }
}

/// A context that draws into `base`, or into memory of its own if that is null.
///
/// # Safety
/// `base` must be null, or have `tall` rows of `row` bytes for as long as the context lives.
unsafe fn canvas(
    base: *mut std::ffi::c_void,
    wide: isize,
    tall: isize,
    row: isize,
) -> Retained<CGContext> {
    /// Blue, green, red and how solid, as screens have them.
    const ORDER: u32 = 2 | 2 << 12;
    // SAFETY: as the caller promises.
    unsafe {
        owned(apple::CGBitmapContextCreate(
            base,
            wide,
            tall,
            8,
            row,
            &srgb(),
            ORDER,
        ))
    }
}

// ---- Motion ------------------------------------------------------------------

/// Has a layer start from another value and come to its own, which it has from the beginning for
/// everyone who asks. macOS moves it; the app does nothing meanwhile.
fn appear(layer: &CALayer, what: &CStr, from: f64, seconds: f64, after: f64) {
    let key = NSString::from_str(&what.to_string_lossy());
    let motion = CABasicAnimation::animationWithKeyPath(Some(&key));
    // SAFETY: each of the values animated here is a number.
    unsafe { motion.setFromValue(Some(&NSNumber::new_f64(from))) };
    motion.setDuration(seconds);
    // SAFETY: asks for the time.
    motion.setBeginTime(unsafe { apple::CACurrentMediaTime() } + after);
    motion.setFillMode(name(c"kCAFillModeBackwards"));
    let ease = CAMediaTimingFunction::functionWithControlPoints(0.22, 1.0, 0.36, 1.0);
    motion.setTimingFunction(Some(&ease));
    layer.addAnimation_forKey(&motion, None);
}

// ---- Shapes ------------------------------------------------------------------

pub fn flat(at: NSRect, hex: u32, radius: f64) -> Retained<CALayer> {
    let layer = CALayer::new();
    layer.setFrame(at);
    layer.setBackgroundColor(Some(&colour(hex)));
    layer.setCornerRadius(radius);
    layer
}

/// An outline just inside `at`.
pub fn outline(at: NSRect, hex: u32, width: f64, radius: f64) -> Retained<CALayer> {
    let layer = CALayer::new();
    layer.setFrame(at);
    layer.setBorderColor(Some(&colour(hex)));
    layer.setBorderWidth(width);
    layer.setCornerRadius(radius);
    layer
}

pub struct Path(Retained<CGMutablePath>);

impl Path {
    pub fn new() -> Self {
        // SAFETY: makes an empty path.
        Self(unsafe { owned(apple::CGPathCreateMutable()) })
    }

    pub fn block(&mut self, at: NSRect, radius: f64) {
        // SAFETY: the path is ours alone, no transform is given, and no block here is smaller
        // than its corners.
        unsafe { apple::CGPathAddRoundedRect(&self.0, null(), at, radius, radius) }
    }

    /// Straight from point to point.
    pub fn lines(&mut self, points: &[NSPoint]) {
        // SAFETY: as above.
        unsafe {
            for (index, point) in points.iter().enumerate() {
                if index == 0 {
                    apple::CGPathMoveToPoint(&self.0, null(), point.x, point.y);
                } else {
                    apple::CGPathAddLineToPoint(&self.0, null(), point.x, point.y);
                }
            }
        }
    }

    pub fn curve(&mut self, from: NSPoint, one: NSPoint, two: NSPoint, to: NSPoint) {
        // SAFETY: as above.
        unsafe {
            apple::CGPathMoveToPoint(&self.0, null(), from.x, from.y);
            apple::CGPathAddCurveToPoint(&self.0, null(), one.x, one.y, two.x, two.y, to.x, to.y);
        }
    }

    pub fn layer(&self, fill: Option<u32>, line: Option<(u32, f64)>) -> Retained<CAShapeLayer> {
        let layer = CAShapeLayer::new();
        let path: &CGPath = &self.0;
        layer.setPath(Some(path));
        layer.setFillColor(fill.map(colour).as_deref());
        if let Some((hex, width)) = line {
            layer.setStrokeColor(Some(&colour(hex)));
            layer.setLineWidth(width);
        }
        layer
    }
}

/// What a mark looks like: full for what is done and for what to do now, a ring in the colour of
/// now where another course stands, pale for the rest.
fn square(at: NSRect, mark: Mark, colours: &Colours) -> Retained<CALayer> {
    let radius = (at.size.width / 4.0).round();
    match mark {
        Mark::Done => flat(at, colours.accent, radius),
        Mark::Now => flat(at, colours.now, radius),
        Mark::Next => outline(at, colours.now, 2.0, radius),
        Mark::Open => flat(at, colours.rest, radius),
    }
}

/// Many small squares as a layer for each mark.
fn squares(
    at: NSPoint,
    cells: &[(f64, f64, Mark)],
    colours: &Colours,
) -> [Retained<CAShapeLayer>; 4] {
    const SIDE: f64 = 7.0;
    let paths = [Mark::Done, Mark::Now, Mark::Open, Mark::Next].map(|wanted| {
        let mut path = Path::new();
        let inside = if wanted == Mark::Next { 1.0 } else { 0.0 };
        for (x, y, _) in cells.iter().filter(|(.., mark)| *mark == wanted) {
            let corner = NSPoint::new(at.x + x + inside, at.y + y + inside);
            let side = SIDE - 2.0 * inside;
            path.block(NSRect::new(corner, NSSize::new(side, side)), 1.5);
        }
        path
    });
    let [done, now, open, next] = paths;
    [
        done.layer(Some(colours.accent), None),
        now.layer(Some(colours.now), None),
        open.layer(Some(colours.rest), None),
        next.layer(None, Some((colours.now, 1.5))),
    ]
}

/// A square, or a part of a bar, as full as an exercise went well.
fn grade(at: NSRect, grade: Grade, colours: &Colours) -> Retained<CALayer> {
    let hex = colours.accent;
    match grade {
        Grade::Unaided => flat(at, hex, 3.0),
        Grade::ToDo => flat(at, colours.rest, 3.0),
        Grade::Unsolved => outline(at, hex, 1.5, 3.0),
        Grade::Hint => {
            let layer = outline(at, hex, 1.5, 3.0);
            layer.setMasksToBounds(true);
            let half = NSRect::new(
                NSPoint::new(0.0, at.size.height / 2.0),
                NSSize::new(at.size.width, at.size.height / 2.0),
            );
            fill(&layer, &[flat(half, hex, 0.0)]);
            layer
        }
    }
}

/// The foot of a tile, filled from the left as time passes. Its corners are the tile's.
fn foot(at: NSRect, share: f64, hex: u32) -> Retained<CALayer> {
    const TALL: f64 = 24.0;
    let (x, y) = (at.origin.x, at.origin.y + at.size.height - TALL);
    let window = CALayer::new();
    window.setFrame(NSRect::new(
        NSPoint::new(x, y),
        NSSize::new(at.size.width, TALL),
    ));
    window.setCornerRadius(12.0);
    window.setMasksToBounds(true);
    let bar = NSRect::new(
        NSPoint::new(0.0, TALL - at.size.height),
        NSSize::new(at.size.width * share, at.size.height),
    );
    fill(&window, &[flat(bar, hex, 0.0)]);
    window
}

/// An arrow head in its place, to the right or to the left.
fn chevron(at: NSRect, on: bool, hex: u32) -> Retained<CALayer> {
    let (left, right) = (at.origin.x + 1.0, at.origin.x + at.size.width - 1.0);
    let (top, bottom) = (at.origin.y + 1.0, at.origin.y + at.size.height - 1.0);
    let (tail, head) = if on { (left, right) } else { (right, left) };
    let mut path = Path::new();
    path.lines(&[
        NSPoint::new(tail, top),
        NSPoint::new(head, f64::midpoint(top, bottom)),
        NSPoint::new(tail, bottom),
    ]);
    path.layer(None, Some((hex, 1.6))).into_super()
}

/// A chart's layers, and how they are to be drawn.
struct Pen<'a> {
    colours: &'a Colours,
    dark: bool,
    scale: f64,
    /// The parts appear one after another.
    moving: bool,
}

impl Pen<'_> {
    /// The words under a chart.
    fn caption(&self, at: NSRect, words: &str) -> Vec<Retained<CALayer>> {
        let (wide, kind) = (at.size.width, Font::Body);
        let y = at.origin.y + at.size.height - (CAPTION + kind.line()) / 2.0 + 2.0;
        let place = NSPoint::new(at.origin.x, y);
        let words = Words::new(words, kind, self.colours.ink, place, wide);
        letters(vec![words], wide, self.scale)
    }

    fn chart(&self, at: NSRect, chart: &Chart, pointed: Option<usize>) -> Vec<Retained<CALayer>> {
        const PALE: f32 = 0.35;
        let lit = pointed.unwrap_or(chart.at);
        let mut layers = Vec::new();
        for (index, part) in chart.parts.iter().enumerate() {
            let place = NSRect::new(
                NSPoint::new(at.origin.x + part.at.x, at.origin.y + part.at.y),
                NSSize::new(part.at.w, part.at.h),
            );
            #[expect(clippy::cast_precision_loss, reason = "a chart has few parts")]
            let turn = index as f64;
            let layer = match chart.kind {
                Time::Weeks => {
                    let best = index == lit && part.step > 0;
                    let hex = if best {
                        self.colours.accent
                    } else {
                        self.colours.rest
                    };
                    let layer = flat(place, hex, (part.at.h / 2.0).min(6.0));
                    if self.moving {
                        // Its foot stays on the floor.
                        layer.setAnchorPoint(NSPoint::new(0.5, 1.0));
                        layer.setFrame(place);
                        appear(&layer, c"bounds.size.height", 0.0, 0.9, 0.1 + turn * 0.045);
                    }
                    layer
                }
                Time::Days => {
                    let hex = heat(self.dark)[usize::from(part.step.min(4))];
                    let layer = flat(place, hex, 3.0);
                    if pointed.is_some_and(|pointed| pointed != index) {
                        layer.setOpacity(PALE);
                    }
                    if self.moving && part.step > 0 {
                        appear(
                            &layer,
                            c"opacity",
                            0.0,
                            0.38,
                            0.1 + (turn / 7.0).floor() * 0.026,
                        );
                    }
                    layer
                }
            };
            layers.push(layer);
        }
        let lead = if pointed.is_none() { chart.lead } else { "" };
        let words = chart.parts.get(lit).map_or("", |part| &*part.words);
        let words = format!("{lead}{words}");
        layers.extend(self.caption(at, &words));
        layers
    }
}

// ---- The page ----------------------------------------------------------------

/// Changes layers at once; left alone, macOS fades every change.
fn quietly<T>(work: impl FnOnce() -> T) -> T {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    let made = work();
    CATransaction::commit();
    made
}

pub fn fill(layer: &CALayer, with: &[Retained<CALayer>]) {
    // SAFETY: new layers that are in no other tree.
    unsafe { layer.setSublayers(Some(&NSArray::from_retained_slice(with))) }
}

/// A page as layers, and those of them that change under the pointer.
pub struct Sheet {
    pub root: Retained<CALayer>,
    /// The highlight behind what is pointed at.
    under: Retained<CALayer>,
    /// Its underline, and the ring around what the keyboard is on.
    over: Retained<CALayer>,
    /// The page's charts: which item each is, its layer, and the part pointed at.
    drawn: Vec<(usize, Retained<CALayer>, Cell<Option<usize>>)>,
    pub size: NSSize,
    pub dark: bool,
    pub scale: f64,
}

// SAFETY: layers may be made on any thread, and a sheet is only ever with one at a time.
unsafe impl Send for Sheet {}

impl Sheet {
    /// With `moving`, large numbers and charts appear one after another.
    pub fn new(items: &[Item], size: NSSize, dark: bool, scale: f64, moving: bool) -> Self {
        quietly(|| Self::build(items, size, dark, scale, moving))
    }

    fn build(items: &[Item], size: NSSize, dark: bool, scale: f64, moving: bool) -> Self {
        let whole = NSRect::new(NSPoint::ZERO, size);
        let root = flat(whole, colours(Ground::Paper, dark).back, 0.0);
        let (under, over) = (CALayer::new(), CALayer::new());
        let mut layers = Vec::new();
        // The highlight lies on the tiles, and under everything else.
        let mut tiles = Vec::new();
        let mut texts = Vec::new();
        let mut drawn = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let at = rect(&item.at);
            let colours = colours(item.on, dark);
            match &item.shape {
                Shape::Tile => tiles.push(flat(at, colours.back, corners(at, size.width))),
                Shape::Text {
                    text,
                    font,
                    ink,
                    right,
                    wrap,
                } => {
                    let hex = match ink {
                        Ink::Ink => colours.ink,
                        Ink::Soft => colours.soft,
                        Ink::Pen => colours.link,
                    };
                    let lines = set(text, *font, hex, at.size.width, *wrap);
                    let mut corner = at.origin;
                    if *right && let Some(line) = lines.first() {
                        corner.x += at.size.width - line.1;
                    }
                    texts.push(Words {
                        lines,
                        kind: *font,
                        at: corner,
                        rise: moving && matches!(font, Font::Big(_)),
                    });
                }
                Shape::Button { text, main } => {
                    let hex = if *main {
                        layers.push(flat(at, colours.main, BUTTON));
                        colours.on_main
                    } else {
                        layers.push(outline(at, colours.line, 1.0, BUTTON));
                        colours.ink
                    };
                    let (corner, wide) = inside(at);
                    texts.push(Words::new(text, Font::Strong, hex, corner, wide));
                }
                Shape::Picture(picture) => {
                    layers.extend(covers::layers(at, picture, colours, scale, &mut texts));
                }
                Shape::Square(mark) => layers.push(square(at, *mark, colours)),
                Shape::Grade(result) => layers.push(grade(at, *result, colours)),
                Shape::Strip(cells) => {
                    let squares = squares(at.origin, cells, colours);
                    layers.extend(squares.map(Retained::into_super));
                }
                Shape::Chart(chart) => {
                    let layer = CALayer::new();
                    let pen = Pen {
                        colours,
                        dark,
                        scale,
                        moving,
                    };
                    fill(&layer, &pen.chart(at, chart, None));
                    layers.push(layer.clone());
                    drawn.push((index, layer, Cell::new(None)));
                }
                Shape::Bar(share) => layers.push(foot(at, *share, colours.now)),
                Shape::Block(there) => {
                    let hex = if *there { colours.accent } else { colours.rest };
                    layers.push(flat(at, hex, 2.0));
                }
                Shape::Planned => layers.push(outline(at, colours.soft, 1.0, 2.0)),
                Shape::Line => layers.push(flat(at, colours.line, 0.0)),
                Shape::Shelf => layers.push(flat(at, shelf(dark), 0.0)),
                Shape::Ring => {
                    layers.push(outline(at, colours.link, 2.0, corners(at, size.width)));
                }
                Shape::Chevron(on) => layers.push(chevron(at, *on, colours.soft)),
                Shape::Row | Shape::Cell(_) => {}
            }
        }
        layers.extend(letters(texts, size.width, scale));
        layers.push(over.clone());
        tiles.push(under.clone());
        tiles.append(&mut layers);
        fill(&root, &tiles);
        Self {
            root,
            under,
            over,
            drawn,
            size,
            dark,
            scale,
        }
    }

    /// Shows this page in a layer, in place of the one before.
    pub fn put_on(&self, layer: &CALayer) {
        quietly(|| fill(layer, std::slice::from_ref(&self.root)));
    }

    /// Shows what the pointer and the keyboard are on.
    pub fn touch(&self, items: &[Item], hover: Option<usize>, focus: Option<usize>) {
        quietly(|| {
            let (mut under, mut over) = (Vec::new(), Vec::new());
            let pointed = hover.and_then(|index| items.get(index));
            if let Some(item) = pointed {
                let at = rect(&item.at);
                let colours = colours(item.on, self.dark);
                let line = |x: f64, y: f64, wide: f64, kind: Font, hex: u32| {
                    let (font, base) = font(kind);
                    // SAFETY: plain questions to a font.
                    let (below, thick) = unsafe {
                        (
                            apple::CTFontGetUnderlinePosition(font),
                            apple::CTFontGetUnderlineThickness(font),
                        )
                    };
                    let thick = snap(thick, self.scale).max(1.0 / self.scale);
                    let top = snap(y + base - below - thick / 2.0, self.scale);
                    flat(
                        NSRect::new(NSPoint::new(x, top), NSSize::new(wide, thick)),
                        hex,
                        0.0,
                    )
                };
                match &item.shape {
                    Shape::Row => under.push(flat(at, colours.hover, 8.0)),
                    // What lies on a tile would be hidden by a highlight.
                    Shape::Tile if item.act.is_some() => {
                        let radius = corners(at, self.size.width);
                        over.push(outline(at, colours.rest, 2.0, radius));
                    }
                    Shape::Picture(picture) if item.act.is_some() => {
                        let at = grow(covers::place(at, picture), 3.0);
                        over.push(outline(at, colours.link, 2.0, 5.0));
                    }
                    Shape::Button { main, .. } => {
                        if !main {
                            under.push(flat(at, colours.hover, BUTTON));
                        }
                        let hex = if *main { colours.on_main } else { colours.ink };
                        let (corner, wide) = inside(at);
                        over.push(line(corner.x, corner.y, wide, Font::Strong, hex));
                    }
                    Shape::Text {
                        text, font, wrap, ..
                    } => {
                        // Each line of a long name has its own.
                        let lines = set(text, *font, 0, at.size.width, *wrap);
                        let mut y = at.origin.y;
                        for (_, wide) in lines {
                            over.push(line(at.origin.x, y, wide, *font, colours.link));
                            y += font.line();
                        }
                    }
                    _ => {}
                }
            }
            if let Some(item) = focus.and_then(|index| items.get(index)) {
                let colours = colours(item.on, self.dark);
                let radius = match item.shape {
                    Shape::Button { .. } => BUTTON + 3.0,
                    Shape::Cell(_) => 6.0,
                    _ => 9.0,
                };
                // Parts stand close together, so a ring around one is close too.
                let room = if radius < 9.0 { 1.0 } else { 3.0 };
                over.push(outline(
                    grow(rect(&item.at), room),
                    colours.link,
                    2.0,
                    radius,
                ));
            }
            fill(&self.under, &under);
            fill(&self.over, &over);

            for (index, layer, lit) in &self.drawn {
                let part = |touched: Option<usize>| {
                    let touched = touched.filter(|&part| whole(items, part) == Some(*index))?;
                    match items[touched].shape {
                        Shape::Cell(part) => Some(part),
                        _ => None,
                    }
                };
                let wanted = part(hover).or_else(|| part(focus));
                let item = &items[*index];
                if let Shape::Chart(chart) = &item.shape
                    && lit.replace(wanted) != wanted
                {
                    let pen = Pen {
                        colours: colours(item.on, self.dark),
                        dark: self.dark,
                        scale: self.scale,
                        moving: false,
                    };
                    fill(layer, &pen.chart(rect(&item.at), chart, wanted));
                }
            }
        });
    }
}

/// Where a button's words start, and how long they are.
fn inside(at: NSRect) -> (NSPoint, f64) {
    let side = if at.size.height > 40.0 { 32.0 } else { 18.0 };
    let top = (at.size.height - Font::Strong.line()) / 2.0;
    let corner = NSPoint::new(at.origin.x + side, at.origin.y + top);
    (corner, at.size.width - 2.0 * side)
}

/// A page with its bar over it as one image, drawn from the same layers.
pub fn whole_page(page: &Sheet, bar: &Sheet) -> Retained<CGImage> {
    let both = CALayer::new();
    both.setFrame(NSRect::new(NSPoint::ZERO, page.size));
    quietly(|| {
        fill(&both, &[page.root.clone(), bar.root.clone()]);
        // On the screen the view turns the page over, since it counts from the top.
        both.setGeometryFlipped(true);
    });
    // An image counts from the bottom, and a page from the top.
    picture(&both, page.size, page.scale, true)
}

/// Draws a layer and all in it as an image.
pub fn picture(layer: &CALayer, size: NSSize, scale: f64, turned: bool) -> Retained<CGImage> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a page is far smaller than the limit"
    )]
    let (wide, tall) = (
        (size.width * scale) as isize,
        (size.height * scale) as isize,
    );
    // SAFETY: the context has memory of its own, and lives until the image is made.
    unsafe {
        let context = canvas(null_mut(), wide, tall, 0);
        apple::CGContextScaleCTM(&context, scale, if turned { -scale } else { scale });
        if turned {
            apple::CGContextTranslateCTM(&context, 0.0, -size.height);
        }
        layer.renderInContext(&context);
        owned(apple::CGBitmapContextCreateImage(&context))
    }
}
