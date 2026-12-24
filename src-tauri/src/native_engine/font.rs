use super::canvas::PremulBgraCanvas;

/// Crisp 5x7 pixel-art bitmap glyphs for minimal menu UI ("SETTING", "PET", "SIZE", "1", "2", "3", "S", "M", "L").
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        ':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '&' => [0b01100, 0b10010, 0b10100, 0b01000, 0b10101, 0b10010, 0b01101],
        '(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        ')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        _ => [0; 7],
    }
}

pub fn measure_text_logical(text: &str, px_size: f64) -> (f64, f64) {
    let count = text.chars().count();
    if count == 0 {
        return (0.0, 0.0);
    }
    let w = (count as f64 * 6.0 - 1.0) * px_size;
    let h = 7.0 * px_size;
    (w, h)
}

pub fn draw_text_logical(
    canvas: &mut PremulBgraCanvas<'_>,
    text: &str,
    x: f64,
    y: f64,
    px_size: f64,
    rgb: (u8, u8, u8),
) {
    let mut cursor_x = x;
    for ch in text.chars() {
        let rows = glyph_5x7(ch);
        for (ry, &bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits & (1 << (4 - rx))) != 0 {
                    canvas.fill_rect_logical(
                        cursor_x + rx as f64 * px_size,
                        y + ry as f64 * px_size,
                        px_size,
                        px_size,
                        rgb,
                    );
                }
            }
        }
        cursor_x += 6.0 * px_size;
    }
}

/// Draws crisp 10x10 pixel-art gear icon at `(x, y)` with logical unit `unit`.
pub fn draw_gear_icon(
    canvas: &mut PremulBgraCanvas<'_>,
    x: f64,
    y: f64,
    unit: f64,
    fg: (u8, u8, u8),
    hole: (u8, u8, u8),
) {
    const PATTERN: [&str; 10] = [
        "....##....",
        ".##.##.##.",
        ".########.",
        "..######..",
        "####..####",
        "####..####",
        "..######..",
        ".########.",
        ".##.##.##.",
        "....##....",
    ];
    for (ry, row) in PATTERN.iter().enumerate() {
        for (rx, ch) in row.chars().enumerate() {
            if ch == '#' {
                canvas.fill_rect_logical(x + rx as f64 * unit, y + ry as f64 * unit, unit, unit, fg);
            }
        }
    }
    canvas.fill_rect_logical(x + 4.0 * unit, y + 4.0 * unit, 2.0 * unit, 2.0 * unit, hole);
}

/// Draws crisp 8x8 pixel-art left arrow at `(x, y)` with logical unit `unit`.
pub fn draw_back_arrow(
    canvas: &mut PremulBgraCanvas<'_>,
    x: f64,
    y: f64,
    unit: f64,
    fg: (u8, u8, u8),
) {
    const PATTERN: [&str; 8] = [
        "........",
        "...#....",
        "..#.....",
        ".######.",
        ".######.",
        "..#.....",
        "...#....",
        "........",
    ];
    for (ry, row) in PATTERN.iter().enumerate() {
        for (rx, ch) in row.chars().enumerate() {
            if ch == '#' {
                canvas.fill_rect_logical(x + rx as f64 * unit, y + ry as f64 * unit, unit, unit, fg);
            }
        }
    }
}

/// Draws a cute 9x9 pixel-art pink-glazed donut/treat icon for the Toss Treat button!
pub fn draw_treat_icon(canvas: &mut PremulBgraCanvas<'_>, x: f64, y: f64, unit: f64) {
    const OUTLINE: (u8, u8, u8) = (0x3B, 0x23, 0x14);
    const DOUGH: (u8, u8, u8) = (0xDF, 0xA2, 0x5B);
    const GLAZE: (u8, u8, u8) = (0xF0, 0x7A, 0x94);
    const SPRINKLE: (u8, u8, u8) = (0xFF, 0xE5, 0x7F);
    const PATTERN: [&str; 9] = [
        "..#####..",
        ".#GGSGG#.",
        "#GGGGGGG#",
        "#GG###GG#",
        "#GD#.#DG#",
        "#DD###DD#",
        "#DDDDDDD#",
        ".#DDDDD#.",
        "..#####..",
    ];
    for (ry, row) in PATTERN.iter().enumerate() {
        for (rx, ch) in row.chars().enumerate() {
            let col = match ch {
                '#' => OUTLINE,
                'G' => GLAZE,
                'S' => SPRINKLE,
                'D' => DOUGH,
                _ => continue,
            };
            canvas.fill_rect_logical(x + rx as f64 * unit, y + ry as f64 * unit, unit, unit, col);
        }
    }
}

/// Draws a floating chunky pixel-art heart emote (`9x8` art pixels) above a pet's head!
pub fn draw_heart_emote(canvas: &mut PremulBgraCanvas<'_>, cx_phys: i32, cy_phys: i32, unit_phys: i32) {
    const OUTLINE: (u8, u8, u8) = (0x3B, 0x23, 0x14);
    const HEART: (u8, u8, u8) = (0xEB, 0x5A, 0x72);
    const SHINE: (u8, u8, u8) = (0xFF, 0xD8, 0xDF);
    const PATTERN: [&str; 8] = [
        ".##...##.",
        "#HR#.#RR#",
        "#RSR#RRR#",
        "#RRRRRRR#",
        ".#RRRRR#.",
        "..#RRR#..",
        "...#R#...",
        "....#....",
    ];
    let u = unit_phys.max(2);
    let x0 = cx_phys - (9 * u) / 2;
    let y0 = cy_phys - (8 * u) / 2;
    for (ry, row) in PATTERN.iter().enumerate() {
        for (rx, ch) in row.chars().enumerate() {
            let (r, g, b) = match ch {
                '#' => OUTLINE,
                'R' => HEART,
                'H' | 'S' => SHINE,
                _ => continue,
            };
            let px0 = x0 + rx as i32 * u;
            let py0 = y0 + ry as i32 * u;
            for py in py0..(py0 + u) {
                for px in px0..(px0 + u) {
                    canvas.blend_phys_pixel(px, py, r, g, b, 255);
                }
            }
        }
    }
}
