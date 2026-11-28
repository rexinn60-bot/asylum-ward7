//! Pseudo-3D raycasting engine and game logic.
//! Internally rendered at 120x80 and upscaled 2x to 240x160 (GBA mode 4, 8bpp).

use crate::fixed::*;
use crate::font;
use crate::map::*;
use crate::palette::*;
use crate::tex::*;

pub const SW: usize = 120;
pub const SH: usize = 80;
/// Upscale factor from one internal pixel to screen pixels
pub const UP: usize = 2;
pub const SCW: usize = 240;
pub const SCH: usize = 160;

/// Field-of-view factor (tan(hfov/2))
const FOV: i32 = 43000;

// Sound event codes, consumed by the GBA binary
pub const SFX_STEP: u8 = 1;
pub const SFX_PICK: u8 = 2;
pub const SFX_DOOR: u8 = 3;
pub const SFX_SCREAM: u8 = 4;
pub const SFX_HEART: u8 = 5;
pub const SFX_CLICK: u8 = 6;
pub const SFX_WHISPER: u8 = 7;
pub const SFX_POWER: u8 = 8;
pub const SFX_GATE: u8 = 9;

#[derive(Clone, Copy, Default)]
pub struct Input {
    pub fwd: bool,
    pub back: bool,
    pub turn_l: bool,
    pub turn_r: bool,
    pub strafe_l: bool,
    pub strafe_r: bool,
    pub use_btn: bool,
    pub light: bool,
    pub start: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Title,
    Play,
    Scare,
    Dead,
    Win,
}

#[repr(C, align(4))]
pub struct Screen(pub [u8; SCW * SCH]);

#[repr(C, align(4))]
pub struct Buf(pub [u8; SW * SH]);

#[derive(Clone, Copy)]
struct Enemy {
    x: i32,
    y: i32,
    a: i32,
    alert: i32,
    wander_t: i32,
    think: i32,
}

pub struct Engine {
    pub tex: Textures,
    pub spr: Sprites,
    pub map: Map,

    // Player
    pub px: i32,
    pub py: i32,
    pub pa: i32,
    pub battery: i32,
    pub light_on: bool,
    pub fuses: u8,
    pub key: bool,
    pub power: bool,
    pub fear: i32,

    // State
    pub mode: Mode,
    pub t: i32,
    pub frame: u32,
    pub buf: Buf,
    pub scr: Screen,
    zbuf: [i32; SW],
    vig: [u8; SW * SH],
    lut: [u8; 6 * 256],
    cone: [u8; SW],
    atten: [u8; 41],
    enemies: [Enemy; 3],
    enemy_n: usize,
    item_taken: [bool; 8],

    // Visual / audio state
    flick: i32,
    bob: i32,
    step_acc: i32,
    heart_t: i32,
    scare_t: i32,
    flash: i32,
    shake: i32,
    msg: [u8; 24],
    msg_len: usize,
    msg_until: i32,
    use_prev: bool,
    light_prev: bool,
    start_prev: bool,
    drain_acc: i32,
    rng: u32,
    sfxq: [u8; 8],
    sfx_n: usize,
    sfx_head: usize,
    pub deaths: u32,
}

impl Engine {
    pub fn new() -> Self {
        let mut e = Self::blank();
        e.init_at();
        e
    }

    /// All-zero instance. The GBA build keeps it in .bss and initialises it in place
    /// through `init_at`, so the big struct never has to be built on the stack.
    pub fn blank() -> Self {
        Engine {
            tex: Textures {
                d: [[0; TW * TW]; TEX_COUNT],
            },
            spr: Sprites {
                patient: [0; SPR_W * SPR_H],
                fuse: [0; IT_W * IT_H],
                key: [0; IT_W * IT_H],
                batt: [0; IT_W * IT_H],
            },
            map: Map::zeroed(),
            px: 0,
            py: 0,
            pa: 16384,
            battery: 100,
            light_on: false,
            fuses: 0,
            key: false,
            power: false,
            fear: 0,
            mode: Mode::Title,
            t: 0,
            frame: 0,
            buf: Buf([0; SW * SH]),
            scr: Screen([0; SCW * SCH]),
            zbuf: [0; SW],
            vig: [0; SW * SH],
            lut: [0; 6 * 256],
            cone: [0; SW],
            atten: [0; 41],
            enemies: [Enemy {
                x: 0,
                y: 0,
                a: 0,
                alert: 0,
                wander_t: 0,
                think: 0,
            }; 3],
            enemy_n: 0,
            item_taken: [false; 8],
            flick: 100,
            bob: 0,
            step_acc: 0,
            heart_t: 0,
            scare_t: 0,
            flash: 0,
            shake: 0,
            msg: [0; 24],
            msg_len: 0,
            msg_until: 0,
            use_prev: false,
            light_prev: false,
            start_prev: false,
            drain_acc: 0,
            rng: 0x1234_5678,
            sfxq: [0; 8],
            sfx_n: 0,
            sfx_head: 0,
            deaths: 0,
        }
    }

    /// In-place initialisation (safe to call repeatedly)
    pub fn init_at(&mut self) {
        let e = self;
        e.tex = Textures::build();
        e.spr = Sprites::build();
        e.map = Map::build();

        // Light attenuation per distance, in percent
        for d in 0..=40usize {
            e.atten[d] = (100 / (1 + (d * d) / 60)) as u8;
        }
        // Flashlight cone across the screen columns
        for x in 0..SW {
            let nx = (2 * x as i32 - SW as i32) as i64;
            let r = (nx * nx) / ((SW as i64) * (SW as i64) / 2); // 0..2
            let c = 100 - (r as i32) * 34;
            e.cone[x] = c.clamp(10, 100) as u8;
        }
        // Vignette
        for iy in 0..SH {
            for ix in 0..SW {
                let nx = (2 * ix as i32 - (SW as i32 - 1)) as i64;
                let ny = (2 * iy as i32 - (SH as i32 - 1)) as i64;
                let r2 = (nx * nx * 100) / (119 * 119) + (ny * ny * 100) / (79 * 79);
                let v = if r2 < 55 {
                    0
                } else if r2 < 95 {
                    1
                } else if r2 < 135 {
                    2
                } else if r2 < 175 {
                    3
                } else {
                    4
                };
                e.vig[iy * SW + ix] = v;
            }
        }
        // Vignette darkening LUT
        for v in 0..6usize {
            for idx in 0..256usize {
                let lv = (idx >> 5) as i32;
                let c = (idx & 31) as u8;
                let l = if lv > v as i32 { lv - v as i32 } else { 0 };
                e.lut[v * 256 + idx] = ((l as u8) << 5) | c;
            }
        }

        // Enemy spawn points
        e.enemy_n = e.map.enemy_n;
        for i in 0..e.map.enemy_n {
            let (x, y) = e.map.enemies[i];
            e.enemies[i] = Enemy {
                x: x * FIX + FIX / 2,
                y: y * FIX + FIX / 2,
                a: 0,
                alert: 0,
                wander_t: 1000,
                think: 100,
            };
        }
        e.respawn();
    }

