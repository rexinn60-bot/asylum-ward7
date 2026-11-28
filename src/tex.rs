//! Procedural textures and sprites; no art assets, everything is generated at boot.
use crate::palette::*;

pub const TW: usize = 32;
pub const TRANSP: u8 = 255;

pub const TEX_BRICK: usize = 0;
pub const TEX_TILE: usize = 1;
pub const TEX_IRON: usize = 2;
pub const TEX_PAD: usize = 3;
pub const TEX_DOOR: usize = 4;
pub const TEX_GRILLE: usize = 5;
pub const TEX_BLOOD: usize = 6;
pub const TEX_CONC: usize = 7;
pub const TEX_MOSS: usize = 8;
pub const TEX_WOOD: usize = 9;
pub const TEX_GATE: usize = 10;
pub const TEX_GRAFFITI: usize = 11;
pub const TEX_COUNT: usize = 12;

#[inline]
pub fn hash(x: u32, y: u32, s: u32) -> u32 {
    let mut h = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263))
        .wrapping_add(s.wrapping_mul(2_147_483_647));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

/// Bloody handprint, used on the blood wall and graffiti wall
#[inline]
fn palm(x: u32, y: u32) -> bool {
    // palm
    let dx = x as i32 - 15;
    let dy = y as i32 - 16;
    if dx * dx * 2 + dy * dy * 3 < 34 {
        return true;
    }
    // four fingers
    let fingers = [
        (10i32, 3i32, 11i32),
        (14, 2, 10),
        (18, 3, 11),
        (22, 5, 12),
    ];
    for &(fx, top, bot) in fingers.iter() {
        if (x as i32 - fx).abs() <= 1 && (y as i32) >= top && (y as i32) <= bot {
            return true;
        }
    }
    // thumb
    if (x as i32 - 24).abs() <= 1 && (y as i32) >= 12 && (y as i32) <= 17 {
        return true;
    }
    false
}

// ---------- wall textures ----------

fn tex_brick(x: u32, y: u32) -> u8 {
    const BW: u32 = 16;
    const BH: u32 = 8;
    let row = y / BH;
    let off = if row & 1 == 0 { 0 } else { BW / 2 };
    let lx = (x + off) % BW;
    let ly = y % BH;
    if ly == 0 || lx == 0 {
        return if hash(x, y, 3) % 7 == 0 { C_TILE2 } else { C_CONC2 };
    }
    let id = hash((x + off) / BW, row, 5) % 100;
    let mut c = if id < 9 {
        C_DBLOOD
    } else if id < 30 {
        C_RUST
    } else if id < 58 {
        C_BROWN
    } else {
        C_TILE2
    };
    match hash(x, y, 7) % 13 {
        0 => c = C_CONC2,
        1 => c = C_DARK1,
        _ => {}
    }
    if hash(x, 0, 9) % 7 == 0 && y > 8 + hash(x, 1, 11) % 14 {
        c = C_DBLOOD;
    }
    if y > 28 {
        c = if c == C_TILE2 { C_CONC2 } else { C_BROWN };
    }
    c
}

fn tex_tile(x: u32, y: u32) -> u8 {
    if x % 8 == 0 || y % 8 == 0 {
        return if hash(x, y, 3) % 5 == 0 { C_TILE2 } else { C_CONC2 };
    }
    let mut c = C_TILE;
    if hash(x / 8, y / 8, 5) % 4 == 0 {
        c = C_BONE;
    }
    if hash(x, y, 7) % 9 == 0 {
        c = C_TILE2;
    }
    if hash(x, y, 11) % 37 == 0 {
        c = C_CONC2;
    }
    if y > 22 && hash(x, y, 13) % 3 == 0 {
        c = C_TILE2;
    }
    if hash(x, 1, 17) % 9 == 0 && y > 6 + hash(x, 2, 19) % 20 {
        c = C_CONC2;
    }
    c
}

