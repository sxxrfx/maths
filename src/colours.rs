//! The colours of the page, by day and by night.
//!
//! Each one says something. Blue is a course, a way to somewhere and what is done. Brown is a
//! book. Yellow is what matters now, and nothing else. `docs/PAGES.md` has the rest.

use crate::page::Ground;

/// What a ground and everything on it look like.
pub struct Colours {
    pub back: u32,
    pub ink: u32,
    pub soft: u32,
    pub line: u32,
    /// Words that lead somewhere.
    pub link: u32,
    /// The one button that matters most.
    pub main: u32,
    pub on_main: u32,
    /// Shapes that count: what is done, the best week. Too light for small letters.
    pub accent: u32,
    /// Shapes that do not yet.
    pub rest: u32,
    /// What to do now, as a shape.
    pub now: u32,
    pub hover: u32,
}

const YELLOW: u32 = 0xffd84a;
const ON_YELLOW: u32 = 0x171200;

const DAY: Colours = Colours {
    back: 0xf6f3ec,
    ink: 0x0d1117,
    soft: 0x565d6b,
    line: 0xd9d3c5,
    link: 0x0e6796,
    main: 0xffd02e,
    on_main: ON_YELLOW,
    accent: 0x2f88ba,
    rest: 0xc5bfb0,
    now: 0xe3a800,
    hover: 0xeae5d9,
};
const NIGHT: Colours = Colours {
    back: 0x090b0f,
    ink: 0xf4efe6,
    soft: 0xa2a8b5,
    line: 0x272e3c,
    link: 0x62bee6,
    main: YELLOW,
    on_main: ON_YELLOW,
    accent: 0x2f88ba,
    rest: 0x3a4357,
    now: YELLOW,
    hover: 0x1c2230,
};
const DAY_PANEL: Colours = Colours {
    back: 0xffffff,
    hover: 0xf1ede3,
    ..DAY
};
const NIGHT_PANEL: Colours = Colours {
    back: 0x131720,
    line: 0x2f3748,
    hover: 0x1f2635,
    ..NIGHT
};
// The strong tiles are the same by day and by night.
const BLUE: Colours = Colours {
    back: 0x12476b,
    ink: 0xf4efe6,
    soft: 0xb9d1e1,
    line: 0x4a7ea3,
    link: 0x9bdcfa,
    main: YELLOW,
    on_main: ON_YELLOW,
    accent: 0x6cc4ea,
    rest: 0x2d658c,
    now: YELLOW,
    hover: 0x1b5a86,
};
const BROWN: Colours = Colours {
    back: 0x77492a,
    ink: 0xfff3e2,
    soft: 0xf2dcc4,
    line: 0xa9774f,
    link: 0xffd9a6,
    main: YELLOW,
    on_main: ON_YELLOW,
    accent: 0xffd9a6,
    rest: 0x9a6a45,
    now: YELLOW,
    hover: 0x875534,
};
const NOW: Colours = Colours {
    back: YELLOW,
    ink: ON_YELLOW,
    soft: 0x4d4210,
    line: 0xc9a520,
    link: ON_YELLOW,
    main: ON_YELLOW,
    on_main: YELLOW,
    accent: ON_YELLOW,
    rest: 0xc9a520,
    now: ON_YELLOW,
    hover: 0xffe27a,
};

/// Days with nothing, and with more and more.
pub fn heat(dark: bool) -> [u32; 5] {
    if dark {
        [0x1a202d, 0x174a6b, 0x1f6a97, 0x2f88ba, 0x7fd0f2]
    } else {
        [0xe7e1d4, 0xb9daea, 0x7cbcdb, 0x3e96c2, 0x12476b]
    }
}

/// The wood that the books stand on.
pub fn shelf(dark: bool) -> u32 {
    if dark { 0xc08a5a } else { 0x8a5328 }
}

pub fn colours(on: Ground, dark: bool) -> &'static Colours {
    match (on, dark) {
        (Ground::Paper, true) => &NIGHT,
        (Ground::Paper, false) => &DAY,
        (Ground::Panel, true) => &NIGHT_PANEL,
        (Ground::Panel, false) => &DAY_PANEL,
        (Ground::Blue, _) => &BLUE,
        (Ground::Brown, _) => &BROWN,
        (Ground::Yellow, _) => &NOW,
    }
}