    pub fn respawn(&mut self) {
        let (sx, sy) = self.map.start;
        self.px = sx * FIX + FIX / 2;
        self.py = sy * FIX + FIX / 2;
        self.pa = 16384; // facing south
        self.fuses = 0;
        self.key = false;
        self.power = false;
        self.battery = 100;
        self.fear = 0;
        self.light_on = false;
        self.item_taken = [false; 8];
        self.msg_len = 0;
        self.scare_t = 0;
        self.enemy_n = self.map.enemy_n;
        for i in 0..self.map.enemy_n {
            let (x, y) = self.map.enemies[i];
            self.enemies[i] = Enemy {
                x: x * FIX + FIX / 2,
                y: y * FIX + FIX / 2,
                a: 0,
                alert: 0,
                wander_t: 1000,
                think: 100,
            };
        }
    }

    pub fn screen(&self) -> &[u8; SCW * SCH] {
        &self.scr.0
    }

    #[inline]
    pub fn rnd(&mut self) -> u32 {
        let mut r = self.rng;
        r ^= r << 13;
        r ^= r >> 17;
        r ^= r << 5;
        self.rng = r;
        r
    }

    fn say(&mut self, s: &[u8]) {
        let n = s.len().min(24);
        self.msg[..n].copy_from_slice(&s[..n]);
        self.msg_len = n;
        self.msg_until = self.t + 3200;
    }

    fn sfx(&mut self, code: u8) {
        if self.sfx_n < 8 {
            let i = (self.sfx_head + self.sfx_n) % 8;
            self.sfxq[i] = code;
            self.sfx_n += 1;
        }
    }

    pub fn pop_sfx(&mut self) -> u8 {
        if self.sfx_n == 0 {
            return 0;
        }
        let v = self.sfxq[self.sfx_head];
        self.sfx_head = (self.sfx_head + 1) % 8;
        self.sfx_n -= 1;
        v
    }

    /// Preview helper: place the camera
    pub fn pose(&mut self, x: f32, y: f32, deg: f32) {
        self.px = (x * FIX as f32) as i32;
        self.py = (y * FIX as f32) as i32;
        self.pa = ((deg / 360.0 * 65536.0) as i32) & 0xFFFF;
        self.mode = Mode::Play;
    }

    /// Preview helper: force a UI mode
    pub fn debug_mode(&mut self, m: Mode, scare_t: i32) {
        self.mode = m;
        self.scare_t = scare_t;
        self.fear = 100;
    }

    // ------------------------------------------------------------------
    // Game logic
    // ------------------------------------------------------------------

    pub fn tick(&mut self, inp: &Input, dt: i32) {
        // At very low frame rates a larger time step is allowed so that walking
        // speed still matches the design; the cap stops a step from tunnelling.
        let dt = dt.clamp(1, 180);
        self.t += dt;
        self.frame = self.frame.wrapping_add(1);

        match self.mode {
            Mode::Title => {
                if (inp.start || inp.use_btn) && !self.start_prev {
                    self.mode = Mode::Play;
                    self.sfx(SFX_CLICK);
                    self.say(b"FIND 3 FUSES");
                }
            }
            Mode::Play => self.tick_play(inp, dt),
            Mode::Scare => {
                self.scare_t += dt;
                if self.scare_t > 950 {
                    self.mode = Mode::Dead;
                    self.deaths += 1;
                }
            }
            Mode::Dead => {
                if inp.start && !self.start_prev {
                    self.respawn();
                    self.mode = Mode::Play;
                    self.say(b"AGAIN");
                }
            }
            Mode::Win => {
                if inp.start && !self.start_prev {
                    self.respawn();
                    self.mode = Mode::Title;
                }
            }
        }

        self.use_prev = inp.use_btn;
        self.light_prev = inp.light;
        self.start_prev = inp.start;

        // Flashlight flicker / heartbeat / fear
        self.atmosphere(dt);
    }

    fn tick_play(&mut self, inp: &Input, dt: i32) {
        // Turning
        if inp.turn_l {
            self.pa -= 22 * dt;
        }
        if inp.turn_r {
            self.pa += 22 * dt;
        }
        self.pa &= 0xFFFF;

        // Movement
        let dirx = cos_q(self.pa);
        let diry = sin_q(self.pa);
        let rx = -diry;
        let ry = dirx;
        let mut mx = 0i32;
        let mut my = 0i32;
        let spd = 155 * dt;
        if inp.fwd {
            mx += fmul(dirx, spd);
            my += fmul(diry, spd);
        }
        if inp.back {
            mx -= fmul(dirx, spd);
            my -= fmul(diry, spd);
        }
        if inp.strafe_r {
            mx += fmul(rx, spd * 8 / 10);
            my += fmul(ry, spd * 8 / 10);
        }
        if inp.strafe_l {
            mx -= fmul(rx, spd * 8 / 10);
            my -= fmul(ry, spd * 8 / 10);
        }

        let r = FIX * 24 / 100;
        if mx != 0 && self.walkable(self.px + mx, self.py, r) {
            self.px += mx;
        }
        if my != 0 && self.walkable(self.px, self.py + my, r) {
            self.py += my;
        }

        // Footsteps and head bob
        self.step_acc += mx.abs() + my.abs();
        if self.step_acc > FIX * 55 / 100 {
            self.step_acc = 0;
            self.sfx(SFX_STEP);
            self.bob = 6;
        }

        // Flashlight toggle
        if inp.light && !self.light_prev {
            if self.battery > 0 {
                self.light_on = !self.light_on;
                self.sfx(SFX_CLICK);
                if self.light_on && self.battery < 15 {
                    self.say(b"BATTERY LOW");
                }
            }
        }
        if self.light_on {
            self.drain_acc += dt;
            if self.drain_acc >= 2500 {
                self.drain_acc -= 2500;
                self.battery -= 1;
                if self.battery <= 0 {
                    self.battery = 0;
                    self.light_on = false;
                    self.say(b"LIGHT DEAD");
                    self.sfx(SFX_CLICK);
                }
            }
        }

        // Interaction
        if inp.use_btn && !self.use_prev {
            self.try_use();
        }

        // Pickup
        self.pickup_items();

        // Breaker
        let swx = self.map.switch_pos.0 * FIX + FIX / 2;
        let swy = self.map.switch_pos.1 * FIX + FIX / 2;
        let d2 = ((self.px - swx) as i64 * (self.px - swx) as i64
            + (self.py - swy) as i64 * (self.py - swy) as i64)
            >> 32;
        if d2 < 4 && inp.use_btn && !self.use_prev {
            if self.power {
                self.say(b"POWER ALREADY ON");
            } else if self.fuses >= 3 {
                self.power = true;
                self.sfx(SFX_POWER);
                self.say(b"POWER ON - GATE OPEN");
            } else {
                self.fear += 8;
                self.say(b"NEED 3 FUSES");
            }
        }

        // Escape
        let gx = self.map.gate_pos.0 * FIX + FIX / 2;
        let gy = self.map.gate_pos.1 * FIX + FIX / 2;
        let gd2 = ((self.px - gx) as i64 * (self.px - gx) as i64
            + (self.py - gy) as i64 * (self.py - gy) as i64)
            >> 32;
        if gd2 < 3 {
            if self.power {
                self.mode = Mode::Win;
                self.sfx(SFX_GATE);
            } else if self.t % 3000 < 40 {
                self.say(b"GATE HAS NO POWER");
            }
        }

        // Fear rises in the dark and while the power is off
        let lx = self.px >> 16;
        let ly = self.py >> 16;
        let amb = self.map.light_at(lx, ly) as i32;
        let dark = if self.light_on { 0 } else { 60 };
        let target = (700 - amb * 2) / 10 + dark;
        let target = target.clamp(0, 100);
        if self.fear < target {
            self.fear += dt * 2;
        } else {
            self.fear -= dt;
        }
        self.fear = self.fear.clamp(0, 100);

        // Enemies
        for i in 0..self.enemy_n {
            self.enemy_tick(i, dt);
        }

        if self.bob > 0 {
            self.bob -= dt;
            if self.bob < 0 {
                self.bob = 0;
            }
        }
    }

