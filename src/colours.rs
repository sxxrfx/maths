//! The colours of the page, by day and by night.

use crate::page::Ground;

/// What a ground and everything on it look like.
pub struct Colours {
    pub back: u32,
    pub ink: u32,
    pub soft: u32,
    pub line: u32,
    /// Words that do something.
    pub link: u32,
    pub main: u32,
    pub on_main: u32,
    /// Shapes that count: what is done, the best week. Too light for small letters.
    pub accent: u32,
    /// Shapes that do not yet.
    pub rest: u32,
    pub hover: u32,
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
pub const HEAT: [u32; 5] = [0xf4e3cc, 0xffc98a, 0xfb923c, 0xdc4a0b, 0x7c2408];

pub fn colours(on: Ground, dark: bool) -> &'static Colours {
    match on {
        Ground::Paper if dark => &NIGHT,
        Ground::Paper => &DAY,
        Ground::Mint => &MINT,
        Ground::Cream => &CREAM,
        Ground::Lilac => &LILAC,
    }
}
