//! Puts a page's shapes on the screen, or in a picture.

use maths::page::{Font, Ink, Item, MAP_ROW, Map, Mark, Rect, Shape};
use objc2::{AnyThread, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{
    NSAttributedStringNSExtendedStringDrawing, NSBezierPath, NSColor, NSFont, NSLineBreakMode,
    NSMutableParagraphStyle, NSStringDrawingOptions, NSTextAlignment,
};
use objc2_foundation::{
    NSAttributedString, NSDictionary, NSNumber, NSPoint, NSRect, NSSize, NSString,
};

use crate::apple::name;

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

pub fn colour(hex: u32) -> Retained<NSColor> {
    let part = |shift: u32| f64::from(hex >> shift & 0xff) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(part(16), part(8), part(0), 1.0)
}

/// AppKit's own values for these weights.
const REGULAR: f64 = 0.0;
const SEMIBOLD: f64 = 0.3;

fn font(kind: Font) -> Retained<NSFont> {
    // STIX Two comes with macOS; if it is ever missing, the system's serif is close enough.
    let serif = |name: &str, size: f64| {
        NSFont::fontWithName_size(&NSString::from_str(name), size)
            .unwrap_or_else(|| NSFont::systemFontOfSize(size))
    };
    match kind {
        Font::Title => serif("STIXTwoText_Medium", 34.0),
        Font::Clock => serif("STIXTwoText", 22.0),
        Font::Row => serif("STIXTwoText", 16.0),
        Font::Body => NSFont::systemFontOfSize_weight(13.0, REGULAR),
        Font::Strong => NSFont::systemFontOfSize_weight(13.0, SEMIBOLD),
    }
}

fn styled(
    text: &str,
    kind: Font,
    hex: u32,
    right: bool,
    wrap: bool,
    underline: bool,
) -> Retained<NSAttributedString> {
    let font = font(kind);
    let style = NSMutableParagraphStyle::new();
    style.setMinimumLineHeight(kind.line());
    style.setMaximumLineHeight(kind.line());
    style.setAlignment(if right {
        NSTextAlignment::Right
    } else {
        NSTextAlignment::Left
    });
    style.setLineBreakMode(if wrap {
        NSLineBreakMode::ByWordWrapping
    } else {
        NSLineBreakMode::ByTruncatingTail
    });
    // A fixed line height puts all the spare room above the letters; half of it belongs below.
    let spare = (kind.line() - (font.ascender() - font.descender())) / 2.0;
    // SAFETY: each key is paired below with the type it wants.
    unsafe {
        let keys = [
            name(c"NSFontAttributeName"),
            name(c"NSForegroundColorAttributeName"),
            name(c"NSParagraphStyleAttributeName"),
            name(c"NSBaselineOffsetAttributeName"),
            name(c"NSUnderlineStyleAttributeName"),
        ];
        let values: [Retained<AnyObject>; 5] = [
            font.into(),
            colour(hex).into(),
            style.into(),
            NSNumber::new_f64(spare).into(),
            NSNumber::new_isize(isize::from(underline)).into(),
        ];
        let attributes = NSDictionary::from_retained_objects(&keys, &values);
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &NSString::from_str(text),
            Some(&attributes),
        )
    }
}

/// How much room a text takes, no wider than `width`.
pub fn measure(text: &str, kind: Font, width: f64) -> (f64, f64) {
    let options = NSStringDrawingOptions::UsesLineFragmentOrigin;
    let size = styled(text, kind, 0, false, true, false)
        .boundingRectWithSize_options_context(NSSize::new(width, 10_000.0), options, None)
        .size;
    // Whole lines only, so that rows keep their rhythm.
    (
        size.width,
        (size.height / kind.line()).round().max(1.0) * kind.line(),
    )
}

pub fn rect(at: &Rect) -> NSRect {
    NSRect::new(NSPoint::new(at.x, at.y), NSSize::new(at.w, at.h))
}

fn write(text: &Retained<NSAttributedString>, at: NSRect) {
    let options = NSStringDrawingOptions::UsesLineFragmentOrigin
        | NSStringDrawingOptions::TruncatesLastVisibleLine;
    text.drawWithRect_options_context(at, options, None);
}

fn rounded(at: NSRect, radius: f64) -> Retained<NSBezierPath> {
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(at, radius, radius)
}

/// Draws a page into the current context, whose top left is the page's.
pub fn page(
    items: &[Item],
    colours: &Colours,
    hover: Option<usize>,
    focus: Option<usize>,
    visible: NSRect,
) {
    colour(colours.paper).setFill();
    NSBezierPath::fillRect(visible);
    let bottom = visible.origin.y + visible.size.height;
    for (index, item) in items.iter().enumerate() {
        if item.at.y > bottom || item.at.y + item.at.h < visible.origin.y {
            continue;
        }
        if let Shape::Map(map) = &item.shape {
            let under = hover.map(|index| &items[index].shape);
            let lit = match under {
                Some(Shape::Cell(cell)) => *cell,
                _ => map.at,
            };
            draw_map(rect(&item.at), map, lit, colours);
        }
        shape(item, colours, hover == Some(index));
        if focus == Some(index) {
            colour(colours.pen).setStroke();
            let ring = rounded(grow(rect(&item.at), 2.0), 8.0);
            ring.setLineWidth(2.0);
            ring.stroke();
        }
    }
}