    fn walkable(&self, x: i32, y: i32, r: i32) -> bool {
        !(self.map.solid((x - r) >> 16, (y - r) >> 16)
            || self.map.solid((x + r) >> 16, (y - r) >> 16)
            || self.map.solid((x - r) >> 16, (y + r) >> 16)
            || self.map.solid((x + r) >> 16, (y + r) >> 16))
    }

    fn pickup_items(&mut self) {
        for i in 0..self.map.item_n {
            if self.item_taken[i] {
                continue;
            }
            let it = self.map.items[i];
            if it.kind == IT_SWITCH {
                continue;
            }
            let ix = it.x * FIX + FIX / 2;
            let iy = it.y * FIX + FIX / 2;
            let d2 = ((self.px - ix) as i64 * (self.px - ix) as i64
                + (self.py - iy) as i64 * (self.py - iy) as i64)
                >> 32;
            if d2 < 5 {
                self.item_taken[i] = true;
                match it.kind {
                    IT_FUSE1 | IT_FUSE2 | IT_FUSE3 => {
                        self.fuses = self.fuses.saturating_add(1);
                        let n = self.fuses;
                        if n >= 3 {
                            self.say(b"ALL FUSES - GO BASEMENT");
                        } else if n == 1 {
                            self.say(b"FUSE 1/3");
                        } else {
                            self.say(b"2 OF 3 FUSES");
                        }
                        self.sfx(SFX_PICK);
                    }
                    IT_KEY => {
                        self.key = true;
                        self.say(b"KEYCARD - WARD OPEN");
                        self.sfx(SFX_PICK);
                    }
                    _ => {
                        self.battery = (self.battery + 45).min(100);
                        self.say(b"BATTERY +45");
                        self.sfx(SFX_PICK);
                    }
                }
            }
        }
    }

    fn try_use(&mut self) {
        let dirx = cos_q(self.pa);
        let diry = sin_q(self.pa);
        let tx = self.px + fmul(dirx, FIX * 9 / 10);
        let ty = self.py + fmul(diry, FIX * 9 / 10);
        let cx = tx >> 16;
        let cy = ty >> 16;
        let cell = self.map.cell_at(cx, cy);
        match cell {
            C_DOOR => {
                self.map.cell[idx(cx, cy)] = 0;
                self.sfx(SFX_DOOR);
                self.say(b"DOOR OPEN");
            }
            C_LOCKED => {
                if self.key {
                    self.map.cell[idx(cx, cy)] = 0;
                    self.sfx(SFX_DOOR);
                    self.say(b"WARD UNLOCKED");
                } else {
                    self.sfx(SFX_CLICK);
                    self.say(b"NEEDS KEYCARD");
                }
            }
            C_GATE => {
                if self.power {
                    self.say(b"THE GATE IS OPEN");
                } else {
                    self.sfx(SFX_CLICK);
                    self.say(b"NO POWER");
                }
            }
            _ => {}
        }
    }

    fn enemy_tick(&mut self, i: usize, dt: i32) {
        let e = self.enemies[i];
        let ex = e.x;
        let ey = e.y;
        let dx = self.px - ex;
        let dy = self.py - ey;
        let d2c = ((dx as i64 * dx as i64 + dy as i64 * dy as i64) >> 32) as i32;

        // Player in sight?
        let mut e = e;
        e.think -= dt;
        if e.think <= 0 {
            e.think = 220;
            let visible = los(&self.map, ex, ey, self.px, self.py);
            if visible && (self.light_on || d2c < 25) {
                e.alert = 900;
                if self.rng & 1 == 0 {
                    self.sfx(SFX_WHISPER);
                }
            }
        }

        let speed = if self.fear > 60 { 110 } else { 90 };
        if e.alert > 0 {
            e.alert -= dt;
            // Face the player
            let want = atan2_q(dy, dx);
            let mut diff = (want - e.a) & 0xFFFF;
            if diff > 0x8000 {
                diff -= 0x10000;
            }
            e.a = (e.a + diff.clamp(-40 * dt, 40 * dt)) & 0xFFFF;
            let vx = fmul(cos_q(e.a), speed * dt);
            let vy = fmul(sin_q(e.a), speed * dt);
            let r = FIX * 22 / 100;
            let nx = e.x + vx;
            let ny = e.y + vy;
            if !self.map.solid((nx + r) >> 16, (ny + r) >> 16)
                && !self.map.solid((nx - r) >> 16, (ny - r) >> 16)
            {
                e.x = nx;
                e.y = ny;
            } else if !self.map.solid((e.x + r) >> 16, (e.y + vy + r) >> 16) {
                e.y += vy;
            } else if !self.map.solid((e.x + vx + r) >> 16, (e.y - r) >> 16) {
                e.x += vx;
            }
        } else {
            e.wander_t -= dt;
            if e.wander_t <= 0 {
                e.wander_t = 900 + (self.rnd() % 1200) as i32;
                e.a = (self.rnd() % 65536) as i32;
            }
            let vx = fmul(cos_q(e.a), 34 * dt);
            let vy = fmul(sin_q(e.a), 34 * dt);
            let r = FIX * 22 / 100;
            if !self.map.solid((e.x + vx + r) >> 16, (e.y + r) >> 16)
                && !self.map.solid((e.x - r) >> 16, (e.y + vy + r) >> 16)
            {
                e.x += vx;
                e.y += vy;
            } else {
                e.a = (self.rnd() % 65536) as i32;
            }
        }
        self.enemies[i] = e;

        // Grab
        if d2c < 1 {
            self.trigger_scare();
        }
    }

