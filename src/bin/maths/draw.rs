//! Puts a page on the screen, or in a picture.
//!
//! A page is a tree of layers. Only its letters have pixels, all in one picture just large
//! enough for them; squares, lines and buttons are layers that macOS fills by itself. So
//! pointing at something changes a layer or two, and no letter is drawn again.
//!
//! Nothing here is AppKit's, so a page can be made on another thread while AppKit still starts.

use std::{
    cell::Cell,
    ffi::CStr,
    ptr::{null, null_mut},
    sync::OnceLock,
};

use maths::page::{
    CAPTION, Chart, Font, Grade, Ground, Ink, Item, Kind, MAP_ROW, Map, Mark, Rect, SIZES, Shape,
    WIDTH, whole,
};
use objc2::{AnyThread, class, msg_send, rc::Retained, runtime::AnyObject};
use objc2_core_graphics::{CGColor, CGContext, CGImage, CGMutablePath, CGPath};
use objc2_foundation::{
    NSArray, NSAttributedString, NSDictionary, NSNumber, NSPoint, NSRange, NSRect, NSSize, NSString,
};
use objc2_quartz_core::{
    CABasicAnimation, CALayer, CAMediaTiming, CAMediaTimingFunction, CAShapeLayer, CATransaction,
};

use crate::apple::{self, name, owned};

/// What a ground and everything on it look like.
pub struct Colours {
    pub back: u32,
    ink: u32,
    soft: u32,
    line: u32,
    /// Words that do something.
    link: u32,
    main: u32,
    on_main: u32,
    /// Shapes that count: what is done, the best week. Too light for small letters.
    accent: u32,
    /// Shapes that do not yet.
    rest: u32,
    hover: u32,
}

const DAY: Colours = Colours {
    back: 0xffffff,
    ink: 0x0b0d12,
    soft: 0x5a6070,
    line: 0xe3e1da,
    link: 0x0a7a52,
    main: 0x0a7a52,
    on_main: 0xffffff,
    accent: 0x0a7a52,
    rest: 0xc4c1b6,
    hover: 0xf4f2ec,
};
const NIGHT: Colours = Colours {
    back: 0x13161f,
    ink: 0xf5f6f8,
    soft: 0xa2a8b6,
    line: 0x2a3040,
    link: 0xbdf5d6,
    main: 0xbdf5d6,
    on_main: 0x06281d,
    accent: 0xbdf5d6,
    rest: 0x4a5268,
    hover: 0x1e2330,
};
// Tiles are the same by day and by night.
const MINT: Colours = Colours {
    back: 0xbdf5d6,
    ink: 0x06281d,
    soft: 0x2e5a49,
    line: 0x7fcba6,
    link: 0x086343,
    main: 0x06281d,
    on_main: 0xbdf5d6,
    accent: 0x0a7a52,
    rest: 0x7fcba6,
    hover: 0xa9e6c4,
};
const CREAM: Colours = Colours {
    back: 0xfff3e2,
    ink: 0x191412,
    soft: 0x6b5c4e,
    line: 0xf4e3cc,
    link: 0x191412,
    main: 0x191412,
    on_main: 0xfff3e2,
    accent: 0xdc4a0b,
    rest: 0xf3c39a,
    hover: 0xf4e3cc,
};
const LILAC: Colours = Colours {
    back: 0xd5c4ff,
    ink: 0x1c1036,
    soft: 0x4a3b78,
    line: 0xb199ee,
    link: 0x3b1a9e,
    main: 0x3b1a9e,
    on_main: 0xd5c4ff,
    accent: 0x3b1a9e,
    rest: 0xb199ee,
    hover: 0xc6b1fb,
};
/// Days with nothing, and with more and more, on cream.
const HEAT: [u32; 5] = [0xf4e3cc, 0xffc98a, 0xfb923c, 0xdc4a0b, 0x7c2408];

pub fn colours(on: Ground, dark: bool) -> &'static Colours {
    match on {
        Ground::Paper if dark => &NIGHT,
        Ground::Paper => &DAY,
        Ground::Mint => &MINT,
        Ground::Cream => &CREAM,
        Ground::Lilac => &LILAC,
    }
}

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

