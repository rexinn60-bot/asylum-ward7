//! ASYLUM WARD 7 - the GBA binary
#![no_std]
#![no_main]

use asylum::engine::{
    Engine, Input, SFX_CLICK, SFX_DOOR, SFX_GATE, SFX_HEART, SFX_PICK, SFX_POWER, SFX_SCREAM,
    SFX_STEP, SFX_WHISPER,
};
use asylum::palette;
use core::arch::global_asm;

// ---------------------------------------------------------------------------
// Cartridge header at 0x08000000, 0xC0 bytes: ARM branch, Nintendo logo, titles
// ---------------------------------------------------------------------------
const LOGO: [u8; 156] = [
    0x24, 0xFF, 0xAE, 0x51, 0x69, 0x9A, 0xA2, 0x21, 0x3D, 0x84, 0x82, 0x0A, 0x84, 0xE4, 0x09,
    0xAD, 0x11, 0x24, 0x8B, 0x98, 0xC0, 0x81, 0x7F, 0x21, 0xA3, 0x52, 0xBE, 0x19, 0x93, 0x09,
    0xCE, 0x20, 0x10, 0x46, 0x4A, 0x4A, 0xF8, 0x27, 0x31, 0xEC, 0x58, 0xC7, 0xE8, 0x33, 0x82,
    0xE3, 0xCE, 0xBF, 0x85, 0xF4, 0xDF, 0x94, 0xCE, 0x4B, 0x09, 0xC1, 0x94, 0x56, 0x8A, 0xC0,
    0x13, 0x72, 0xA7, 0xFC, 0x9F, 0x84, 0x4D, 0x73, 0xA3, 0xCA, 0x9A, 0x61, 0x58, 0x97, 0xA3,
    0x27, 0xFC, 0x03, 0x98, 0x76, 0x23, 0x1D, 0xC7, 0x61, 0x03, 0x04, 0xAE, 0x56, 0xBF, 0x38,
    0x84, 0x00, 0x40, 0xA7, 0x0E, 0xFD, 0xFF, 0x52, 0xFE, 0x03, 0x6F, 0x95, 0x30, 0xF1, 0x97,
    0xFB, 0xC0, 0x85, 0x60, 0xD6, 0x80, 0x25, 0xA9, 0x63, 0xBE, 0x03, 0x01, 0x4E, 0x38, 0xE2,
    0xF9, 0xA2, 0x34, 0xFF, 0xBB, 0x3E, 0x03, 0x44, 0x78, 0x00, 0x90, 0xCB, 0x88, 0x11, 0x3A,
    0x94, 0x65, 0xC0, 0x7C, 0x63, 0x87, 0xF0, 0x3C, 0xAF, 0xD6, 0x25, 0xE4, 0x8B, 0x38, 0x0A,
    0xAC, 0x72, 0x21, 0xD4, 0xF8, 0x07,
];

const fn build_header() -> [u8; 0xC0] {
    let mut h = [0u8; 0xC0];
    // ARM: b 0xC0
    h[0] = 0x2E;
    h[1] = 0x00;
    h[2] = 0x00;
    h[3] = 0xEA;
    let mut i = 0;
    while i < 156 {
        h[4 + i] = LOGO[i];
        i += 1;
    }
    // Game title "ASYLUM7", offset 0xA0, 12 bytes
    h[0xA0] = b'A';
    h[0xA1] = b'S';
    h[0xA2] = b'Y';
    h[0xA3] = b'L';
    h[0xA4] = b'U';
    h[0xA5] = b'M';
    h[0xA6] = b'7';
    // Game code "ASYL", maker "01", fixed 0x96
    h[0xAC] = b'A';
    h[0xAD] = b'S';
    h[0xAE] = b'Y';
    h[0xAF] = b'L';
    h[0xB0] = b'0';
    h[0xB1] = b'1';
    h[0xB2] = 0x96;
    h
}

#[link_section = ".header"]
#[no_mangle]
pub static ROM_HEADER: [u8; 0xC0] = build_header();