    fn trigger_scare(&mut self) {
        if self.mode != Mode::Play {
            return;
        }
        self.mode = Mode::Scare;
        self.scare_t = 0;
        self.flash = 0;
        self.sfx(SFX_SCREAM);
        self.fear = 100;
    }

    fn atmosphere(&mut self, dt: i32) {
        // Flashlight flicker: low battery plus randomness
        let base = if self.light_on {
            if self.battery < 20 {
                55 + (self.rnd() % 40) as i32
            } else if self.battery < 45 {
                80 + (self.rnd() % 18) as i32
            } else {
                97 + (self.rnd() % 4) as i32
            }
        } else {
            0
        };
        // Smoothing
        if base > self.flick {
            self.flick = (self.flick + 6).min(base);
        } else {
            self.flick -= (self.flick - base).min(8);
        }

        // Fear shake
        self.shake = if self.fear > 50 {
            (self.fear - 50) / 8 + (self.rnd() % 3) as i32
        } else {
            0
        };

        // Heartbeat
        if self.mode == Mode::Play {
            let interval = 1400 - self.fear * 11;
            self.heart_t += dt;
            if self.fear > 12 && self.heart_t > interval.max(420) {
                self.heart_t = 0;
                self.sfx(SFX_HEART);
            }
        }

        if self.flash > 0 {
            self.flash -= dt;
        }
    }

    // ------------------------------------------------------------------
    // Rendering
    // ------------------------------------------------------------------

    pub fn render(&mut self) {
        match self.mode {
            Mode::Title => {
                self.render_title();
                return;
            }
            _ => {}
        }
        self.render_world();
        self.draw_sprites();
        self.compose();
        match self.mode {
            Mode::Play => self.draw_hud(),
            Mode::Scare => self.draw_scare(),
            Mode::Dead => self.draw_dead(),
            Mode::Win => self.draw_win(),
            _ => {}
        }
    }

    fn horizon(&self) -> i32 {
        let bob = if self.bob > 0 {
            ((self.step_acc * 4) / (FIX / 100)).clamp(-6, 6)
        } else {
            0
        };
        SH as i32 / 2 + bob - self.bob / 2
    }

