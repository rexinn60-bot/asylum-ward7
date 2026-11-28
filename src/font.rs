//! 3x5 pixel font (bit 2 is the leftmost column), drawn into an 8bpp screen buffer.

pub const GW: i32 = 3;
pub const GH: i32 = 5;

#[inline]
fn glyph(c: u8) -> [u8; 5] {
    match c {
        b'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        b'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        b'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        b'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        b'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        b'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        b'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
        b'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        b'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        b'J' => [0b001, 0b001, 0b001, 0b101, 0b011],
        b'K' => [0b101, 0b101, 0b110, 0b101, 0b011],
        b'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        b'M' => [0b101, 0b111, 0b101, 0b101, 0b101],
        b'N' => [0b101, 0b111, 0b111, 0b101, 0b101],
        b'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
        b'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
        b'Q' => [0b010, 0b101, 0b101, 0b011, 0b001],
        b'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        b'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        b'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        b'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        b'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        b'W' => [0b101, 0b101, 0b101, 0b111, 0b111],
        b'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        b'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        b'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        b'0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        b'1' => [0b010, 0b010, 0b110, 0b010, 0b010],
        b'2' => [0b011, 0b001, 0b010, 0b100, 0b111],
        b'3' => [0b110, 0b001, 0b010, 0b001, 0b110],
        b'4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        b'5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        b'6' => [0b011, 0b100, 0b110, 0b101, 0b011],
        b'7' => [0b111, 0b001, 0b010, 0b001, 0b010],
        b'8' => [0b010, 0b101, 0b010, 0b101, 0b010],
        b'9' => [0b011, 0b101, 0b011, 0b001, 0b001],
        b'.' => [0, 0, 0, 0, 0b010],
        b',' => [0, 0, 0, 0b010, 0b010],
        b'/' => [0b001, 0b001, 0b010, 0b100, 0b100],
        b'-' => [0, 0, 0b111, 0, 0],
        b':' => [0b010, 0, 0b010, 0, 0b010],
        b'!' => [0b010, 0b010, 0b010, 0, 0b010],
        b'?' => [0b110, 0b010, 0b010, 0b001, 0b010],
        b'%' => [0b101, 0b001, 0b010, 0b100, 0b101],
        b'+' => [0, 0b010, 0b111, 0b010, 0],
        b'*' => [0b101, 0b010, 0b111, 0b010, 0b101],
        b'x' => [0b101, 0b101, 0b010, 0b101, 0b101],
        b'<' => [0b001, 0b010, 0b100, 0b010, 0b001],
        b'>' => [0b100, 0b010, 0b001, 0b010, 0b100],
        _ => [0, 0, 0, 0, 0],
    }
}

/// Draw text into an 8bpp buffer of the given stride
pub fn text(
    buf: &mut [u8],
    stride: i32,
    x: i32,
    y: i32,
    s: &[u8],
    color: u8,
    scale: i32,
) {
    let mut cx = x;
    for &ch in s {
        if ch == b'\n' {
            continue;
        }
        let g = glyph(ch.to_ascii_uppercase());
        for (row, bits) in g.iter().enumerate() {
            for col in 0..3 {
                if bits & (0b100 >> col) != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = cx + col * scale + sx;
                            let py = y + row as i32 * scale + sy;
                            if px >= 0 && px < stride && py >= 0 && py < buf.len() as i32 / stride {
                                buf[(py * stride + px) as usize] = color;
                            }
                        }
                    }
                }
            }
        }
        cx += (GW + 1) * scale;
    }
}

pub fn text_center(
    buf: &mut [u8],
    stride: i32,
    cx: i32,
    y: i32,
    s: &[u8],
    color: u8,
    scale: i32,
) {
    let w = (s.len() as i32) * (GW + 1) * scale - scale;
    text(buf, stride, cx - w / 2, y, s, color, scale);
}