// ---------------------------------------------------------------------------
// Startup code: ARM entry point at 0x080000C0, switches to Thumb and calls Rust
// ---------------------------------------------------------------------------
global_asm!(
    r#"
    .section .crt0, "ax"
    .arm
    .global __start
__start:
    @ disable interrupts
    ldr r0, =0x04000208
    mov r1, #0
    strh r1, [r0]
    ldr r0, =0x04000200
    strh r1, [r0]
    @ stack top at the end of IWRAM
    ldr r1, =0x03007F00
    mov sp, r1
    @ copy .data
    ldr r0, =__data_lma
    ldr r1, =__data_start
    ldr r2, =__data_end
1:
    cmp r1, r2
    ldrlo r3, [r0], #4
    strlo r3, [r1], #4
    blo 1b
    @ zero .bss
    ldr r1, =__bss_start
    ldr r2, =__bss_end
    mov r3, #0
2:
    cmp r1, r2
    strlo r3, [r1], #4
    blo 2b
    @ enter the Thumb Rust entry point
    ldr r0, =game_main
    orr r0, r0, #1
    bx r0
"#
);

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

// ---------------------------------------------------------------------------
// MMIO
// ---------------------------------------------------------------------------
const DISPCNT: usize = 0x0400_0000;
const VCOUNT: usize = 0x0400_0006;
const KEYINPUT: usize = 0x0400_0130;
const PAL: usize = 0x0500_0000;
const VRAM: usize = 0x0600_0000;
const TM0_CNT: usize = 0x0400_0100;
const TM0_CTRL: usize = 0x0400_0102;

#[inline(always)]
unsafe fn w16(addr: usize, v: u16) {
    core::ptr::write_volatile(addr as *mut u16, v);
}

#[inline(always)]
unsafe fn r16(addr: usize) -> u16 {
    core::ptr::read_volatile(addr as *const u16)
}

// ---------------------------------------------------------------------------
// Engine storage (EWRAM)
// ---------------------------------------------------------------------------
const ENGINE_SIZE: usize = core::mem::size_of::<Engine>();

#[repr(C, align(8))]
struct EngineStore([u8; ENGINE_SIZE]);

static mut ENGINE_STORE: EngineStore = EngineStore([0u8; ENGINE_SIZE]);

unsafe fn engine_mut() -> &'static mut Engine {
    let p = core::ptr::addr_of_mut!(ENGINE_STORE.0) as *mut Engine;
    &mut *p
}

// ---------------------------------------------------------------------------
// Video
// ---------------------------------------------------------------------------
unsafe fn init_video() {
    // WAITCNT: 3/1 wait states on ROM with prefetch buffer; the reset value 4/2 is too slow
    w16(0x0400_0204, 0x4317);
    w16(DISPCNT, 0x0080); // Force blank
    // Upload the 256-entry palette (8 light levels x 32 colours)
    for bank in 0..8u8 {
        for c in 0..32u8 {
            let i = bank as usize * 32 + c as usize;
            w16(PAL + i * 2, palette::gba_color(bank, c));
        }
    }
    w16(DISPCNT, 0x0404); // Mode4 8bpp + BG2
}

unsafe fn w32(a: usize, v: u32) {
    core::ptr::write_volatile(a as *mut u32, v);
}

unsafe fn r32(a: usize) -> u32 {
    core::ptr::read_volatile(a as *const u32)
}

unsafe fn wait_vblank() {
    while (r16(VCOUNT) & 0xFF) < 160 {}
}

/// Copy the 240x160 8bpp index buffer into the given VRAM page with DMA3.
/// Must be called during VBlank
/// because VRAM is not CPU-writable while the picture is being displayed.
unsafe fn blit(src: &[u8; 240 * 160], page: u16) {
    const DMA3_SAD: usize = 0x0400_00D4;
    const DMA3_DAD: usize = 0x0400_00D8;
    const DMA3_CNT: usize = 0x0400_00DC;
    w32(DMA3_SAD, src.as_ptr() as u32);
    w32(DMA3_DAD, (VRAM + page as usize * 0xA000) as u32);
    // Enable + 32-bit transfer + source/destination increment
    w32(DMA3_CNT, ((240 * 160) / 4) as u32 | 0x8400_0000);
    while r32(DMA3_CNT) & 0x8000_0000 != 0 {}
}

// ---------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------
fn read_input() -> Input {
    let k = unsafe { r16(KEYINPUT) } & 0x03FF;
    let d = !k & 0x03FF;
    Input {
        fwd: d & (1 << 6) != 0,
        back: d & (1 << 7) != 0,
        turn_l: d & (1 << 5) != 0,
        turn_r: d & (1 << 4) != 0,
        strafe_l: d & (1 << 9) != 0,
        strafe_r: d & (1 << 8) != 0,
        use_btn: d & (1 << 0) != 0,
        light: d & (1 << 1) != 0,
        start: d & (1 << 3) != 0,
    }
}

