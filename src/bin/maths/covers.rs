//! Covers and video pictures. Each comes from its copy on the disk, as small as it is shown, and
//! is drawn when there is none: a block of one colour with the title and a figure.

use std::{
    collections::{HashMap, HashSet},
    ptr::null,
    sync::Mutex,
    thread,
};

use maths::{
    colours::Colours,
    page::{Font, Item, Kind, Picture, Shape},
    pictures,
    record::sum,
    store,
};
use objc2::{rc::Retained, runtime::AnyObject};
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSDictionary, NSNumber, NSPoint, NSRect, NSSize, NSString, NSURL};
use objc2_quartz_core::CALayer;

use crate::{
    apple::{self, name},
    draw::{Path, Words, flat, measure, outline, rect, surface},
};

/// A picture as it is shown, and how wide it is for its height.
#[derive(Clone)]
struct Image(Retained<AnyObject>, f64);

// SAFETY: an image never changes, and Apple allows using one on several threads.
unsafe impl Send for Image {}

/// The pictures of the page that is shown, by link and size in pixels.
static SHOWN: Mutex<Option<HashMap<(String, usize), Image>>> = Mutex::new(None);

/// Lets the pictures go, when nobody looks at them.
pub fn forget() {
    SHOWN
        .lock()
        .expect("nothing panics while holding it")
        .take();
}

fn known(key: &(String, usize)) -> Option<Image> {
    let shown = SHOWN.lock().expect("nothing panics while holding it");
    shown.as_ref()?.get(key).cloned()
}

/// Reads every picture of a page, several at a time, so that drawing it waits for none. Those
/// that only the page before had are let go.
pub fn read(items: &[Item], scale: f64) {
    let own = items.iter().filter_map(|item| match &item.shape {
        Shape::Picture(picture) => key(rect(&item.at), picture, scale),
        _ => None,
    });
    let own: HashSet<_> = own.collect();
    let wanted: Vec<_> = {
        let mut shown = SHOWN.lock().expect("nothing panics while holding it");
        let shown = shown.get_or_insert_default();
        shown.retain(|key, _| own.contains(key));
        own.into_iter()
            .filter(|key| !shown.contains_key(key))
            .collect()
    };
    if wanted.is_empty() {
        return;
    }
    apple::load(apple::IMAGE_IO);
    let home = store::home();
    let each = wanted.len().div_ceil(4);
    let came: Vec<_> = thread::scope(|scope| {
        let parts = wanted.chunks(each).map(|part| {
            let home = &home;
            scope.spawn(move || {
                let one = |key: &(String, usize)| {
                    let image = decode(&pictures::file(home, &key.0), key.1)?;
                    Some((key.clone(), image))
                };
                part.iter().filter_map(one).collect::<Vec<_>>()
            })
        });
        let parts: Vec<_> = parts.collect();
        let done = parts.into_iter();
        done.flat_map(|part| part.join().unwrap_or_default())
            .collect()
    });
    let mut shown = SHOWN.lock().expect("nothing panics while holding it");
    shown.get_or_insert_default().extend(came);
}

/// What a picture is kept under. Its size is that of its longer side.
fn key(at: NSRect, picture: &Picture, scale: f64) -> Option<(String, usize)> {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a picture is smaller than the screen"
    )]
    let size = (at.size.width.max(at.size.height) * scale).ceil() as usize;
    Some((picture.link.clone()?, size))
}

fn decode(file: &std::path::Path, size: usize) -> Option<Image> {
    if !file.is_file() {
        return None;
    }
    let place = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
    let yes = NSNumber::new_bool(true);
    let size = NSNumber::new_usize(size);
    // SAFETY: each function is given what Apple documents; both return nothing for a file that
    // is no picture.
    unsafe {
        let source: Retained<AnyObject> =
            Retained::from_raw(apple::CGImageSourceCreateWithURL(&place, null()))?;
        let keys = [
            name(c"kCGImageSourceCreateThumbnailFromImageAlways"),
            name(c"kCGImageSourceShouldCacheImmediately"),
            name(c"kCGImageSourceThumbnailMaxPixelSize"),
        ];
        let wanted = NSDictionary::from_slices(&keys, &[&*yes, &*yes, &*size]);
        let image: Retained<CGImage> = Retained::from_raw(
            apple::CGImageSourceCreateThumbnailAtIndex(&source, 0, &wanted),
        )?;
        #[expect(clippy::cast_precision_loss, reason = "a picture is small")]
        let (wide, tall) = (
            apple::CGImageGetWidth(&image) as f64,
            apple::CGImageGetHeight(&image) as f64,
        );
        // macOS would make a copy of an image to show it, and keep both.
        (wide > 0.0 && tall > 0.0).then(|| {
            let size = NSSize::new(wide, tall);
            let whole = NSRect::new(NSPoint::ZERO, size);
            let picture = surface(size, 1.0, |context| {
                apple::CGContextDrawImage(context, whole, &image);
            });
            Image(picture, wide / tall)
        })
    }
}

