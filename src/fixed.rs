//! Fixed-point math (Q16).
//!
//! The GBA runs an ARM7TDMI: no FPU, and Thumb mode has no 64-bit multiply, so any
//! `i64` arithmetic is lowered into
//! compiler_builtins software routines costing hundreds of cycles. Everything inside
//! the hot loops therefore sticks to 32-bit math.

pub const FIX: i32 = 1 << 16;

/// Q16 multiply `(a*b)>>16` in pure 32-bit: split a and b into high/low halves, four 32-bit multiplies.
#[inline(always)]
pub fn fmul(a: i32, b: i32) -> i32 {
    let ah = a >> 8;
    let al = a & 0xFF;
    let bh = b >> 8;
    let bl = b & 0xFF;
    ah * bh + ((ah * bl + bh * al) >> 8)
}

/// Q16 divide a / b (slow, do not use it inside a loop)
pub fn fdiv(a: i32, b: i32) -> i32 {
    (((a as i64) << 16) / b as i64) as i32
}

/// Approximate a / 100 for per-pixel brightness (a stays below a few thousand, error < 0.05%)
#[inline(always)]
pub fn pct(a: i32) -> i32 {
    (a * 655) >> 16
}

/// Approximate a * 8 / 100
#[inline(always)]
pub fn pct8(a: i32) -> i32 {
    (a * 5243) >> 16
}

/// Sine. Angle unit: 65536 = one full turn. Returns Q16.
/// Called a few dozen times per frame, so i64 is used to keep it accurate
/// (7th-order Taylor, ~0.04% error at pi/2).
pub fn sin_q(ang: i32) -> i32 {
    let a = (ang & 0xFFFF) as i32;
    // fold into the first quadrant
    let (neg, u) = match a >> 14 {
        0 => (false, a),
        1 => (false, 0x8000 - a),
        2 => (true, a - 0x8000),
        _ => (true, 0x1_0000 - a),
    };
    // t = u * (pi/2) / 16384, in Q16 radians
    let t = ((u as i64) * 102943) >> 14;
    let t2 = (t * t) >> 16;
    let t3 = (t2 * t) >> 16;
    let t5 = (t3 * t2) >> 16;
    let t7 = (t5 * t2) >> 16;
    // sin(t) = t - t^3/6 + t^5/120 - t^7/5040
    let s = (t - t3 / 6 + t5 / 120 - t7 / 5040) as i32;
    if neg {
        -s
    } else {
        s
    }
}

#[inline(always)]
pub fn cos_q(ang: i32) -> i32 {
    sin_q(ang + 0x4000)
}

/// Integer square root, used for distance comparisons
pub fn isqrt(v: u32) -> u32 {
    if v == 0 {
        return 0;
    }
    let mut x = v;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + v / x) / 2;
    }
    x
}
