use super::canvas::PremulBgraCanvas;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToyKind {
    // Row 1: Snacks (Makanan)
    Donut,
    Cookie,
    Apple,
    // Row 2: Toys (Mainan)
    Ball,
    Yarn,
    Star,
}

impl ToyKind {
    pub const ALL: [ToyKind; 6] = [
        ToyKind::Donut,
        ToyKind::Cookie,
        ToyKind::Apple,
        ToyKind::Ball,
        ToyKind::Yarn,
        ToyKind::Star,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ToyKind::Donut => "DONUT",
            ToyKind::Cookie => "COOKIE",
            ToyKind::Apple => "APPLE",
            ToyKind::Ball => "BALL",
            ToyKind::Yarn => "YARN BALL",
            ToyKind::Star => "STAR TOY",
        }
    }

    pub fn tray_label(self) -> &'static str {
        match self {
            ToyKind::Donut => "Donut (Snack)",
            ToyKind::Cookie => "Cookie (Snack)",
            ToyKind::Apple => "Apple (Snack)",
            ToyKind::Ball => "Beach Ball (Toy)",
            ToyKind::Yarn => "Yarn Ball (Toy)",
            ToyKind::Star => "Star (Toy)",
        }
    }
}

/// Shared crisp 12x12 pixel-art renderer for all 6 snacks & toys (used on Windows & macOS!).
pub fn draw_toy_art(
    canvas: &mut PremulBgraCanvas<'_>,
    kind: ToyKind,
    ox: f64,
    oy: f64,
    unit: f64,
) {
    let pattern: [&str; 12] = match kind {
        ToyKind::Donut => [
            "....####....",
            "..##GGSG##..",
            ".#GGGGGGGG#.",
            ".#GGSGGGGG#.",
            "#GGG####GGG#",
            "#GG#....#GG#",
            "#DD#....#DD#",
            "#DDD####DDD#",
            ".#DDDDDDDD#.",
            ".#DDDDDDDD#.",
            "..##DDDD##..",
            "....####....",
        ],
        ToyKind::Cookie => [
            "....####....",
            "..##CCCC##..",
            ".#CCKCCCCC#.",
            ".#CCCCCCCC#.",
            "#CCCCCKCCCC#",
            "#CCKCCCCCCC#",
            "#CCCCCCCCKC#",
            "#CCCCCKCCCC#",
            ".#CCKCCCCC#.",
            ".#CCCCCCCC#.",
            "..##CCCC##..",
            "....####....",
        ],
        ToyKind::Apple => [
            ".....##LL...",
            "....#L#LL#..",
            "..###L####..",
            ".#RRPRRRRR#.",
            "#RRPPRRRRRR#",
            "#RRRRRRRRRR#",
            "#RRRRRRRRRR#",
            "#RRRRRRRRRA#",
            ".#RRRRRRAA#.",
            ".#RRRRRRAA#.",
            "..##RR#AA#..",
            "....##.##...",
        ],
        ToyKind::Ball => [
            "....####....",
            "..##RRRR##..",
            ".#RRWRRRRR#.",
            ".#RWWWRRRR#.",
            "#RRRRRRRRRR#",
            "#WWWWWWWWWW#",
            "#WWWWWWWWWW#",
            "#BBBBBBBBBB#",
            ".#BBBBBBBB#.",
            ".#BBBBBBBB#.",
            "..##BBBB##..",
            "....####....",
        ],
        ToyKind::Yarn => [
            "....####....",
            "..##YYYY##..",
            ".#YYZYYYYY#.",
            ".#YZYYYYZY#.",
            "#YYYYZYYYYZ#",
            "#YYZYYYYZYY#",
            "#ZYYYYZYYYY#",
            "#YYYYZYYYY##",
            ".#YZYYYYZY.#",
            ".#YYYYZYY#Y#",
            "..##YYYY##.#",
            "....####....",
        ],
        ToyKind::Star => [
            ".....##.....",
            "....#SS#....",
            "....#WS#....",
            ".####SS####.",
            "#SSSWSSSSSS#",
            ".#SSSSSSSS#.",
            "..#SSSSSS#..",
            "..#SSOOSS#..",
            ".#SS#..#SS#.",
            ".#SO#..#OS#.",
            "..##....##..",
            "............",
        ],
    };

    for (ry, row) in pattern.iter().enumerate() {
        for (rx, ch) in row.chars().enumerate() {
            let col = match ch {
                '#' => (0x3B, 0x23, 0x14),
                'G' => (0xF0, 0x7A, 0x94),
                'S' => (0xFF, 0xDF, 0x64),
                'O' => (0xE0, 0x9F, 0x36),
                'D' => (0xDF, 0xA2, 0x5B),
                'R' => (0xE3, 0x4B, 0x4B),
                'A' => (0xB3, 0x2E, 0x33),
                'P' => (0xF8, 0x8F, 0x8A),
                'L' => (0x5B, 0xB8, 0x4B),
                'W' => (0xFF, 0xF6, 0xE5),
                'B' => (0x5E, 0xA6, 0xE0),
                'C' => (0xD9, 0x9B, 0x52),
                'K' => (0x5C, 0x35, 0x1E),
                'Y' => (0xEA, 0x6F, 0x82),
                'Z' => (0xB9, 0x44, 0x58),
                _ => continue,
            };
            canvas.fill_rect_logical(ox + rx as f64 * unit, oy + ry as f64 * unit, unit, unit, col);
        }
    }
}