    pub fn render_world(&mut self) {
        let px = self.px;
        let py = self.py;
        let dirx = cos_q(self.pa);
        let diry = sin_q(self.pa);
        let fx = fmul(-diry, FOV);
        let fy = fmul(dirx, FOV);
        let hor = self.horizon();
        let flick = self.flick;
        let light_on = self.light_on;
        let amb_here = self.map.light_at(px >> 16, py >> 16) as i32;

        // Base brightness per row (ceiling / floor)
        let mut ceil_b = [0u8; SH];
        let mut floor_b = [0u8; SH];
        for y in 0..SH {
            let y = y as i32;
            if y >= hor {
                let t = y - hor;
                let b = 8 + ((t * 52) / (SH as i32 - hor).max(6));
                floor_b[y as usize] = b.min(100) as u8;
                ceil_b[y as usize] = 0;
            } else {
                let t = hor - y;
                let b = 6 + ((t * 18) / hor.max(6));
                ceil_b[y as usize] = b.min(60) as u8;
                floor_b[y as usize] = 0;
            }
        }
        let fkind = self.map.floor[idx(px >> 16, py >> 16)];
        let ftex = match fkind {
            1 => TEX_CONC,
            2 => TEX_BRICK,
            _ => TEX_TILE,
        };
        // Floor / ceiling projection distance per row (one division per row)
        let mut floor_t = [0i32; SH];
        let mut ceil_t = [0i32; SH];
        for y in 0..SH {
            let y = y as i32;
            if y > hor {
                floor_t[y as usize] = ((SH as i32 / 2) * 65536) / (y - hor);
            } else if y < hor {
                ceil_t[y as usize] = ((SH as i32 / 2) * 65536) / (hor - y);
            }
        }
        // Light LUT: cone band x row distance is precomputed, the pixel loop only looks it up
        let amb9 = (amb_here * 7281) >> 16;
        let amb12 = (amb_here * 5461) >> 16;
        let mut lvl_c = [[0u8; SH]; 8];
        let mut lvl_f = [[0u8; SH]; 8];
        for b in 0..8usize {
            let cx = b as i32 * 16 + 8;
            for y in 0..SH {
                let cc = pct(ceil_b[y] as i32 * cx);
                let cc = ((cc * flick) * 468 >> 16) + amb9 + 3;
                lvl_c[b][y] = ((cc * 4590) >> 16).clamp(0, 7) as u8;
                let ff = pct(floor_b[y] as i32 * cx);
                let ff = ((ff * flick) * 546 >> 16) + amb12 + 4;
                lvl_f[b][y] = ((ff * 4590) >> 16).clamp(0, 7) as u8;
            }
        }

        // Pass 1: raycast column by column and store the wall hit for each column
        let mut c_y0 = [0u8; SW];
        let mut c_y1 = [0u8; SW];
        let mut c_h = [0u16; SW];
        let mut c_tex = [0u8; SW];
        let mut c_tx = [0u8; SW];
        let mut c_toff = [0u8; SW];
        let mut c_base = [0u8; SW];
        let mut c_band = [0u8; SW];
        for x in 0..SW {
            let cam = (2 * x as i32 - SW as i32) * 65536 / SW as i32;
            let rdx = dirx + fmul(fx, cam);
            let rdy = diry + fmul(fy, cam);

            let mut mx = px >> 16;
            let mut my = py >> 16;
            let stepx = if rdx > 0 { 1 } else { -1 };
            let stepy = if rdy > 0 { 1 } else { -1 };
            let rdxa = rdx.abs().max(1);
            let rdya = rdy.abs().max(1);
            // Distance increment per cell step (Q16); assembled from 32-bit division to avoid a 64-bit divide
            let step_vx = clamp_i32(((1 << 30) / rdxa).saturating_mul(4) as i64);
            let step_vy = clamp_i32(((1 << 30) / rdya).saturating_mul(4) as i64);
            let ax = if rdx > 0 {
                ((mx + 1) << 16) - px
            } else {
                px - (mx << 16)
            };
            let ay = if rdy > 0 {
                ((my + 1) << 16) - py
            } else {
                py - (my << 16)
            };
            let mut sdx = clamp_i32(((ax >> 2) * 65536 / rdxa).saturating_mul(4) as i64);
            let mut sdy = clamp_i32(((ay >> 2) * 65536 / rdya).saturating_mul(4) as i64);

            let mut side = 0;
            let mut dist = 0i32;
            let mut hit = 0u8;
            let mut tap = 0;
            loop {
                if sdx <= sdy {
                    dist = sdx;
                    sdx = sdx.saturating_add(step_vx);
                    mx += stepx;
                    side = 0;
                } else {
                    dist = sdy;
                    sdy = sdy.saturating_add(step_vy);
                    my += stepy;
                    side = 1;
                }
                hit = self.map.cell_at(mx, my);
                if hit != 0 {
                    break;
                }
                tap += 1;
                if tap > 150 {
                    dist = 20 * FIX;
                    hit = 1;
                    break;
                }
            }
            if dist < 1 {
                dist = 1;
            }
            self.zbuf[x] = dist;

            let line_h = ((SH as i32 * 65536) / dist).clamp(1, 4000);
            let y0 = (hor - line_h / 2).max(0);
            let y1 = (hor + line_h / 2).min(SH as i32);
            let wallx = if side == 0 {
                py + fmul(dist, rdy)
            } else {
                px + fmul(dist, rdx)
            };
            let mut tx = ((wallx & 0xFFFF) * 32) >> 16;
            if (side == 0 && rdx > 0) || (side == 1 && rdy < 0) {
                tx = 31 - tx;
            }
            let tx = tx.clamp(0, 31);
            let toff = ((mx.wrapping_mul(7) ^ my.wrapping_mul(13)) & 31) as i32;

            // Lighting
            let band = (self.cone[x] as usize >> 4).min(7);
            let amb = self.map.light_at(mx, my) as i32;
            let dc = ((dist >> 16) as usize).min(40);
            let atten = self.atten[dc] as i32;
            let beam = if light_on {
                pct(self.cone[x] as i32 * flick)
            } else {
                0
            };
            let amb_b = (amb * 65) / 255;
            let mut b100 = (beam * atten) / 100 + amb_b + 7;
            if side == 0 {
                b100 = (b100 * 84) / 100;
            }
            let lv = ((b100 * 8) / 100).clamp(0, 7) as u8;

            c_y0[x] = y0 as u8;
            c_y1[x] = y1 as u8;
            c_h[x] = line_h as u16;
            c_tex[x] = self.map.wall_tex(hit) as u8;
            c_tx[x] = ((tx + toff * 5) & 31) as u8;
            c_toff[x] = toff as u8;
            c_base[x] = lv << 5;
            c_band[x] = band as u8;
        }

        let tex = &self.tex;
        let vig = &self.vig;
        let lut = &self.lut;
        let scr = self.scr.0.as_mut_ptr();
        // Per-column ray direction increment (cam grows by 2*65536/SW each column)
        let dcam = (2 * 65536) / SW as i32;
        let srx = fmul(fx, dcam);
        let sry = fmul(fy, dcam);
        let rdx0 = dirx - fx;
        let rdy0 = diry - fy;

        // Pass 2: draw floor / ceiling row by row, advancing world coordinates by addition
        for y in 0..SH {
            let yv = y as i32;
            if yv == hor {
                continue;
            }
            let (t, table) = if yv > hor {
                (floor_t[y], &lvl_f)
            } else {
                (ceil_t[y], &lvl_c)
            };
            if t <= 0 {
                continue;
            }
            let is_floor = yv > hor;
            let mut wx = px + fmul(t, rdx0);
            let mut wy = py + fmul(t, rdy0);
            let stx = if is_floor { fmul(t, srx) * 2 } else { fmul(t, srx) };
            let sty = if is_floor { fmul(t, sry) * 2 } else { fmul(t, sry) };
            let mut x = 0usize;
            while x < SW {
                let l = unsafe { *table.get_unchecked(c_band[x] as usize).get_unchecked(y) };
                let c = if is_floor {
                    let tx = (((wx & 0xFFFF) >> 10) & 31) as usize;
                    let ty = (((wy & 0xFFFF) >> 10) & 31) as usize;
                    unsafe { tex.at_u(ftex, tx, ty) }
                } else {
                    // The ceiling is nearly black; two-colour dithering replaces a texture sample
                    if ((wx ^ wy) >> 12) & 1 == 0 {
                        C_CONC
                    } else {
                        C_CONC2
                    }
                };
                let v = (l << 5) | c;
                unsafe {
                    blk(scr, lut, vig, x, y, v);
                    if is_floor {
                        blk(scr, lut, vig, x + 1, y, v);
                    }
                }
                wx += stx;
                wy += sty;
                x += if is_floor { 2 } else { 1 };
            }
        }

        // Pass 3: walls are painted on top as the final layer
        for x in 0..SW {
            let y0 = c_y0[x] as i32;
            let y1 = c_y1[x] as i32;
            if y1 <= y0 {
                continue;
            }
            let wtex = c_tex[x] as usize;
            let txx = c_tx[x] as usize;
            let toff = c_toff[x] as i32;
            let base = c_base[x];
            let line_h = c_h[x] as i32;
            let tstep = (32 * 65536) / line_h;
            let horizon_top = hor - line_h / 2;
            let mut tpos: i32 = if y0 < horizon_top {
                0
            } else {
                (y0 - horizon_top) * tstep
            };
            let mut y = y0;
            while y < y1 {
                let ty = (((tpos >> 16) + toff) & 31) as usize;
                let c = unsafe { tex.at_u(wtex, txx, ty) };
                unsafe {
                    blk(scr, lut, vig, x, y as usize, base | c);
                }
                tpos = tpos.wrapping_add(tstep);
                y += 1;
            }
        }
    }