fn grow(at: NSRect, by: f64) -> NSRect {
    NSRect::new(
        NSPoint::new(at.origin.x - by, at.origin.y - by),
        NSSize::new(at.size.width + 2.0 * by, at.size.height + 2.0 * by),
    )
}

fn shape(item: &Item, colours: &Colours, hover: bool) {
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
            // A little wider than measured, or rounding would cut the last letter.
            let room = if *right {
                NSPoint::new(at.origin.x - 2.0, at.origin.y)
            } else {
                at.origin
            };
            let at = NSRect::new(room, NSSize::new(at.size.width + 2.0, at.size.height));
            write(
                &styled(text, *font, hex, *right, *wrap, hover && item.act.is_some()),
                at,
            );
        }
        Shape::Button { text, main } => {
            if *main {
                colour(colours.pen).setFill();
                rounded(at, 8.0).fill();
            } else {
                if hover {
                    colour(colours.hover).setFill();
                    rounded(at, 8.0).fill();
                }
                colour(colours.line).setStroke();
                rounded(grow(at, -0.5), 7.5).stroke();
            }
            let hex = if *main { colours.on_pen } else { colours.ink };
            let inner = NSRect::new(
                NSPoint::new(at.origin.x + 18.0, at.origin.y + 9.0),
                NSSize::new(at.size.width - 34.0, 18.0),
            );
            write(&styled(text, Font::Strong, hex, false, false, hover), inner);
        }
        Shape::Square(mark) => square(at, *mark, 1.5, colours, colours.ink),
        Shape::Strip(cells) => {
            for (x, y, mark) in cells {
                let cell = NSRect::new(
                    NSPoint::new(at.origin.x + x, at.origin.y + y),
                    NSSize::new(6.0, 6.0),
                );
                match mark {
                    // The one being studied is filled, or it would be lost among so many.
                    Mark::Now => {
                        colour(colours.pen).setFill();
                        NSBezierPath::fillRect(cell);
                    }
                    mark => square(cell, *mark, 1.0, colours, colours.soft),
                }
            }
        }
        Shape::Level(level) => {
            for step in 0..5 {
                colour(if step < *level {
                    colours.ink
                } else {
                    colours.line
                })
                .setFill();
                #[expect(clippy::cast_precision_loss, reason = "five small steps")]
                let x = at.origin.x + step as f64 * 15.0;
                NSBezierPath::fillRect(NSRect::new(
                    NSPoint::new(x, at.origin.y),
                    NSSize::new(12.0, 4.0),
                ));
            }
        }
        Shape::Line => {
            colour(colours.line).setFill();
            NSBezierPath::fillRect(at);
        }
        Shape::Row if hover => {
            colour(colours.hover).setFill();
            rounded(at, 6.0).fill();
        }
        Shape::Row | Shape::Map(_) | Shape::Cell(_) => {}
    }
}

/// The square that ends a proof: an outline until it is earned.
fn square(at: NSRect, mark: Mark, width: f64, colours: &Colours, outline: u32) {
    match mark {
        Mark::Done => {
            colour(colours.ink).setFill();
            NSBezierPath::fillRect(at);
        }
        Mark::Now | Mark::Open => {
            colour(if mark == Mark::Now {
                colours.pen
            } else {
                outline
            })
            .setStroke();
            let path = NSBezierPath::bezierPathWithRect(grow(at, -width / 2.0));
            path.setLineWidth(width);
            path.stroke();
        }
    }
}

fn draw_map(at: NSRect, map: &Map, lit: usize, colours: &Colours) {
    let point = |x: f64, y: f64| NSPoint::new(at.origin.x + x, at.origin.y + y);
    let of = |&(from, to): &(usize, usize)| from == lit || to == lit;
    // The lines of the section in question go over the others.
    for line in map
        .lines
        .iter()
        .filter(|line| !of(line))
        .chain(map.lines.iter().filter(|line| of(line)))
    {
        let ((ax, ay, ..), (bx, by, ..)) = (&map.cells[line.0], &map.cells[line.1]);
        let (a, b) = (point(*ax, *ay), point(*bx, *by));
        let path = NSBezierPath::bezierPath();
        path.moveToPoint(a);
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
        path.curveToPoint_controlPoint1_controlPoint2(b, one, two);
        path.setLineWidth(if of(line) { 1.5 } else { 1.0 });
        colour(if of(line) { colours.pen } else { colours.line }).setStroke();
        path.stroke();
    }
    for (x, y, mark, ..) in &map.cells {
        let cell = NSRect::new(point(x - 5.0, y - 5.0), NSSize::new(10.0, 10.0));
        let fill = match mark {
            Mark::Done => colours.ink,
            Mark::Now => colours.pen,
            Mark::Open => colours.paper,
        };
        colour(fill).setFill();
        NSBezierPath::fillRect(cell);
        if *mark == Mark::Open {
            square(cell, *mark, 1.5, colours, colours.soft);
        }
    }
    let (.., label, title) = &map.cells[lit];
    let room = |x: f64| {
        let top = at.origin.y + at.size.height - 24.0;
        NSRect::new(
            NSPoint::new(at.origin.x + x, top),
            NSSize::new(at.size.width - x, Font::Row.line()),
        )
    };
    write(
        &styled(label, Font::Row, colours.soft, false, false, false),
        room(0.0),
    );
    let x = measure(label, Font::Row, at.size.width).0.ceil() + 8.0;
    write(
        &styled(title, Font::Row, colours.ink, false, false, false),
        room(x),
    );
}
