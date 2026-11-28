//! The 48x48 asylum map, parsed from assets/map.txt.

use crate::tex::*;

pub const MW: usize = 48;
pub const MH: usize = 48;
pub const NV: usize = MW * MH;

/// Normal door, opened with A
pub const C_DOOR: u8 = 20;
/// Door that needs the keycard
pub const C_LOCKED: u8 = 21;
/// Exit gate, passable once the power is on
pub const C_GATE: u8 = 22;

pub const IT_FUSE1: u8 = 1;
pub const IT_FUSE2: u8 = 2;
pub const IT_FUSE3: u8 = 3;
pub const IT_KEY: u8 = 4;
pub const IT_BATT: u8 = 5;
pub const IT_SWITCH: u8 = 6;

#[derive(Clone, Copy)]
pub struct Item {
    pub kind: u8,
    pub x: i32,
    pub y: i32,
}

pub struct Map {
    pub cell: [u8; NV],
    pub floor: [u8; NV],
    pub light: [u8; NV],
    pub items: [Item; 8],
    pub item_n: usize,
    pub enemies: [(i32, i32); 4],
    pub enemy_n: usize,
    pub start: (i32, i32),
    pub switch_pos: (i32, i32),
    pub gate_pos: (i32, i32),
}

#[inline]
pub fn idx(cx: i32, cy: i32) -> usize {
    (cy as usize) * MW + cx as usize
}

impl Map {
    /// All-zero map, kept in .bss on the GBA
    pub fn zeroed() -> Self {
        Map {
            cell: [0; NV],
            floor: [0; NV],
            light: [0; NV],
            items: [Item { kind: 0, x: 0, y: 0 }; 8],
            item_n: 0,
            enemies: [(0, 0); 4],
            enemy_n: 0,
            start: (9, 11),
            switch_pos: (8, 43),
            gate_pos: (34, 46),
        }
    }

    pub fn build() -> Self {
        let mut m = Map {
            cell: [0; NV],
            floor: [0; NV],
            light: [0; NV],
            items: [Item { kind: 0, x: 0, y: 0 }; 8],
            item_n: 0,
            enemies: [(0, 0); 4],
            enemy_n: 0,
            start: (9, 11),
            switch_pos: (8, 43),
            gate_pos: (34, 46),
        };
        let mut lamps: [(i32, i32); 16] = [(0, 0); 16];
        let mut lamp_n = 0usize;

        let txt = include_str!("../assets/map.txt");
        let mut x = 0i32;
        let mut y = 0i32;
        for &b in txt.as_bytes() {
            if b == b'\n' {
                x = 0;
                y += 1;
                continue;
            }
            if b == b'\r' {
                continue;
            }
            if y >= MH as i32 || x >= MW as i32 {
                x += 1;
                continue;
            }
            let i = idx(x, y);
            let mut floor = 0u8;
            let mut cell = 0u8;
            match b {
                b'#' => cell = (TEX_BRICK + 1) as u8,
                b'=' => cell = (TEX_TILE + 1) as u8,
                b'%' => cell = (TEX_IRON + 1) as u8,
                b':' => cell = (TEX_PAD + 1) as u8,
                b'|' => cell = (TEX_GRILLE + 1) as u8,
                b'B' => cell = (TEX_BLOOD + 1) as u8,
                b'C' => cell = (TEX_CONC + 1) as u8,
                b'M' => cell = (TEX_MOSS + 1) as u8,
                b'A' => cell = (TEX_GRAFFITI + 1) as u8,
                b'W' => cell = (TEX_WOOD + 1) as u8,
                b'G' => cell = C_GATE,
                b'D' => cell = C_LOCKED,
                b'd' => cell = C_DOOR,
                b',' => floor = 1,
                b'_' => floor = 2,
                b'P' => m.start = (x, y),
                b'1' | b'2' | b'3' | b'K' | b'a' | b'b' | b'c' | b'X' => {
                    let kind = match b {
                        b'1' => IT_FUSE1,
                        b'2' => IT_FUSE2,
                        b'3' => IT_FUSE3,
                        b'K' => IT_KEY,
                        b'X' => {
                            m.switch_pos = (x, y);
                            IT_SWITCH
                        }
                        _ => IT_BATT,
                    };
                    if m.item_n < 8 {
                        m.items[m.item_n] = Item { kind, x, y };
                        m.item_n += 1;
                    }
                }
                b'E' => {
                    if m.enemy_n < 4 {
                        m.enemies[m.enemy_n] = (x, y);
                        m.enemy_n += 1;
                    }
                }
                b'o' => {
                    if lamp_n < 16 {
                        lamps[lamp_n] = (x, y);
                        lamp_n += 1;
                    }
                }
                _ => {}
            }
            m.cell[i] = cell;
            m.floor[i] = floor;
            x += 1;
        }

        // Emergency lights generate the ambient light
        for l in 0..lamp_n {
            let (lx, ly) = lamps[l];
            for dy in -6i32..=6 {
                for dx in -6i32..=6 {
                    let (cx, cy) = (lx + dx, ly + dy);
                    if cx < 0 || cy < 0 || cx >= MW as i32 || cy >= MH as i32 {
                        continue;
                    }
                    let d2 = (dx * dx + dy * dy) as i32;
                    if d2 > 36 {
                        continue;
                    }
                    let v = (243 - d2 * 6).max(0) as u8;
                    let i = idx(cx, cy);
                    if m.light[i] < v {
                        m.light[i] = v;
                    }
                }
            }
        }
        m
    }

    #[inline]
    pub fn solid(&self, cx: i32, cy: i32) -> bool {
        if cx < 0 || cy < 0 || cx >= MW as i32 || cy >= MH as i32 {
            return true;
        }
        self.cell[idx(cx, cy)] != 0
    }

    #[inline]
    pub fn cell_at(&self, cx: i32, cy: i32) -> u8 {
        if cx < 0 || cy < 0 || cx >= MW as i32 || cy >= MH as i32 {
            return 1;
        }
        self.cell[idx(cx, cy)]
    }

    #[inline]
    pub fn light_at(&self, cx: i32, cy: i32) -> u8 {
        if cx < 0 || cy < 0 || cx >= MW as i32 || cy >= MH as i32 {
            return 0;
        }
        self.light[idx(cx, cy)]
    }

    /// Texture index for a wall cell
    #[inline]
    pub fn wall_tex(&self, cell: u8) -> usize {
        match cell {
            0 => TEX_BRICK,
            C_DOOR | C_LOCKED => TEX_DOOR,
            C_GATE => TEX_GATE,
            v => (v - 1) as usize,
        }
    }
}