/// Where in its place a picture is, which has the form its cover has.
pub fn place(at: NSRect, picture: &Picture) -> NSRect {
    let shown = SHOWN.lock().expect("nothing panics while holding it");
    let own = |(key, image): (&(String, usize), &Image)| {
        (Some(&key.0) == picture.link.as_ref()).then_some(image.1)
    };
    let form = shown.as_ref().and_then(|shown| shown.iter().find_map(own));
    fit(at, picture.kind, form)
}

fn fit(at: NSRect, kind: Kind, form: Option<f64>) -> NSRect {
    let Some(form) = form.filter(|_| kind != Kind::Video) else {
        return at;
    };
    let w = at.size.width.min(at.size.height * form);
    let h = (w / form).round();
    // One on the shelf stands on it, and one on a page hangs from its line.
    let y = match kind {
        Kind::Standing { .. } => at.origin.y + at.size.height - h,
        _ => at.origin.y,
    };
    let x = match kind {
        Kind::Standing { .. } => at.origin.x + ((at.size.width - w) / 2.0).round(),
        _ => at.origin.x,
    };
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

/// The layers of a picture. The words of one that is drawn go to `texts`.
pub fn layers(
    at: NSRect,
    picture: &Picture,
    colours: &Colours,
    scale: f64,
    texts: &mut Vec<Words>,
) -> Vec<Retained<CALayer>> {
    let video = picture.kind == Kind::Video;
    let radius = if video { 6.0 } else { 3.0 };
    let image = key(at, picture, scale).and_then(|key| known(&key));
    let at = fit(at, picture.kind, image.as_ref().map(|image| image.1));
    let mut layers = match image {
        Some(Image(image, form)) => {
            let layer = flat(at, colours.rest, radius);
            layer.setMasksToBounds(true);
            layer.setContentsScale(scale);
            if video {
                // Fills its place; what is over is left out at both ends.
                let own = at.size.width / at.size.height;
                let (w, h) = if form > own {
                    (own / form, 1.0)
                } else {
                    (1.0, form / own)
                };
                let corner = NSPoint::new((1.0 - w) / 2.0, (1.0 - h) / 2.0);
                layer.setContentsRect(NSRect::new(corner, NSSize::new(w, h)));
            }
            // SAFETY: a surface is one of the things a layer can show.
            unsafe { layer.setContents(Some(&image)) };
            vec![layer, outline(at, colours.line, 1.0, radius)]
        }
        None => drawn(at, picture, radius, texts),
    };
    if let Kind::Standing { ribbon: true } = picture.kind {
        layers.insert(0, ribbon(at, colours.now));
    }
    layers
}

/// The mark in the book that is being read. It looks out at the top, so that it hides nothing of
/// the cover.
fn ribbon(at: NSRect, hex: u32) -> Retained<CALayer> {
    let w = (at.size.width * 0.1).round();
    let (x, y) = (
        at.origin.x + at.size.width - w - (at.size.width * 0.1).round(),
        at.origin.y + 4.0,
    );
    let top = at.origin.y - 14.0;
    let mut path = Path::new();
    path.lines(&[
        NSPoint::new(x, y),
        NSPoint::new(x, top),
        NSPoint::new(x + w / 2.0, top + 5.0),
        NSPoint::new(x + w, top),
        NSPoint::new(x + w, y),
    ]);
    path.layer(Some(hex), None).into_super()
}

// ---- Drawn -------------------------------------------------------------------

/// Cloth, and the ink on it.
const CLOTHS: [(u32, u32); 6] = [
    (0x0e2f4a, 0x9bdcfa),
    (0x8f5a34, 0xffd9a6),
    (0x1d2f45, 0x6cc4ea),
    (0x5a3216, 0xf0b47a),
    (0x1f6a97, 0xe6f6ff),
    (0x3b2c22, 0xdcae80),
];

fn drawn(
    at: NSRect,
    picture: &Picture,
    radius: f64,
    texts: &mut Vec<Words>,
) -> Vec<Retained<CALayer>> {
    let chance = sum(picture.title.as_bytes());
    let pick = |from: u64, count: usize| usize::try_from(from % count as u64).unwrap_or(0);
    let (cloth, ink) = if picture.kind == Kind::Video {
        (0x131c2a, 0x6cc4ea)
    } else {
        CLOTHS[pick(chance, CLOTHS.len())]
    };
    let (x, y, w, h) = (at.origin.x, at.origin.y, at.size.width, at.size.height);
    let named = picture.kind != Kind::Video && w >= 90.0;
    // The figure has the lower part of a cover to itself, and all of anything small.
    let side = if named { w * 0.56 } else { w.min(h) * 0.6 };
    let corner = NSPoint::new(
        x + (w - side) / 2.0,
        if named {
            y + h - side - h * 0.13
        } else {
            y + (h - side) / 2.0
        },
    );
    let line = (w.min(h) / 70.0).clamp(1.0, 2.0);
    let figure = figure(pick(chance >> 20, 6), corner, side);
    let mut room = true;
    if named {
        let pad = (w * 0.1).round();
        let wide = w - 2.0 * pad;
        // As large as its longest word and the figure under it allow.
        let sizes = if w >= 130.0 { 18 } else { 15 };
        let free = corner.y - y - 1.6 * pad;
        let fits = |font: &Font| {
            let mut words = picture.title.split([' ', '-']);
            words.all(|word| measure(word, *font, 10_000.0).0 <= wide)
                && measure(&picture.title, *font, wide).1 <= free
        };
        let font = (10..=sizes).rev().map(Font::Serif).find(fits);
        room = font.is_some();
        let font = font.unwrap_or(Font::Serif(10));
        let title = NSPoint::new(x + pad, y + pad);
        texts.push(Words::wrapped(
            &picture.title,
            font,
            0xf4efe6,
            title,
            wide,
            5,
        ));
        if h >= 190.0 {
            let foot = NSPoint::new(x + pad, y + h - 22.0);
            texts.push(Words::wrapped(
                &picture.author,
                Font::Small,
                ink,
                foot,
                w - 2.0 * pad,
                1,
            ));
        }
    }
    // Its edge shows on a tile of the same colour.
    let edge = mix(cloth, ink, 0.3);
    let mut layers = vec![flat(at, cloth, radius), outline(at, edge, 1.0, radius)];
    if room {
        layers.push(figure.layer(None, Some((ink, line))).into_super());
    }
    layers
}

/// A colour so much of the way from one to another.
fn mix(from: u32, to: u32, part: f64) -> u32 {
    #![expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "between two bytes"
    )]
    [16, 8, 0].iter().fold(0, |sum, shift| {
        let own = |hex: u32| f64::from(hex >> shift & 0xff);
        let mixed = own(from) + (own(to) - own(from)) * part;
        sum | (mixed.round() as u32) << shift
    })
}