// ---------------------------------------------------------------------------
// Audio (GBA PSG, four channels)
// ---------------------------------------------------------------------------
mod sfx {
    use super::w16;

    const SND1_L: usize = 0x0400_0060;
    const SND1_H: usize = 0x0400_0062;
    const SND1_X: usize = 0x0400_0064;
    const SND2_L: usize = 0x0400_0068;
    const SND2_H: usize = 0x0400_0069;
    const SND2_X: usize = 0x0400_006C;
    const SND4_L: usize = 0x0400_0078;
    const SND4_H: usize = 0x0400_0079;
    const SND4_X: usize = 0x0400_007C;

    pub unsafe fn init() {
        w16(0x0400_0080, 0xF7F7); // PSG volume 7 on both sides, all four channels enabled
        w16(0x0400_0082, 0x0002); // PSG 100%
        w16(0x0400_0084, 0x008F); // Master enable + four channels
    }

    /// Channel 1: continuous low drone for ambience
    pub unsafe fn drone(freq: u16) {
        w16(SND1_L, 0x0000);
        w16(SND1_H, 0x00F8); // volume 15, no decay envelope, duty 0
        w16(SND1_X, freq | 0x8000);
    }

    unsafe fn tone1(freq: u16, vol: u16, decay: u16) {
        w16(SND1_L, 0x0000);
        w16(SND1_H, 0x0080 | 0x3F);
        w16(SND1_H + 2, (vol << 4) | decay);
        w16(SND1_X, freq | 0x8000);
    }

    unsafe fn tone2(freq: u16, vol: u16, decay: u16) {
        w16(SND2_L, 0x0080 | 0x3F);
        w16(SND2_H, (vol << 4) | decay);
        w16(SND2_X, freq | 0x8000);
    }

    unsafe fn noise(rate: u16, vol: u16, decay: u16) {
        w16(SND4_L, 0x003F);
        w16(SND4_H, (vol << 4) | decay);
        w16(SND4_X, rate | 0x8000);
    }

    pub unsafe fn play(code: u8) {
        match code {
            super::SFX_STEP => noise(0x4C, 5, 3),
            super::SFX_PICK => {
                tone2(320, 8, 2);
            }
            super::SFX_DOOR => noise(0x5A, 7, 6),
            super::SFX_SCREAM => {
                noise(0x2B, 13, 3);
                tone1(180, 12, 4);
            }
            super::SFX_HEART => {
                tone2(950, 8, 5);
            }
            super::SFX_CLICK => tone2(120, 6, 2),
            super::SFX_WHISPER => noise(0x6E, 3, 7),
            super::SFX_POWER => {
                tone1(160, 8, 2);
                noise(0x38, 9, 6);
            }
            super::SFX_GATE => {
                tone1(90, 10, 8);
                noise(0x77, 8, 8);
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Main loop
// ---------------------------------------------------------------------------
#[no_mangle]
pub extern "C" fn game_main() -> ! {
    unsafe {
        init_video();
        sfx::init();
        w16(TM0_CTRL, 0x0083);
        let e = engine_mut();
        e.init_at();

        let mut back: u16 = 1;
        let mut tm_prev = r16(TM0_CNT);
        let mut drone_t = 0u32;

        loop {
            let inp = read_input();
            let now = r16(TM0_CNT);
            let mut dt = now.wrapping_sub(tm_prev) as i32 / 16;
            tm_prev = now;
            if dt < 4 {
                dt = 4;
            }
            // Low frame rate: a wider time-step cap keeps movement and timers near real speed
            if dt > 240 {
                dt = 240;
            }

            e.tick(&inp, dt);
            e.render();

            // VRAM is only writable during VBlank: wait for it, then DMA the whole frame
            wait_vblank();
            blit(e.screen(), back);
            w16(DISPCNT, 0x0404 | (back << 4));
            back ^= 1;

            // Sound effect queue
            let mut n = 0;
            loop {
                let c = e.pop_sfx();
                if c == 0 || n > 3 {
                    break;
                }
                sfx::play(c);
                n += 1;
            }

            // Ambient drone: shift the pitch every few seconds
            drone_t += 1;
            if drone_t % 32 == 0 {
                let base = 2450u16;
                let f = base + (drone_t % 7) as u16 * 37;
                sfx::drone(f);
            }
        }
    }
}