fn tex_iron(x: u32, y: u32) -> u8 {
    let px = x % 16;
    if px == 0 || px == 15 {
        return C_CONC2;
    }
    if (px == 3 || px == 12) && (y % 16 == 3 || y % 16 == 12) {
        return if hash(x, y, 9) % 2 == 0 { C_GRAY2 } else { C_CONC2 };
    }
    let mut c = C_STEEL;
    if hash(x, y, 5) % 7 == 0 {
        c = C_CONC;
    }
    if hash(x, 0, 11) % 5 == 0 && y > 4 {
        c = C_RUST;
    }
    if hash(x, y, 13) % 11 == 0 {
        c = C_BROWN;
    }
    if y > 26 {
        c = C_CONC2;
    }
    c
}

fn tex_pad(x: u32, y: u32) -> u8 {
    let cx = x % 8;
    let cy = y % 8;
    if cx == 0 || cy == 0 {
        return C_CLOTH2;
    }
    let d = (cx + cy) % 8;
    let mut c = if d < 3 { C_CLOTH } else { C_CLOTH2 };
    if d == 3 {
        c = C_GRAY2;
    }
    if hash(x, y, 7) % 21 == 0 {
        c = C_DBLOOD;
    }
    if y < 4 {
        c = C_CLOTH2;
    }
    c
}

fn tex_door(x: u32, y: u32) -> u8 {
    if x < 2 || x > 29 || y < 2 {
        return C_CONC2;
    }
    let mut c = C_STEEL;
    if x >= 4 && x <= 27 && y >= 4 && y <= 26 {
        c = C_STEEL;
        if hash(x, y, 3) % 9 == 0 {
            c = C_CONC;
        }
        if x == 4 || x == 27 || y == 4 || y == 26 {
            c = C_CONC2;
        }
    }
    if x >= 8 && x <= 12 && y >= 7 && y <= 12 {
        c = C_INK;
    }
    if x >= 20 && x <= 22 && y >= 15 && y <= 21 {
        c = C_GRAY2;
    }
    if y >= 24 && y <= 26 && (x + y) % 8 < 3 {
        c = C_YEL;
    }
    if hash(x, y, 7) % 23 == 0 {
        c = C_BROWN;
    }
    if y > 26 && hash(x, y, 11) % 3 == 0 {
        c = C_DBLOOD;
    }
    c
}

fn tex_grille(x: u32, y: u32) -> u8 {
    let mut c = C_INK;
    if x % 6 < 2 {
        c = C_STEEL;
        if x % 6 == 0 {
            c = C_GRAY2;
        }
    }
    if y >= 13 && y <= 15 {
        c = C_STEEL;
        if x % 6 == 0 {
            c = C_GRAY2;
        }
    }
    if x % 6 >= 3 && y < 10 && hash(x, y, 5) % 6 == 0 {
        c = C_HAZE;
    }
    c
}

fn tex_blood(x: u32, y: u32) -> u8 {
    let mut c = tex_tile(x, y);
    let n = hash(x, y, 23) % 100;
    if n < 5 {
        c = C_DBLOOD;
    } else if n < 15 {
        c = C_BLOOD;
    }
    if hash(x, 3, 29) % 6 == 0 && y > 10 {
        c = C_DBLOOD;
    }
    if palm(x, y) {
        c = C_BLOOD;
    }
    c
}

fn tex_conc(x: u32, y: u32) -> u8 {
    let mut c = C_CONC;
    if hash(x, y, 3) % 5 == 0 {
        c = C_CONC2;
    }
    if hash(x, y, 5) % 17 == 0 {
        c = C_GRAY;
    }
    let k = hash(y, 0, 7) % 11;
    let cx = ((y * 2 + k) % 32) as i32;
    if (x as i32 - cx).abs() < 1 && hash(x, y, 9) % 5 == 0 {
        c = C_CONC2;
    }
    if y > 24 {
        c = C_CONC2;
    }
    c
}