    pub fn draw_sprites(&mut self) {
        let dirx = cos_q(self.pa);
        let diry = sin_q(self.pa);
        let fx = fmul(-diry, FOV);
        let fy = fmul(dirx, FOV);
        let det = fmul(fx, diry) - fmul(dirx, fy);
        if det.abs() < 1000 {
            return;
        }
        let inv = (((1i64 << 32) / det as i64) as i32);
        let hor = self.horizon();
        let flick = self.flick;
        let light_on = self.light_on;
        let px = self.px;
        let py = self.py;

        // Copy the fields out so mutable and immutable borrows do not alias
        let taken = self.item_taken;
        let item_n = self.map.item_n;
        let items = self.map.items;
        let enemies = self.enemies;
        let enemy_n = self.enemy_n;
        let spr = &self.spr;
        let map = &self.map;
        let atten = &self.atten;
        let cone = &self.cone;
        let zbuf = &self.zbuf;
        let lut = &self.lut;
        let vig = &self.vig;
        let scr = self.scr.0.as_mut_ptr();

        // Items first, enemies second, so a nearer enemy paints over
        for k in 0..item_n {
            if taken[k] {
                continue;
            }
            let it = items[k];
            if it.kind == IT_SWITCH {
                continue;
            }
            let (img, iw, ih, hh, lift): (&[u8], usize, usize, i32, i32) = match it.kind {
                IT_FUSE1 | IT_FUSE2 | IT_FUSE3 => {
                    (&spr.fuse, IT_W, IT_H, FIX * 18 / 100, FIX * 8 / 100)
                }
                IT_KEY => (&spr.key, IT_W, IT_H, FIX * 14 / 100, FIX * 6 / 100),
                _ => (&spr.batt, IT_W, IT_H, FIX * 20 / 100, FIX * 6 / 100),
            };
            let glow = if (self.frame / 12) & 1 == 0 { 1 } else { 0 };
            billboard(
                scr,
                lut,
                vig,
                zbuf,
                cone,
                atten,
                map,
                it.x * FIX + FIX / 2,
                it.y * FIX + FIX / 2,
                img,
                iw,
                ih,
                hh,
                lift,
                Some(5 + glow),
                inv,
                fx,
                fy,
                dirx,
                diry,
                hor,
                flick,
                light_on,
                px,
                py,
            );
        }

        for i in 0..enemy_n {
            let e = enemies[i];
            billboard(
                scr,
                lut,
                vig,
                zbuf,
                cone,
                atten,
                map,
                e.x,
                e.y,
                &spr.patient,
                SPR_W,
                SPR_H,
                FIX * 92 / 100,
                0,
                None,
                inv,
                fx,
                fy,
                dirx,
                diry,
                hor,
                flick,
                light_on,
                px,
                py,
            );
        }
    }

    /// Post-process step, only run when needed: coarse screen-space work at a fixed cost
    pub fn compose(&mut self) {
        let fear = self.fear;
        // Fear: dark red curtains along both screen edges, written in 2x2 blocks on the cheap
        if fear > 45 {
            let reach = ((fear as usize) * 6 / 100).min(48);
            let mut y = 0usize;
            while y < SCH {
                let mut x = 0usize;
                while x < reach {
                    let idx = (0x20 | ((x + y) as u8 & 1)) as u8 | C_DBLOOD;
                    self.scr.0[y * SCW + x] = idx;
                    self.scr.0[y * SCW + x + 1] = idx;
                    self.scr.0[y * SCW + (SCW - 1 - x)] = idx;
                    self.scr.0[y * SCW + (SCW - 2 - x)] = idx;
                    x += 2;
                }
                y += 2;
            }
        }
        // Film grain
        for _ in 0..90 {
            let r = self.rnd();
            let x = (r % SCW as u32) as usize;
            let y = ((r >> 8) % SCH as u32) as usize;
            let i = y * SCW + x;
            let cur = self.scr.0[i];
            let lv = cur >> 5;
            if lv >= 2 {
                self.scr.0[i] = ((lv - 1) << 5) | (cur & 31);
            }
        }
    }

    pub fn draw_hud(&mut self) {
        let white: u8 = 7 * 32 + C_BONE;
        let dim: u8 = 3 * 32 + C_GRAY;
        let red: u8 = 7 * 32 + C_BLOOD;
        let yel: u8 = 7 * 32 + C_YEL;
        let lamp: u8 = 7 * 32 + C_LAMP;
        let green: u8 = 6 * 32 + C_PGREEN;
        let batt = self.battery;
        let fill = ((batt.max(0) as usize) * 40 / 100).min(40);
        let col = if batt < 15 {
            red
        } else if batt < 45 {
            yel
        } else {
            green
        };
        let light_on = self.light_on;
        let fuses = self.fuses;
        let key = self.key;
        let power = self.power;
        let t = self.t;
        let msg_until = self.msg_until;
        let msg_len = self.msg_len;
        let msg = self.msg;
        let s: &mut [u8] = &mut self.scr.0[..];

        // Battery bar
        font::text(s, 240, 6, 5, b"PWR", white, 1);
        for y in 0..4usize {
            for x in 0..40usize {
                s[(12 + y) * SCW + 6 + x] = 1 * 32 + C_DARK1;
            }
        }
        for y in 0..4usize {
            for x in 0..fill {
                s[(12 + y) * SCW + 6 + x] = col;
            }
        }
        if light_on {
            font::text(s, 240, 50, 5, b"ON", lamp, 1);
        } else {
            font::text(s, 240, 50, 5, b"OFF", dim, 1);
        }

        // Fuse counter
        font::text(s, 240, 196, 5, b"FUSE", white, 1);
        for i in 0..3usize {
            let filled = (i as u8) < fuses;
            for y in 0..6usize {
                for x in 0..6usize {
                    s[(14 + y) * SCW + 196 + i * 8 + x] =
                        if filled { yel } else { 1 * 32 + C_DARK1 };
                }
            }
        }
        // Keycard
        font::text(s, 240, 196, 24, b"KEY", white, 1);
        let kc: u8 = if key { 6 * 32 + C_BONE } else { 1 * 32 + C_DARK1 };
        for y in 0..5usize {
            for x in 0..10usize {
                s[(30 + y) * SCW + 196 + x] = kc;
            }
        }

        // Message line
        if t < msg_until && msg_len > 0 {
            let m = &msg[..msg_len];
            let color: u8 = if power { 7 * 32 + C_PGREEN } else { white };
            let w = (msg_len as i32) * 8 - 2;
            for y in 0..14i32 {
                for x in 0..(w + 4) {
                    let px = 120 - (w + 4) / 2 + x;
                    let py = 128 + y;
                    if py < SCH as i32 && px >= 0 && px < SCW as i32 {
                        let i = (py as usize) * SCW + px as usize;
                        if s[i] >> 5 < 2 {
                            s[i] = 0;
                        }
                    }
                }
            }
            font::text_center(s, 240, 120, 131, m, color, 2);
        }
    }

