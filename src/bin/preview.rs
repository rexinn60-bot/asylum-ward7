//! Desktop preview tool: dumps engine output as PPM files for visual checks.
//! Not part of the GBA build.

use asylum::engine::{Engine, Input, Mode, SCH, SCW};
use asylum::map::{MH, MW};
use asylum::palette::decode;
use std::fs::{create_dir_all, File};
use std::io::Write;

fn save(e: &Engine, name: &str, scale: u32) {
    let w = SCW as u32 * scale;
    let h = SCH as u32 * scale;
    let mut f = File::create(format!("preview/{}.ppm", name)).unwrap();
    write!(f, "P6\n{} {}\n255\n", w, h).unwrap();
    let scr = e.screen();
    let mut buf = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let idx = scr[((y / scale) as usize) * SCW + (x / scale) as usize];
            let (r, g, b) = decode(idx);
            buf.push(r);
            buf.push(g);
            buf.push(b);
        }
    }
    f.write_all(&buf).unwrap();
}

fn shot(e: &mut Engine, name: &str, x: f32, y: f32, deg: f32, light: bool) {
    e.pose(x, y, deg);
    e.light_on = light;
    for _ in 0..12 {
        e.tick(&Input::default(), 16);
    }
    e.render();
    save(e, name, 3);
    println!("shot {}", name);
}

fn main() {
    create_dir_all("preview").unwrap();
    let mut e = Engine::new();
    println!(
        "map ok: items={} enemies={} start={:?} gate={:?}",
        e.map.item_n, e.map.enemy_n, e.map.start, e.map.gate_pos
    );

    // Title screen
    e.render();
    save(&e, "00_title", 3);

    shot(&mut e, "01_cell", 9.5, 12.2, 90.0, true);
    shot(&mut e, "02_cell_dark", 9.5, 12.2, 90.0, false);
    shot(&mut e, "03_hall", 24.5, 6.0, 0.0, true);
    shot(&mut e, "04_corridor", 12.0, 19.0, 355.0, true);
    shot(&mut e, "05_ward", 33.0, 20.5, 0.0, true);
    shot(&mut e, "06_theatre", 10.2, 30.5, 180.0, true);
    shot(&mut e, "07_morgue", 6.0, 42.0, 0.0, true);
    shot(&mut e, "08_courtyard", 28.0, 40.0, 90.0, true);

    // Jump-scare screens
    e.debug_mode(Mode::Scare, 360);
    e.render();
    save(&e, "09_scare", 3);
    e.debug_mode(Mode::Scare, 720);
    e.render();
    save(&e, "10_scare2", 3);
    e.debug_mode(Mode::Dead, 0);
    e.render();
    save(&e, "11_dead", 3);
    e.debug_mode(Mode::Win, 0);
    e.render();
    save(&e, "12_win", 3);

    // Smoke test: render every walkable cell from four directions to catch out-of-bounds raycasts
    let mut n = 0;
    for cy in 0..MW as i32 {
        for cx in 0..MW as i32 {
            if e.map.solid(cx, cy) {
                continue;
            }
            for d in [0.0f32, 90.0, 180.0, 270.0] {
                e.pose(cx as f32 + 0.5, cy as f32 + 0.5, d);
                e.light_on = true;
                e.render();
                n += 1;
            }
        }
    }
    println!("sweep renders: {}", n);
    println!("done");
}