fn tex_moss(x: u32, y: u32) -> u8 {
    let mut c = tex_brick(x, y);
    if y > 18 && hash(x, y, 31) % 3 == 0 {
        c = C_MOLD;
    }
    if hash(x, y, 33) % 29 == 0 {
        c = C_GREEN;
    }
    c
}

fn tex_wood(x: u32, y: u32) -> u8 {
    let px = x % 8;
    if px == 0 || px == 7 {
        return C_WOOD2;
    }
    let mut c = C_WOOD;
    if hash(x, y / 3, 11) % 7 == 0 {
        c = C_WOOD2;
    }
    if hairline(x, y) {
        c = C_WOOD2;
    }
    c
}

#[inline]
fn hairline(x: u32, y: u32) -> bool {
    // Wood grain: thin lines that bend slightly along y
    let xx = x as i32 + ((y as i32) / 5 % 3) - 1;
    xx >= 1 && xx <= 30 && (xx % 5 == 0) && hash(y, 1, 17) % 4 != 0
}

fn tex_gate(x: u32, y: u32) -> u8 {
    let mut c = C_INK;
    if x % 6 < 3 {
        c = C_STEEL;
        if x % 6 == 0 {
            c = C_GRAY2;
        }
    }
    if (y >= 2 && y <= 4) || (y >= 27 && y <= 29) {
        c = C_CONC2;
        if (x + y) % 8 < 4 {
            c = C_YEL;
        }
    }
    if hash(x, y, 13) % 17 == 0 {
        c = C_RUST;
    }
    c
}

fn tex_graffiti(x: u32, y: u32) -> u8 {
    let mut c = tex_conc(x, y);
    if hash(x, y, 41) % 100 < 5 {
        c = C_TILE2;
    }
    if palm(x, y) {
        c = C_DBLOOD;
    }
    if ((x as i32 * 3 + (hash(y, 2, 43) % 5) as i32) % 17) < 2 && y > 8 && y < 24 {
        c = C_REDD;
    }
    c
}

pub struct Textures {
    pub d: [[u8; TW * TW]; TEX_COUNT],
}

impl Textures {
    pub fn build() -> Self {
        let mut t = Textures {
            d: [[0u8; TW * TW]; TEX_COUNT],
        };
        for y in 0..TW {
            for x in 0..TW {
                let (x, y) = (x as u32, y as u32);
                t.d[TEX_BRICK][(y as usize) * TW + x as usize] = tex_brick(x, y);
                t.d[TEX_TILE][(y as usize) * TW + x as usize] = tex_tile(x, y);
                t.d[TEX_IRON][(y as usize) * TW + x as usize] = tex_iron(x, y);
                t.d[TEX_PAD][(y as usize) * TW + x as usize] = tex_pad(x, y);
                t.d[TEX_DOOR][(y as usize) * TW + x as usize] = tex_door(x, y);
                t.d[TEX_GRILLE][(y as usize) * TW + x as usize] = tex_grille(x, y);
                t.d[TEX_BLOOD][(y as usize) * TW + x as usize] = tex_blood(x, y);
                t.d[TEX_CONC][(y as usize) * TW + x as usize] = tex_conc(x, y);
                t.d[TEX_MOSS][(y as usize) * TW + x as usize] = tex_moss(x, y);
                t.d[TEX_WOOD][(y as usize) * TW + x as usize] = tex_wood(x, y);
                t.d[TEX_GATE][(y as usize) * TW + x as usize] = tex_gate(x, y);
                t.d[TEX_GRAFFITI][(y as usize) * TW + x as usize] = tex_graffiti(x, y);
            }
        }
        t
    }

    #[inline]
    pub fn at(&self, tex: usize, tx: usize, ty: usize) -> u8 {
        self.d[tex][(ty & 31) * TW + (tx & 31)]
    }