    fn render_title(&mut self) {
        for p in self.scr.0.iter_mut() {
            *p = 0;
        }
        // A faint face in the background
        let scale = 4i32;
        let head_h = 27;
        let w = SPR_W as i32 * scale;
        let h = head_h as i32 * scale;
        let ox = (SCW as i32 - w) / 2;
        let oy = (SCH as i32 - h) / 2 - 10;
        let flick = if (self.frame / 40) & 1 == 0 { 2 } else { 1 };
        for y in 0..h {
            for x in 0..w {
                let sx = (x / scale) as usize;
                let sy = (y / scale) as usize;
                let c = self.spr.patient[sy * SPR_W + sx];
                if c == TRANSP {
                    continue;
                }
                let idx = ((flick as u8) << 5) | c;
                let px = ox + x;
                let py = oy + y;
                if px >= 0 && py >= 0 && px < SCW as i32 && py < SCH as i32 {
                    self.scr.0[(py as usize) * SCW + px as usize] = idx;
                }
            }
        }
        // Vignette
        for y in 0..SCH {
            for x in 0..SCW {
                let dx = (x as i32 - 120).abs();
                let dy = (y as i32 - 80).abs();
                if dx > 95 || dy > 62 {
                    let i = y * SCW + x;
                    let c = self.scr.0[i];
                    let lv = c >> 5;
                    self.scr.0[i] = ((lv.saturating_sub(2)) << 5) | (c & 31);
                }
            }
        }
        let t1 = 7 * 32 + C_BONE;
        font::text_center(&mut self.scr.0, 240, 120, 44, b"ASYLUM", t1, 5);
        font::text_center(&mut self.scr.0, 240, 120, 78, b"WARD 7", 7 * 32 + C_BLOOD, 3);
        if (self.frame / 30) & 1 == 0 {
            font::text_center(&mut self.scr.0, 240, 120, 108, b"PRESS START", 7 * 32 + C_LAMP, 2);
        }
        font::text_center(&mut self.scr.0, 240, 120, 130, b"DPAD MOVE  A USE", 5 * 32 + C_GRAY, 1);
        font::text_center(&mut self.scr.0, 240, 120, 140, b"B LIGHT  L/R STRAFE", 5 * 32 + C_GRAY, 1);
    }

    fn draw_scare(&mut self) {
        let ph = self.scare_t;
        for p in self.scr.0.iter_mut() {
            *p = 0;
        }
        // Blow the patient sprite's head up to the full screen: huge low-res pixels are scarier
        let scale = (5 + ph / 260).min(8);
        let w = SPR_W as i32 * scale;
        let head_rows = 26i32;
        let h = head_rows * scale;
        let ox = (SCW as i32 - w) / 2;
        let oy = ((SCH as i32 - h) / 2 - 4).max(0);
        let jit_amp = 1 + ph / 300;

        let spr = &self.spr.patient;
        let scr = &mut self.scr.0[..];
        for sy in 0..head_rows {
            let r = crate::tex::hash(sy as u32, (ph / 45) as u32, 21);
            let jit = (r % (jit_amp * 2 + 1) as u32) as i32 - jit_amp;
            for sx in 0..SPR_W {
                let c = spr[sy as usize * SPR_W + sx];
                if c == TRANSP {
                    continue;
                }
                let flick = crate::tex::hash(sx as u32, sy as u32, (ph / 60) as u32) % 9;
                let bank: u8 = if flick < 2 { 5 } else { 6 };
                let idx = (bank << 5) | c;
                let x0 = ox + sx as i32 * scale + jit;
                let y0 = oy + sy * scale;
                for yy in 0..scale {
                    let py = y0 + yy;
                    if py < 0 || py >= SCH as i32 {
                        continue;
                    }
                    for xx in 0..scale {
                        let px = x0 + xx;
                        if px >= 0 && px < SCW as i32 {
                            scr[(py as usize) * SCW + px as usize] = idx;
                        }
                    }
                }
            }
        }
        // Blood running down the face
        for i in 0..22 {
            let r = crate::tex::hash(i, (ph / 80) as u32, 33);
            let px0 = ox + ((r % (w as u32)) as i32);
            let py0 = oy + (((r >> 6) % (h as u32)) as i32);
            let len = 6 + ((r >> 3) % 26) as i32;
            for k in 0..len {
                let px = (px0 + if k % 3 == 0 { 1 } else { 0 }) as usize;
                let py = (py0 + k) as usize;
                if py < SCH && px < SCW && py0 + k < oy + h {
                    scr[py * SCW + px] = 3 * 32 + if (r >> 9) % 3 == 0 { C_DBLOOD } else { C_BLOOD };
                }
            }
        }
        // Flash burst
        if (ph / 70) % 4 == 0 {
            for i in (0..SCW * SCH).step_by(3) {
                scr[i] = 7 * 32 + C_BONE;
            }
        }
        font::text_center(&mut self.scr.0, 240, 120, 148, b"DONT LOOK AWAY", 7 * 32 + C_REDD, 1);
    }

    fn draw_dead(&mut self) {
        for p in self.scr.0.iter_mut() {
            *p = 0;
        }
        // Face fading out
        let scale = 4i32;
        let w = SPR_W as i32 * scale;
        let h = SPR_H as i32 * scale;
        let ox = (SCW as i32 - w) / 2;
        let oy = 8;
        for y in 0..h {
            for x in 0..w {
                let c = self.spr.patient[((y / scale) as usize) * SPR_W + (x / scale) as usize];
                if c == TRANSP {
                    continue;
                }
                let idx = 1u8 << 5 | c;
                let px = ox + x;
                let py = oy + y;
                if px >= 0 && py >= 0 && px < SCW as i32 && py < SCH as i32 {
                    self.scr.0[(py as usize) * SCW + px as usize] = idx;
                }
            }
        }
        font::text_center(&mut self.scr.0, 240, 120, 8, b"YOU ARE ONE OF THEM NOW", 7 * 32 + C_BLOOD, 2);
        font::text_center(&mut self.scr.0, 240, 120, 140, b"PRESS START", 6 * 32 + C_GRAY, 1);
    }