/// One of six figures in a square.
fn figure(which: usize, corner: NSPoint, side: f64) -> Path {
    let at = |x: f64, y: f64| NSPoint::new(corner.x + x * side, corner.y + y * side);
    let mut path = Path::new();
    match which {
        // A plane with a vector in it.
        0 => {
            path.lines(&[at(0.0, 0.8), at(1.0, 0.8)]);
            path.lines(&[at(0.2, 0.0), at(0.2, 1.0)]);
            path.lines(&[at(0.2, 0.8), at(0.85, 0.2)]);
            path.lines(&[at(0.66, 0.24), at(0.85, 0.2), at(0.8, 0.39)]);
        }
        // A curve and its tangent.
        1 => {
            path.lines(&[at(0.0, 1.0), at(1.0, 1.0)]);
            path.curve(at(0.0, 0.9), at(0.4, 0.9), at(0.55, 0.1), at(1.0, 0.05));
            path.lines(&[at(0.15, 0.95), at(0.85, 0.03)]);
        }
        // Two sets that share something.
        2 => {
            let round = NSSize::new(side * 0.64, side * 0.64);
            for x in [0.0, 0.36] {
                path.block(NSRect::new(at(x, 0.18), round), side * 0.32);
            }
        }
        // A star in one line.
        3 => {
            let points = (0..=5).map(|step| {
                let turn = f64::from(step) * 0.8 * std::f64::consts::PI;
                at(0.5 + 0.5 * turn.sin(), 0.5 - 0.5 * turn.cos())
            });
            path.lines(&points.collect::<Vec<_>>());
        }
        // A tree with two branches at each fork.
        4 => {
            path.lines(&[at(0.5, 0.05), at(0.22, 0.5), at(0.06, 0.95)]);
            path.lines(&[at(0.22, 0.5), at(0.38, 0.95)]);
            path.lines(&[at(0.5, 0.05), at(0.78, 0.5), at(0.62, 0.95)]);
            path.lines(&[at(0.78, 0.5), at(0.94, 0.95)]);
        }
        // Waves, each lower than the one before.
        _ => {
            for (y, tall) in [(0.2, 0.32), (0.5, 0.22), (0.8, 0.12)] {
                path.curve(
                    at(0.0, y),
                    at(0.17, y - tall),
                    at(0.33, y - tall),
                    at(0.5, y),
                );
                path.curve(
                    at(0.5, y),
                    at(0.67, y + tall),
                    at(0.83, y + tall),
                    at(1.0, y),
                );
            }
        }
    }
    path
}