    /// Hot path: no bounds checks, the caller guarantees tex/tx/ty are valid
    #[inline(always)]
    pub unsafe fn at_u(&self, tex: usize, tx: usize, ty: usize) -> u8 {
        *self
            .d
            .get_unchecked(tex)
            .get_unchecked((ty & 31) * TW + (tx & 31))
    }
}

// ---------- sprites ----------

pub const SPR_W: usize = 32;
pub const SPR_H: usize = 48;
pub const IT_W: usize = 16;
pub const IT_H: usize = 16;

pub struct Sprites {
    /// Patient / stalker
    pub patient: [u8; SPR_W * SPR_H],
    /// Fuse
    pub fuse: [u8; IT_W * IT_H],
    /// Keycard
    pub key: [u8; IT_W * IT_H],
    /// Battery
    pub batt: [u8; IT_W * IT_H],
}

#[inline]
fn put(s: &mut [u8], w: usize, x: i32, y: i32, c: u8) {
    if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < s.len() / w {
        s[(y as usize) * w + x as usize] = c;
    }
}

fn ellipse(s: &mut [u8], w: usize, cx: i32, cy: i32, rx: i32, ry: i32, c: u8) {
    for y in (cy - ry)..=(cy + ry) {
        for x in (cx - rx)..=(cx + rx) {
            let dx = (x - cx) as i64 * (x - cx) as i64 * ry as i64 * ry as i64;
            let dy = (y - cy) as i64 * (y - cy) as i64 * rx as i64 * rx as i64;
            if dx + dy <= (rx * ry) as i64 * (rx * ry) as i64 / 1 {
                put(s, w, x, y, c);
            }
        }
    }
}

fn rect(s: &mut [u8], w: usize, x0: i32, y0: i32, x1: i32, y1: i32, c: u8) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            put(s, w, x, y, c);
        }
    }
}

impl Sprites {
    pub fn build() -> Self {
        let mut s = Sprites {
            patient: [TRANSP; SPR_W * SPR_H],
            fuse: [TRANSP; IT_W * IT_H],
            key: [TRANSP; IT_W * IT_H],
            batt: [TRANSP; IT_W * IT_H],
        };
        build_patient(&mut s.patient);
        build_items(&mut s.fuse, &mut s.key, &mut s.batt);
        s
    }
}

