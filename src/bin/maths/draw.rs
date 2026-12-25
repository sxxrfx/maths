//! Puts a page on the screen, or in a picture.
//!
//! A page is a tree of layers. Only its letters have pixels, all in one picture just large
//! enough for them; squares, lines and buttons are layers that macOS fills by itself. So
//! pointing at something changes a layer or two, and no letter is drawn again.
//!
//! Nothing here is AppKit's, so a page can be made on another thread while AppKit still starts.

use std::{
    cell::Cell,
    ptr::{null, null_mut},
    sync::OnceLock,
};

use maths::page::{Font, Ink, Item, MAP_ROW, Map, Mark, Rect, Shape, WIDTH};
use objc2::{AnyThread, class, msg_send, rc::Retained, runtime::AnyObject};
use objc2_core_graphics::{CGColor, CGContext, CGImage, CGMutablePath, CGPath};
use objc2_foundation::{
    NSArray, NSAttributedString, NSDictionary, NSNumber, NSPoint, NSRange, NSRect, NSSize, NSString,
};
use objc2_quartz_core::{CALayer, CAShapeLayer, CATransaction};

use crate::apple::{self, name, owned};

/// Paper and ink by day, a blackboard by night.
pub struct Colours {
    pub paper: u32,
    ink: u32,
    soft: u32,
    line: u32,
    pen: u32,
    on_pen: u32,
    hover: u32,
}

const PAPER: Colours = Colours {
    paper: 0xffffff,
    ink: 0x17191e,
    soft: 0x5d636e,
    line: 0xdfe1e5,
    pen: 0x1c43b8,
    on_pen: 0xffffff,
    hover: 0xf1f3f7,
};
const BOARD: Colours = Colours {
    paper: 0x131816,
    ink: 0xeceee8,
    soft: 0x9ca59f,
    line: 0x2b332f,
    pen: 0xf0d374,
    on_pen: 0x17191e,
    hover: 0x1d2421,
};

pub fn colours(dark: bool) -> &'static Colours {
    if dark { &BOARD } else { &PAPER }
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

/// The five fonts and how high each stands in its line.
struct Fonts([(Retained<AnyObject>, f64); 5]);

// SAFETY: CoreText's fonts never change, and Apple allows using one on several threads.
unsafe impl Send for Fonts {}
// SAFETY: as above.
unsafe impl Sync for Fonts {}

fn font(kind: Font) -> &'static (Retained<AnyObject>, f64) {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    const SYSTEM: u32 = 2;
    const SEMIBOLD: f64 = 0.3;
    let fonts = FONTS.get_or_init(|| {
        // SAFETY: each call is given what CoreText documents for it and returns a new font.
        // A missing STIX Two, which comes with macOS, gives another font and no error.
        let made = unsafe {
            let system =
                || owned::<AnyObject>(apple::CTFontCreateUIFontForLanguage(SYSTEM, 13.0, null()));
            let serif = |name: &str, size: f64| {
                owned::<AnyObject>(apple::CTFontCreateWithName(
                    &NSString::from_str(name),
                    size,
                    null(),
                ))
            };
            let weight = NSDictionary::from_retained_objects(
                &[name(c"kCTFontWeightTrait")],
                &[NSNumber::new_f64(SEMIBOLD)],
            );
            let traits =
                NSDictionary::from_retained_objects(&[name(c"kCTFontTraitsAttribute")], &[weight]);
            let wanted = owned::<AnyObject>(apple::CTFontDescriptorCreateWithAttributes(
                (&raw const *traits).cast(),
            ));
            let strong = apple::CTFontCreateCopyWithAttributes(&system(), 13.0, null(), &wanted);
            [
                (Font::Title, serif("STIXTwoText_Medium", 34.0)),
                (Font::Clock, serif("STIXTwoText", 22.0)),
                (Font::Row, serif("STIXTwoText", 16.0)),
                (Font::Body, system()),
                (Font::Strong, owned(strong)),
            ]
        };
        Fonts(made.map(|(kind, font)| {
            // SAFETY: plain questions to a font.
            let (up, down) = unsafe {
                (
                    apple::CTFontGetAscent(&font),
                    apple::CTFontGetDescent(&font),
                )
            };
            // The letters stand in the middle of their line.
            let base = (kind.line() - up - down) / 2.0 + up;
            (font, base)
        }))
    });
    &fonts.0[kind as usize]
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
            let used = if closer == 0.0 { 2 } else { 3 };
            let (ink, closer) = (colour(hex), NSNumber::new_f64(-closer));
            let values: [&AnyObject; 3] = [&font(kind).0, (*ink).as_ref(), &closer];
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
}

