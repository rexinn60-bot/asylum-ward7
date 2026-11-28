//! ASYLUM WARD 7 - shared engine, no_std, used by both the GBA build and the desktop preview
#![no_std]
#![allow(clippy::needless_range_loop)]

pub mod engine;
pub mod fixed;
pub mod font;
pub mod map;
pub mod palette;
pub mod tex;