fn build_patient(s: &mut [u8; SPR_W * SPR_H]) {
    let w = SPR_W;

    // ---- gown, loose around the legs ----
    for y in 19..=47 {
        let half = 5 + (y - 19) * 7 / 28; // 5 -> 12
        let cx = 16;
        for x in (cx - half)..=(cx + half) {
            let mut c = C_CLOTH;
            // cloth folds
            if (x + y) % 9 < 2 {
                c = C_CLOTH2;
            }
            if x < cx - half + 2 {
                c = C_CLOTH2;
            }
            // blood stains
            if hash(x as u32, y as u32, 61) % 26 == 0 {
                c = C_DBLOOD;
            }
            if y > 40 && hash(x as u32, y as u32, 63) % 9 == 0 {
                c = C_BLOOD;
            }
            put(s, w, x, y, c);
        }
    }
    // legs and feet
    rect(s, w, 11, 44, 15, 47, C_CLOTH2);
    rect(s, w, 17, 44, 21, 47, C_CLOTH2);

    // ---- arms, hanging long at the sides ----
    for y in 21..=43 {
        rect(s, w, 5, y, 8, y, if y % 4 == 0 { C_CLOTH2 } else { C_CLOTH });
        rect(s, w, 24, y, 27, y, if y % 4 == 0 { C_CLOTH2 } else { C_CLOTH });
    }
    // bare forearms and hands
    rect(s, w, 5, 36, 8, 45, C_SKIN2);
    rect(s, w, 24, 36, 27, 45, C_SKIN2);
    for i in 0..3 {
        put(s, w, 5 + i * 2, 45, C_SKIN);
        put(s, w, 6 + i * 2, 46, C_SKIN);
        put(s, w, 24 + i * 2, 45, C_SKIN);
        put(s, w, 25 + i * 2, 46, C_SKIN);
    }

    // ---- neck and skull ----
    rect(s, w, 14, 16, 18, 20, C_SKIN2);
    ellipse(s, w, 16, 10, 6, 7, C_SKIN);
    ellipse(s, w, 15, 10, 6, 7, C_SKIN2);
    // patchy hair on top of the head
    for x in 10..=21 {
        if hash(x as u32, 1, 71) % 3 == 0 {
            put(s, w, x, 4, C_INK);
        }
        if hash(x as u32, 2, 73) % 4 == 0 {
            put(s, w, x, 5, C_DARK1);
        }
    }
    // cheekbone shadow
    put(s, w, 11, 13, C_SKIN2);
    put(s, w, 21, 13, C_SKIN2);

    // ---- eye sockets: deep black with a red glint ----
    ellipse(s, w, 12, 10, 2, 3, C_BLACK);
    ellipse(s, w, 20, 10, 2, 3, C_BLACK);
    put(s, w, 12, 10, C_EYE);
    put(s, w, 20, 10, C_EYE);
    put(s, w, 12, 9, C_BLOOD);
    put(s, w, 20, 9, C_BLOOD);

    // ---- nose and mouth: a grin split ear to ear ----
    put(s, w, 16, 12, C_SKIN2);
    put(s, w, 16, 13, C_SKIN2);
    for x in 10..=22 {
        let yy = 16 + ((x as i32 - 16).abs() / 6);
        put(s, w, x, yy, C_BLACK);
        put(s, w, x, yy + 1, C_INK);
    }
    // teeth
    for x in [11, 14, 17, 20] {
        put(s, w, x, 16, C_TEETH);
    }
    // blood at the corners of the mouth
    put(s, w, 10, 17, C_DBLOOD);
    put(s, w, 10, 18, C_BLOOD);
    put(s, w, 22, 17, C_DBLOOD);

    // ---- darken the outline so it reads at low resolution ----
    for y in 3..48 {
        for x in 0..SPR_W {
            if s[y * SPR_W + x] != TRANSP {
                let edge = s.get(y * SPR_W + x + 1).copied().unwrap_or(TRANSP) == TRANSP
                    || s[y * SPR_W + x - if x > 0 { 1 } else { 0 }] == TRANSP;
                if edge && hash(x as u32, y as u32, 77) % 4 == 0 {
                    s[y * SPR_W + x] = C_INK;
                }
            }
        }
    }
}

fn build_items(fuse: &mut [u8; 256], key: &mut [u8; 256], batt: &mut [u8; 256]) {
    // fuse: small yellow body with red leads
    rect(fuse, 16, 3, 5, 12, 12, C_YEL);
    rect(fuse, 16, 3, 5, 12, 6, C_ORANGE);
    rect(fuse, 16, 4, 7, 11, 8, C_INK);
    put(fuse, 16, 4, 10, C_WHITE);
    put(fuse, 16, 11, 10, C_WHITE);
    for i in 0..5 {
        put(fuse, 16, 2 + i, 4 - i / 2, C_BLOOD);
        put(fuse, 16, 13 + i, 4 - i / 2, C_BLOOD);
    }
    // Keycard
    rect(key, 16, 2, 5, 13, 11, C_BONE);
    rect(key, 16, 2, 6, 13, 7, C_GRAY2);
    rect(key, 16, 3, 9, 8, 10, C_TILE2);
    put(key, 16, 11, 9, C_EYE);
    put(key, 16, 12, 9, C_EYE);
    // battery
    rect(batt, 16, 5, 3, 10, 13, C_GREEN);
    rect(batt, 16, 5, 3, 10, 5, C_YEL);
    rect(batt, 16, 6, 1, 9, 2, C_GRAY2);
    rect(batt, 16, 5, 12, 10, 13, C_MOLD);
    put(batt, 16, 7, 7, C_PGREEN);
    put(batt, 16, 8, 9, C_PGREEN);
}