impl Words {
    fn new(text: &str, kind: Font, hex: u32, at: NSPoint, width: f64) -> Self {
        let lines = set(text, kind, hex, width, false);
        Self { lines, kind, at }
    }

    /// Whole points, with room for letters that lean out of their line.
    fn size(&self) -> (f64, f64) {
        let wide = self.lines.iter().map(|line| line.1).fold(0.0, f64::max);
        #[expect(clippy::cast_precision_loss, reason = "a text has few lines")]
        let tall = self.lines.len() as f64 * self.kind.line();
        (wide.ceil() + 2.0 * LEAN, tall)
    }
}

const LEAN: f64 = 2.0;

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
            let mut base = place.y + font(words.kind).1;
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
        let corner = NSPoint::new(snap(words.at.x, scale) - LEAN, snap(words.at.y, scale));
        layer.setFrame(NSRect::new(corner, NSSize::new(wide, tall)));
        layer.setContentsScale(scale);
        layer.setContentsRect(NSRect::new(
            NSPoint::new(place.x / sheet.width, place.y / sheet.height),
            NSSize::new(wide / sheet.width, tall / sheet.height),
        ));
        // SAFETY: a surface is one of the things a layer can show.
        unsafe { layer.setContents(Some(&picture)) };
        layer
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

    fn square(&mut self, x: f64, y: f64, side: f64) {
        let at = NSRect::new(NSPoint::new(x, y), NSSize::new(side, side));
        // SAFETY: the path is ours alone, and no transform is given.
        unsafe { apple::CGPathAddRect(&self.0, null(), at) }
    }

    /// One of the five steps of a level.
    fn bar(&mut self, x: f64, y: f64) {
        let at = NSRect::new(NSPoint::new(x, y), NSSize::new(12.0, 4.0));
        // SAFETY: as above.
        unsafe { apple::CGPathAddRect(&self.0, null(), at) }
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

/// Many small squares as three layers, one for each mark.
fn squares(
    cells: impl Iterator<Item = (f64, f64, Mark)>,
    side: f64,
    width: f64,
    behind: Option<u32>,
    colours: &Colours,
) -> [Retained<CAShapeLayer>; 3] {
    let (mut done, mut now, mut open) = (Path::new(), Path::new(), Path::new());
    for (x, y, mark) in cells {
        match mark {
            Mark::Done => done.square(x, y, side),
            Mark::Now => now.square(x, y, side),
            Mark::Open => open.square(x + width / 2.0, y + width / 2.0, side - width),
        }
    }
    [
        done.layer(Some(colours.ink), None),
        now.layer(Some(colours.pen), None),
        open.layer(behind, Some((colours.soft, width))),
    ]
}

fn map_layers(
    at: NSRect,
    map: &Map,
    lit: usize,
    colours: &Colours,
    scale: f64,
) -> Vec<Retained<CALayer>> {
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
        own.layer(None, Some((colours.pen, 1.5))).into_super(),
    ];
    layers
        .extend(squares(cells, 10.0, 1.5, Some(colours.paper), colours).map(Retained::into_super));

    let (.., label, title) = &map.cells[lit];
    let foot = at.size.height - 24.0;
    let x = measure(label, Font::Row, at.size.width).0.ceil() + 8.0;
    let texts = vec![
        Words::new(
            label,
            Font::Row,
            colours.soft,
            point(0.0, foot),
            at.size.width,
        ),
        Words::new(
            title,
            Font::Row,
            colours.ink,
            point(x, foot),
            at.size.width - x,
        ),
    ];
    layers.extend(letters(texts, scale));
    layers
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

/// A page as layers, and the three of them that change under the pointer.
pub struct Sheet {
    pub root: Retained<CALayer>,
    /// The highlight behind what is pointed at.
    under: Retained<CALayer>,
    /// Its underline, and the ring around what the keyboard is on.
    over: Retained<CALayer>,
    /// The map, if the page has one, and the square whose lines stand out.
    map: Option<(Retained<CALayer>, Cell<usize>)>,
    pub height: f64,
    pub dark: bool,
    pub scale: f64,
}

// SAFETY: layers may be made on any thread, and a sheet is only ever with one at a time.
unsafe impl Send for Sheet {}

impl Sheet {
    pub fn new(items: &[Item], height: f64, dark: bool, scale: f64) -> Self {
        quietly(|| Self::build(items, height, dark, scale))
    }

    fn build(items: &[Item], height: f64, dark: bool, scale: f64) -> Self {
        let colours = colours(dark);
        let whole = NSRect::new(NSPoint::ZERO, NSSize::new(WIDTH, height));
        let root = flat(whole, colours.paper, 0.0);
        let (under, over) = (CALayer::new(), CALayer::new());
        let mut layers = vec![under.clone()];
        let mut texts = Vec::new();
        let mut map = None;
        for item in items {
            let at = rect(&item.at);
            match &item.shape {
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
                        Ink::Pen => colours.pen,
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
                    });
                }
                Shape::Button { text, main } => {
                    let hex = if *main {
                        layers.push(flat(at, colours.pen, 8.0));
                        colours.on_pen
                    } else {
                        layers.push(outline(at, colours.line, 1.0, 8.0));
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
                    Mark::Done => flat(at, colours.ink, 0.0),
                    Mark::Now => outline(at, colours.pen, 1.5, 0.0),
                    Mark::Open => outline(at, colours.ink, 1.5, 0.0),
                }),
                Shape::Strip(cells) => {
                    let cells = cells
                        .iter()
                        .map(|(x, y, mark)| (at.origin.x + x, at.origin.y + y, *mark));
                    layers
                        .extend(squares(cells, 6.0, 1.0, None, colours).map(Retained::into_super));
                }
                Shape::Level(level) => {
                    let (mut have, mut lack) = (Path::new(), Path::new());
                    for step in 0..5 {
                        #[expect(clippy::cast_precision_loss, reason = "five small steps")]
                        let x = at.origin.x + step as f64 * 15.0;
                        let path = if step < *level { &mut have } else { &mut lack };
                        path.bar(x, at.origin.y);
                    }
                    layers.push(have.layer(Some(colours.ink), None).into_super());
                    layers.push(lack.layer(Some(colours.line), None).into_super());
                }
                Shape::Line => layers.push(flat(at, colours.line, 0.0)),
                Shape::Map(drawn) => {
                    let layer = CALayer::new();
                    fill(&layer, &map_layers(at, drawn, drawn.at, colours, scale));
                    layers.push(layer.clone());
                    map = Some((layer, Cell::new(drawn.at)));
                }
                Shape::Row | Shape::Cell(_) => {}
            }
        }
        layers.extend(letters(texts, scale));
        layers.push(over.clone());
        fill(&root, &layers);
        Self {
            root,
            under,
            over,
            map,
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
            let colours = colours(self.dark);
            let (mut under, mut over) = (Vec::new(), Vec::new());
            let pointed = hover.and_then(|index| items.get(index));
            if let Some(item) = pointed {
                let at = rect(&item.at);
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
                            under.push(flat(at, colours.hover, 8.0));
                        }
                        let hex = if *main { colours.on_pen } else { colours.ink };
                        let (x, y) = (at.origin.x + 18.0, at.origin.y + 9.0);
                        over.push(line(x, y, at.size.width - 36.0, Font::Strong, hex));
                    }
                    Shape::Text { font, .. } => {
                        over.push(line(
                            at.origin.x,
                            at.origin.y,
                            at.size.width,
                            *font,
                            colours.pen,
                        ));
                    }
                    _ => {}
                }
            }
            if let Some(item) = focus.and_then(|index| items.get(index)) {
                over.push(outline(grow(rect(&item.at), 3.0), colours.pen, 2.0, 9.0));
            }
            fill(&self.under, &under);
            fill(&self.over, &over);

            let drawn = items.iter().find_map(|item| match &item.shape {
                Shape::Map(map) => Some((rect(&item.at), map)),
                _ => None,
            });
            if let (Some((layer, lit)), Some((at, map))) = (&self.map, drawn) {
                let wanted = match pointed.map(|item| &item.shape) {
                    Some(Shape::Cell(cell)) => *cell,
                    _ => map.at,
                };
                if lit.replace(wanted) != wanted {
                    fill(layer, &map_layers(at, map, wanted, colours, self.scale));
                }
            }
        });
    }

    /// The page as an image, drawn from the same layers.
    pub fn picture(&self) -> Retained<CGImage> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a page is far smaller than the limit"
        )]
        let (wide, tall) = (
            (WIDTH * self.scale) as isize,
            (self.height * self.scale) as isize,
        );
        // On the screen the view turns the page over, since it counts from the top.
        quietly(|| self.root.setGeometryFlipped(true));
        // SAFETY: the context has memory of its own, and lives until the image is made.
        unsafe {
            let context = canvas(null_mut(), wide, tall, 0);
            // An image counts from the bottom, and a page from the top.
            apple::CGContextScaleCTM(&context, self.scale, -self.scale);
            apple::CGContextTranslateCTM(&context, 0.0, -self.height);
            self.root.renderInContext(&context);
            owned(apple::CGBitmapContextCreateImage(&context))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_drawn_in_one_line_gets_the_room_of_one() {
        apple::load(apple::APP_KIT);
        let tall = measure("Check: 1 Whole numbers", Font::Title, 372.0).1;
        assert!((tall - Font::Title.line()).abs() < 0.1, "{tall}");
    }
}
