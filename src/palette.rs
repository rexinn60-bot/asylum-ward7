//! Palette: 32 base colours * 8 light levels = 256 entries (GBA mode 4, 8bpp).
//! Index = light level (0..7) << 5 | colour (0..31).

// ---- base colours (5-bit components) ----
pub const C_BLACK: u8 = 0;
pub const C_INK: u8 = 1;
pub const C_DARK1: u8 = 2;
pub const C_GRAY: u8 = 3;
pub const C_GRAY2: u8 = 4;
pub const C_BONE: u8 = 5;
pub const C_BROWN: u8 = 6;
pub const C_RUST: u8 = 7;
pub const C_BLOOD: u8 = 8;
pub const C_DBLOOD: u8 = 9;
pub const C_GREEN: u8 = 10;
pub const C_PGREEN: u8 = 11;
pub const C_TILE: u8 = 12;
pub const C_TILE2: u8 = 13;
pub const C_STEEL: u8 = 14;
pub const C_LAMP: u8 = 15;
pub const C_SKIN: u8 = 16;
pub const C_SKIN2: u8 = 17;
pub const C_CLOTH: u8 = 18;
pub const C_CLOTH2: u8 = 19;
pub const C_YEL: u8 = 20;
pub const C_ORANGE: u8 = 21;
pub const C_EYE: u8 = 22;
pub const C_TEETH: u8 = 23;
pub const C_MOLD: u8 = 24;
pub const C_WOOD: u8 = 25;
pub const C_WOOD2: u8 = 26;
pub const C_CONC: u8 = 27;
pub const C_CONC2: u8 = 28;
pub const C_HAZE: u8 = 29;
pub const C_REDD: u8 = 30;
pub const C_WHITE: u8 = 31;

pub const BASE: [(u8, u8, u8); 32] = [
    (0, 0, 0),     // 0 black
    (2, 3, 4),     // 1 ink
    (5, 7, 8),     // 2 dark
    (11, 13, 14),  // 3 gray
    (17, 20, 21),  // 4 gray2
    (24, 25, 22),  // 5 bone
    (18, 14, 11),  // 6 brown
    (23, 16, 11),  // 7 rust
    (26, 6, 6),    // 8 blood
    (15, 4, 5),    // 9 dark blood
    (8, 14, 10),   // 10 green
    (20, 25, 20),  // 11 pale green
    (26, 25, 20),  // 12 tile
    (18, 17, 14),  // 13 tile shadow
    (17, 19, 21),  // 14 steel
    (25, 29, 25),  // 15 lamp
    (24, 21, 19),  // 16 skin
    (16, 13, 12),  // 17 skin shadow
    (18, 19, 17),  // 18 cloth
    (12, 13, 12),  // 19 cloth shadow
    (26, 23, 10),  // 20 yellow
    (23, 13, 6),   // 21 orange
    (29, 3, 3),    // 22 eye red
    (26, 25, 21),  // 23 teeth
    (7, 11, 7),    // 24 mold
    (14, 10, 7),   // 25 wood
    (9, 7, 5),     // 26 wood dark
    (12, 12, 12),  // 27 concrete
    (7, 7, 8),     // 28 concrete dark
    (4, 5, 6),     // 29 haze
    (22, 5, 5),    // 30 dim red
    (31, 31, 29),  // 31 white
];

/// Colour at a given light level, as 5-bit components
#[inline]
pub fn entry(bank: u8, idx: u8) -> (u8, u8, u8) {
    let (r, g, b) = BASE[(idx & 31) as usize];
    let k = bank as u16 + 1; // 1..8
    let mut r = (r as u16 * k) / 8;
    let mut g = (g as u16 * k) / 8;
    let mut b = (b as u16 * k) / 8;
    // Shadows lean cold (teal) so it feels like an old CRT
    let tint = 8 - k;
    b = (b + tint * 3 / 8).min(31);
    g = (g + tint / 8).min(31);
    if r > 31 {
        r = 31;
    }
    (r as u8, g as u8, b as u8)
}

/// GBA BGR555
#[inline]
pub fn gba_color(bank: u8, idx: u8) -> u16 {
    let (r, g, b) = entry(bank, idx);
    (b as u16) << 10 | (g as u16) << 5 | r as u16
}

/// 8-bit RGB, used by the preview tool
#[inline]
pub fn rgb888(bank: u8, idx: u8) -> (u8, u8, u8) {
    let (r, g, b) = entry(bank, idx);
    (
        (r as u8) * 8 + 4,
        (g as u8) * 8 + 4,
        (b as u8) * 8 + 4,
    )
}

/// Decode an 8bpp index into RGB888, light bank included
#[inline]
pub fn decode(idx: u8) -> (u8, u8, u8) {
    rgb888(idx >> 5, idx & 31)
}