/// The system's own font at its size and weight, made when it is first needed.
fn font(kind: Font) -> (&'static AnyObject, f64) {
    static FONTS: [OnceLock<Set>; 3 + SIZES.len()] = [const { OnceLock::new() }; 3 + SIZES.len()];
    const SYSTEM: u32 = 2;
    const SEMIBOLD: f64 = 0.3;
    const BOLD: f64 = 0.4;
    let (place, size, weight) = match kind {
        Font::Body => (0, 13.0, None),
        Font::Strong => (1, 13.0, Some(SEMIBOLD)),
        Font::Row => (2, 14.0, None),
        Font::Big(size) => {
            let place = SIZES.iter().position(|other| *other == size);
            (3 + place.unwrap_or(0), f64::from(size), Some(BOLD))
        }
    };
    let set = FONTS[place].get_or_init(|| {
        // SAFETY: each call is given what CoreText documents for it and returns a new font.
        let font = unsafe {
            let plain: Retained<AnyObject> =
                owned(apple::CTFontCreateUIFontForLanguage(SYSTEM, size, null()));
            match weight {
                None => plain,
                Some(weight) => {
                    let weight = NSDictionary::from_retained_objects(
                        &[name(c"kCTFontWeightTrait")],
                        &[NSNumber::new_f64(weight)],
                    );
                    let traits = NSDictionary::from_retained_objects(
                        &[name(c"kCTFontTraitsAttribute")],
                        &[weight],
                    );
                    let wanted = owned::<AnyObject>(apple::CTFontDescriptorCreateWithAttributes(
                        (&raw const *traits).cast(),
                    ));
                    owned(apple::CTFontCreateCopyWithAttributes(
                        &plain,
                        size,
                        null(),
                        &wanted,
                    ))
                }
            }
        };
        // SAFETY: plain questions to a font.
        let (up, down) = unsafe {
            (
                apple::CTFontGetAscent(&font),
                apple::CTFontGetDescent(&font),
            )
        };
        // The letters stand in the middle of their line.
        let base = (kind.line() - up - down) / 2.0 + up;
        Set(font, base)
    });
    (&set.0, set.1)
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
        Font::Big(size) => (f64::from(size) * 0.1).ceil(),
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
struct Words {
    lines: Vec<Line>,
    kind: Font,
    at: NSPoint,
    /// They come up from under their line the first time they are seen.
    rise: bool,
}

impl Words {
    fn new(text: &str, kind: Font, hex: u32, at: NSPoint, width: f64) -> Self {
        let lines = set(text, kind, hex, width, false);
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
const BUTTON: f64 = 12.0;

/// Draws all the letters into one picture and gives each text a layer that shows its part.
fn letters(mut texts: Vec<Words>, scale: f64) -> Vec<Retained<CALayer>> {
    // Rows of texts equally tall leave the least empty.
    texts.retain(|words| !words.lines.is_empty());
    texts.sort_by(|a, b| b.size().1.total_cmp(&a.size().1));
    let widest = texts
        .iter()
        .map(|words| words.size().0)
        .fold(WIDTH, f64::max);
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
fn surface(size: NSSize, scale: f64, draw: impl FnOnce(&CGContext)) -> Retained<AnyObject> {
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

fn flat(at: NSRect, hex: u32, radius: f64) -> Retained<CALayer> {
    let layer = CALayer::new();
    layer.setFrame(at);
    layer.setBackgroundColor(Some(&colour(hex)));
    layer.setCornerRadius(radius);
    layer
}

/// An outline just inside `at`.
fn outline(at: NSRect, hex: u32, width: f64, radius: f64) -> Retained<CALayer> {
    let layer = CALayer::new();
    layer.setFrame(at);
    layer.setBorderColor(Some(&colour(hex)));
    layer.setBorderWidth(width);
    layer.setCornerRadius(radius);
    layer
}

struct Path(Retained<CGMutablePath>);

impl Path {
    fn new() -> Self {
        // SAFETY: makes an empty path.
        Self(unsafe { owned(apple::CGPathCreateMutable()) })
    }

    fn block(&mut self, at: NSRect, radius: f64) {
        // SAFETY: the path is ours alone, no transform is given, and no block here is smaller
        // than its corners.
        unsafe { apple::CGPathAddRoundedRect(&self.0, null(), at, radius, radius) }
    }

    fn square(&mut self, x: f64, y: f64, side: f64, radius: f64) {
        let at = NSRect::new(NSPoint::new(x, y), NSSize::new(side, side));
        self.block(at, radius);
    }

    fn curve(&mut self, from: NSPoint, one: NSPoint, two: NSPoint, to: NSPoint) {
        // SAFETY: as above.
        unsafe {
            apple::CGPathMoveToPoint(&self.0, null(), from.x, from.y);
            apple::CGPathAddCurveToPoint(&self.0, null(), one.x, one.y, two.x, two.y, to.x, to.y);
        }
    }

    fn layer(&self, fill: Option<u32>, line: Option<(u32, f64)>) -> Retained<CAShapeLayer> {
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

/// Many small squares as three layers, one for each mark: full, a ring, and pale.
fn squares(
    cells: impl Iterator<Item = (f64, f64, Mark)>,
    side: f64,
    width: f64,
    radius: f64,
    colours: &Colours,
) -> [Retained<CAShapeLayer>; 3] {
    let (mut done, mut now, mut open) = (Path::new(), Path::new(), Path::new());
    for (x, y, mark) in cells {
        match mark {
            Mark::Done => done.square(x, y, side, radius),
            Mark::Now => {
                let inside = width / 2.0;
                now.square(x + inside, y + inside, side - width, radius - inside);
            }
            Mark::Open => open.square(x, y, side, radius),
        }
    }
    [
        done.layer(Some(colours.accent), None),
        now.layer(Some(colours.back), Some((colours.accent, width))),
        open.layer(Some(colours.rest), None),
    ]
}

/// A square, or a part of a bar, as full as an exercise went well.
fn grade(at: NSRect, grade: Grade, on: Ground, colours: &Colours) -> Retained<CALayer> {
    // On paper green is kept for what is finished.
    let hex = if on == Ground::Paper {
        colours.ink
    } else {
        colours.accent
    };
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

/// A map's or chart's layers, and how they are to be drawn.
struct Pen<'a> {
    colours: &'a Colours,
    scale: f64,
    /// The parts appear one after another.
    moving: bool,
}

impl Pen<'_> {
    /// The words under a chart or map: a few pale ones, then the rest.
    fn caption(&self, at: NSRect, pale: &str, words: &str, kind: Font) -> Vec<Retained<CALayer>> {
        let wide = at.size.width;
        let y = at.origin.y + at.size.height - (CAPTION + kind.line()) / 2.0 + 2.0;
        let x = match measure(pale, kind, wide).0.ceil() {
            0.0 => 0.0,
            pale => pale + 8.0,
        };
        let place = |x: f64| NSPoint::new(at.origin.x + x, y);
        let texts = vec![
            Words::new(pale, kind, self.colours.soft, place(0.0), wide),
            Words::new(words, kind, self.colours.ink, place(x), wide - x),
        ];
        letters(texts, self.scale)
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
                Kind::Weeks => {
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
                Kind::Days => {
                    let layer = flat(place, HEAT[usize::from(part.step.min(4))], 4.0);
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
        layers.extend(self.caption(at, "", &words, Font::Body));
        layers
    }

    fn shape(&self, at: NSRect, shape: &Shape, pointed: Option<usize>) -> Vec<Retained<CALayer>> {
        match shape {
            Shape::Map(map) => self.map(at, map, pointed.unwrap_or(map.at)),
            Shape::Chart(chart) => self.chart(at, chart, pointed),
            _ => Vec::new(),
        }
    }

    fn map(&self, at: NSRect, map: &Map, lit: usize) -> Vec<Retained<CALayer>> {
        let colours = self.colours;
        let point = |x: f64, y: f64| NSPoint::new(at.origin.x + x, at.origin.y + y);
        let (mut others, mut own) = (Path::new(), Path::new());
        for &(from, to) in &map.lines {
            let ((ax, ay, ..), (bx, by, ..)) = (&map.cells[from], &map.cells[to]);
            // Around the squares between: over them in a row, past them in a column.
            let (one, two) = if ay == by {
                let rise = if (bx - ax).abs() > map.step + 1.0 {
                    14.0
                } else {
                    0.0
                };
                let third = (bx - ax) / 3.0;
                (point(ax + third, ay - rise), point(bx - third, by - rise))
            } else if ax == bx && (by - ay).abs() > MAP_ROW + 1.0 {
                let (side, down) = (ax + map.step * 0.7, MAP_ROW * 0.6);
                (point(side, ay + down), point(side, by - down))
            } else {
                let middle = f64::midpoint(*ay, *by);
                (point(*ax, middle), point(*bx, middle))
            };
            let path = if from == lit || to == lit {
                &mut own
            } else {
                &mut others
            };
            path.curve(point(*ax, *ay), one, two, point(*bx, *by));
        }
        let cells = map.cells.iter().map(|(x, y, mark, ..)| {
            let corner = point(x - 5.0, y - 5.0);
            (corner.x, corner.y, *mark)
        });
        // The lines of the section in question go over the others, and the squares over all.
        let mut layers: Vec<Retained<CALayer>> = vec![
            others.layer(None, Some((colours.line, 1.0))).into_super(),
            own.layer(None, Some((colours.accent, 2.0))).into_super(),
        ];
        if self.moving {
            for (layer, after) in layers.iter().zip([0.1, 0.4]) {
                appear(layer, c"strokeEnd", 0.0, 0.9, after);
            }
        }
        layers.extend(squares(cells, 10.0, 2.0, 3.0, colours).map(Retained::into_super));
        let (.., label, title) = &map.cells[lit];
        layers.extend(self.caption(at, label, title, Font::Row));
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

fn fill(layer: &CALayer, with: &[Retained<CALayer>]) {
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
    /// The page's map and charts: which item each is, its layer, and the part pointed at.
    drawn: Vec<(usize, Retained<CALayer>, Cell<Option<usize>>)>,
    pub height: f64,
    pub dark: bool,
    pub scale: f64,
}

// SAFETY: layers may be made on any thread, and a sheet is only ever with one at a time.
unsafe impl Send for Sheet {}

impl Sheet {
    /// With `moving`, large words, charts and maps appear one after another.
    pub fn new(items: &[Item], height: f64, dark: bool, scale: f64, moving: bool) -> Self {
        quietly(|| Self::build(items, height, dark, scale, moving))
    }

    fn build(items: &[Item], height: f64, dark: bool, scale: f64, moving: bool) -> Self {
        let whole = NSRect::new(NSPoint::ZERO, NSSize::new(WIDTH, height));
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
                Shape::Tile => {
                    // One that is the whole page has the panel's corners.
                    let radius = if at.size.width < WIDTH { 20.0 } else { 0.0 };
                    tiles.push(flat(at, colours.back, radius));
                }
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
                        rise: moving && item.on != Ground::Paper && matches!(font, Font::Big(_)),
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
                    let corner = NSPoint::new(at.origin.x + 18.0, at.origin.y + 9.0);
                    texts.push(Words::new(
                        text,
                        Font::Strong,
                        hex,
                        corner,
                        at.size.width - 36.0,
                    ));
                }
                Shape::Square(mark) => layers.push(match mark {
                    Mark::Done => flat(at, colours.accent, 3.0),
                    Mark::Now => outline(at, colours.accent, 2.0, 3.0),
                    Mark::Open => flat(at, colours.rest, 3.0),
                }),
                Shape::Grade(result) => layers.push(grade(at, *result, item.on, colours)),
                Shape::Strip(cells) => {
                    let cells = cells
                        .iter()
                        .map(|(x, y, mark)| (at.origin.x + x, at.origin.y + y, *mark));
                    layers.extend(squares(cells, 6.0, 1.5, 2.0, colours).map(Retained::into_super));
                }
                Shape::Level(level) => {
                    let (mut have, mut lack) = (Path::new(), Path::new());
                    for step in 0..5 {
                        #[expect(clippy::cast_precision_loss, reason = "five small steps")]
                        let x = at.origin.x + step as f64 * 15.0;
                        let path = if step < *level { &mut have } else { &mut lack };
                        let bar = NSPoint::new(x, at.origin.y);
                        path.block(NSRect::new(bar, NSSize::new(12.0, at.size.height)), 2.0);
                    }
                    layers.push(have.layer(Some(colours.accent), None).into_super());
                    layers.push(lack.layer(Some(colours.rest), None).into_super());
                }
                Shape::Line => layers.push(flat(at, colours.line, 0.0)),
                Shape::Map(_) | Shape::Chart(_) => {
                    let layer = CALayer::new();
                    let pen = Pen {
                        colours,
                        scale,
                        moving,
                    };
                    fill(&layer, &pen.shape(at, &item.shape, None));
                    layers.push(layer.clone());
                    drawn.push((index, layer, Cell::new(None)));
                }
                Shape::Row | Shape::Cell(_) => {}
            }
        }
        layers.extend(letters(texts, scale));
        layers.push(over.clone());
        tiles.push(under.clone());
        tiles.append(&mut layers);
        fill(&root, &tiles);
        Self {
            root,
            under,
            over,
            drawn,
            height,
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
                    Shape::Row => under.push(flat(at, colours.hover, 6.0)),
                    Shape::Button { main, .. } => {
                        if !main {
                            under.push(flat(at, colours.hover, BUTTON));
                        }
                        let hex = if *main { colours.on_main } else { colours.ink };
                        let (x, y) = (at.origin.x + 18.0, at.origin.y + 9.0);
                        over.push(line(x, y, at.size.width - 36.0, Font::Strong, hex));
                    }
                    Shape::Text { font, .. } => {
                        over.push(line(
                            at.origin.x,
                            at.origin.y,
                            at.size.width,
                            *font,
                            colours.link,
                        ));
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
                if lit.replace(wanted) != wanted {
                    let pen = Pen {
                        colours: colours(item.on, self.dark),
                        scale: self.scale,
                        moving: false,
                    };
                    fill(layer, &pen.shape(rect(&item.at), &item.shape, wanted));
                }
            }
        });
    }

    /// The page as an image, drawn from the same layers.
    pub fn picture(&self) -> Retained<CGImage> {
        // On the screen the view turns the page over, since it counts from the top.
        quietly(|| self.root.setGeometryFlipped(true));
        // An image counts from the bottom, and a page from the top.
        picture(
            &self.root,
            NSSize::new(WIDTH, self.height),
            self.scale,
            true,
        )
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    const GROUNDS: [Ground; 4] = [Ground::Paper, Ground::Mint, Ground::Cream, Ground::Lilac];

    #[test]
    fn a_title_drawn_in_one_line_gets_the_room_of_one() {
        apple::load(apple::APP_KIT);
        let title = Font::Big(28);
        let tall = measure("Check: 1 Whole numbers", title, 372.0).1;
        assert!((tall - title.line()).abs() < 0.1, "{tall}");
    }

    /// How much light a colour gives, as the web's rules for contrast count it.
    fn light(hex: u32) -> f64 {
        let part = |shift: u32| {
            let part = f64::from(hex >> shift & 0xff) / 255.0;
            if part <= 0.04045 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0)
    }

    #[test]
    fn letters_can_be_read_on_every_ground() {
        let contrast = |one: u32, other: u32| {
            let (one, other) = (light(one), light(other));
            (one.max(other) + 0.05) / (one.min(other) + 0.05)
        };
        for (on, dark) in GROUNDS.iter().flat_map(|on| [(on, false), (on, true)]) {
            let of = colours(*on, dark);
            for (text, back) in [
                (of.ink, of.back),
                (of.soft, of.back),
                (of.link, of.back),
                (of.on_main, of.main),
                (of.ink, of.hover),
                (of.soft, of.hover),
                (of.link, of.hover),
            ] {
                let is = contrast(text, back);
                assert!(is >= 4.5, "{text:06x} on {back:06x}, {on:?}: {is:.2}");
            }
            // Shapes need less.
            assert!(contrast(of.accent, of.back) >= 3.0, "{on:?}");
        }
    }
}