    fn draw_win(&mut self) {
        for p in self.scr.0.iter_mut() {
            *p = 0;
        }
        // Dawn: the frame brightens from the top down
        for y in 0..SCH {
            let l = (y as u32 / 22) as u8;
            for x in 0..SCW {
                let i = y * SCW + x;
                self.scr.0[i] = (l.min(5) << 5) | C_CONC;
            }
        }
        font::text_center(&mut self.scr.0, 240, 120, 52, b"YOU ESCAPED", 7 * 32 + C_BONE, 3);
        font::text_center(&mut self.scr.0, 240, 120, 78, b"WARD 7", 7 * 32 + C_LAMP, 2);
        font::text_center(&mut self.scr.0, 240, 120, 100, b"THE NIGHT IS OVER", 6 * 32 + C_GRAY, 1);
        font::text_center(&mut self.scr.0, 240, 120, 130, b"PRESS START", 6 * 32 + C_GRAY, 1);
    }
}

#[allow(clippy::too_many_arguments)]
/// Write one internal pixel as a 2x2 screen block (light LUT + vertical dither).
/// This is the innermost loop of the renderer: it writes straight to the
/// framebuffer and skips an entire compose pass.
#[inline(always)]
unsafe fn blk(scr: *mut u8, lut: &[u8], vig: &[u8], x: usize, y: usize, idx: u8) {
    let vi = (*vig.get_unchecked(y * SW + x) + (y as u8 & 1)) as usize;
    let out = *lut.get_unchecked((if vi > 5 { 5 } else { vi }) * 256 + idx as usize);
    let p = scr.add(y * 2 * SCW + x * 2) as *mut u16;
    p.write_unaligned(out as u16 * 0x0101);
    p.add(SCW / 2).write_unaligned(out as u16 * 0x0101);
}

fn billboard(
    scr: *mut u8,
    lut: &[u8],
    vig: &[u8],
    zbuf: &[i32],
    cone: &[u8],
    atten: &[u8],
    map: &Map,
    sx: i32,
    sy: i32,
    img: &[u8],
    iw: usize,
    ih: usize,
    hh: i32,
    lift: i32,
    min_level: Option<i32>,
    inv: i32,
    fx: i32,
    fy: i32,
    dirx: i32,
    diry: i32,
    hor: i32,
    flick: i32,
    light_on: bool,
    px: i32,
    py: i32,
) {
    let dx = sx - px;
    let dy = sy - py;
    let tx = fmul(inv, fmul(diry, dx) - fmul(dirx, dy));
    let depth = fmul(inv, fmul(-fy, dx) + fmul(fx, dy));
    if depth < FIX / 12 {
        return;
    }
    let screen_x = SW as i32 / 2 + ((SW as i64 / 2) * tx as i64 / depth as i64) as i32;
    let h_px = (((SH as i64 * 65536) / depth as i64) as i32).clamp(1, 4000);
    let s_h = ((h_px as i64 * hh as i64) >> 16).clamp(1, 4000) as i32;
    let s_w = ((s_h as i64 * iw as i64) / ih as i64) as i32;
    let floor_y = hor + ((SH as i64 / 2) * 65536 / depth as i64) as i32;
    let lift_px =
        ((lift as i64 * ((SH as i64 * 65536) / depth as i64)) >> 16) as i32;
    let top = floor_y - s_h - lift_px;
    let x0 = screen_x - s_w / 2;
    let x1 = x0 + s_w;

    let dc = ((depth >> 16) as usize).min(40);
    let at = atten[dc] as i32;
    let cx = ((screen_x.clamp(0, SW as i32 - 1)) as usize).min(SW - 1);
    let beam = if light_on { pct(cone[cx] as i32 * flick) } else { 0 };
    let amb_b = (map.light_at(sx >> 16, sy >> 16) as i32 * 42) / 255;
    let b100 = (beam * at) / 100 + amb_b;
    let mut lv = ((b100 * 4590) >> 16).clamp(0, 7);
    if let Some(m) = min_level {
        if lv < m {
            lv = m;
        }
    }
    let base = (lv as u8) << 5;

    if x1 <= 0 || x0 >= SW as i32 || s_w <= 0 || s_h <= 0 {
        return;
    }
    let xa = x0.max(0);
    let xb = x1.min(SW as i32);
    // Texture coordinates accumulate in Q16 to avoid per-pixel division
    let xstep = ((iw as i32) << 16) / s_w;
    let ystep = ((ih as i32) << 16) / s_h;
    let ya = top.max(0);
    let yb = (top + s_h).min(SH as i32);
    let mut xacc = ((xa - x0) as i32) * xstep;
    for xs in xa..xb {
        let xi = xs as usize;
        xacc += xstep;
        if depth >= zbuf[xi] {
            continue;
        }
        let txp = ((xacc >> 16) as usize).min(iw - 1);
        let mut yacc = ((ya - top) as i32) * ystep;
        for ys in ya..yb {
            let typ = ((yacc >> 16) as usize).min(ih - 1);
            yacc += ystep;
            let c = img[typ * iw + txp];
            if c == TRANSP {
                continue;
            }
            unsafe { blk(scr, lut, vig, xi, ys as usize, base | c); }
        }
    }
}

#[inline]
fn clamp_i32(v: i64) -> i32 {
    if v > i32::MAX as i64 {
        i32::MAX
    } else if v < 0 {
        0
    } else {
        v as i32
    }
}

/// Line-of-sight test by stepped sampling
fn los(map: &Map, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let d2 = ((dx as i64 * dx as i64 + dy as i64 * dy as i64) >> 32) as i32;
    if d2 > 20 * 20 {
        return false;
    }
    let steps = (isqrt(d2.max(0) as u32) * 8).clamp(4, 130);
    for i in 1..steps {
        let t = i as i64;
        let px = x0 as i64 + (dx as i64 * t) / steps as i64;
        let py = y0 as i64 + (dy as i64 * t) / steps as i64;
        if map.solid((px >> 16) as i32, (py >> 16) as i32) {
            return false;
        }
    }
    true
}

/// atan2 (Q16 radians -> angle units, 65536 per full turn)
fn atan2_q(y: i32, x: i32) -> i32 {
    // Cheap approximation: 16-entry table plus linear interpolation
    let (ax, ay) = (x.abs() as i64, y.abs() as i64);
    if ax == 0 && ay == 0 {
        return 0;
    }
    let mut a: i64;
    if ax >= ay {
        a = (ay * 4096) / ax; // 0..4096 (0..45 degrees)
    } else {
        a = 8192 - (ax * 4096) / ay;
    }
    // Quadrant
    if x < 0 {
        a = 16384 - a;
    }
    if y < 0 {
        a = -a;
    }
    let deg = (a * 65536) / 16384;
    (deg as i32) & 0xFFFF
}

