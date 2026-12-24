use super::assets::RgbaImage;

/// Orientation when blitting a 64x64 pet sprite (upright or rotated 90° onto a vertical screen wall).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpriteOrientation {
    Upright { flip_x: bool },
    /// Crawling UP the left screen edge: feet (row 61) pressed 0 px flush against left edge, head UP.
    ClimbLeftWall,
    /// Crawling UP the right screen edge: feet (row 61) pressed 0 px flush against right edge, head UP.
    ClimbRightWall,
}

/// Premultiplied BGRA pixel surface directly compatible with Win32 `UpdateLayeredWindow`.
pub struct PremulBgraCanvas<'a> {
    pub width: i32,
    pub height: i32,
    pub dpi_scale: f64,
    pub pixels: &'a mut [u8],
}

impl<'a> PremulBgraCanvas<'a> {
    pub fn clear(&mut self) {
        self.pixels.fill(0);
    }

    #[inline]
    fn scale_px(&self, v: f64) -> i32 {
        (v * self.dpi_scale).round() as i32
    }

    /// Blends one non-premultiplied RGBA pixel `(r, g, b, a)` over the premultiplied BGRA target.
    #[inline]
    pub fn blend_phys_pixel(&mut self, x: i32, y: i32, r: u8, g: u8, b: u8, a: u8) {
        if a == 0 || x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let idx = ((y * self.width + x) * 4) as usize;
        if a == 255 {
            self.pixels[idx] = b;
            self.pixels[idx + 1] = g;
            self.pixels[idx + 2] = r;
            self.pixels[idx + 3] = 255;
            return;
        }
        let sa = a as u16;
        let sb = (b as u16 * sa + 127) / 255;
        let sg = (g as u16 * sa + 127) / 255;
        let sr = (r as u16 * sa + 127) / 255;
        let inv_a = 255 - sa;

        let db = self.pixels[idx] as u16;
        let dg = self.pixels[idx + 1] as u16;
        let dr = self.pixels[idx + 2] as u16;
        let da = self.pixels[idx + 3] as u16;

        self.pixels[idx] = (sb + (db * inv_a + 127) / 255).min(255) as u8;
        self.pixels[idx + 1] = (sg + (dg * inv_a + 127) / 255).min(255) as u8;
        self.pixels[idx + 2] = (sr + (dr * inv_a + 127) / 255).min(255) as u8;
        self.pixels[idx + 3] = (sa + (da * inv_a + 127) / 255).min(255) as u8;
    }

    /// Fills a logical rectangle in crisp physical pixel boundaries.
    pub fn fill_rect_logical(&mut self, x: f64, y: f64, w: f64, h: f64, rgb: (u8, u8, u8)) {
        let x0 = self.scale_px(x).max(0);
        let y0 = self.scale_px(y).max(0);
        let x1 = self.scale_px(x + w).min(self.width);
        let y1 = self.scale_px(y + h).min(self.height);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (r, g, b) = rgb;
        for py in y0..y1 {
            let row = (py * self.width) as usize;
            for px in x0..x1 {
                let idx = (row + px as usize) * 4;
                self.pixels[idx] = b;
                self.pixels[idx + 1] = g;
                self.pixels[idx + 2] = r;
                self.pixels[idx + 3] = 255;
            }
        }
    }

    /// Draws an inset logical border of thickness `border` around `(x, y, w, h)`.
    pub fn stroke_rect_logical(
        &mut self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        border: f64,
        rgb: (u8, u8, u8),
    ) {
        self.fill_rect_logical(x, y, w, border, rgb);
        self.fill_rect_logical(x, y + h - border, w, border, rgb);
        self.fill_rect_logical(x, y, border, h, rgb);
        self.fill_rect_logical(x + w - border, y, border, h, rgb);
    }

    /// Nearest-neighbor blits an RGBA sprite into an exact physical rect `(dst_x, dst_y, dst_w, dst_h)`.
    pub fn blit_nearest_phys(
        &mut self,
        src: &RgbaImage,
        dst_x: i32,
        dst_y: i32,
        dst_w: i32,
        dst_h: i32,
        flip_x: bool,
    ) {
        self.blit_nearest_oriented_phys(
            src,
            dst_x,
            dst_y,
            dst_w,
            dst_h,
            SpriteOrientation::Upright { flip_x },
        );
    }

    /// Nearest-neighbor blits an RGBA sprite upright or rotated 90° onto the left/right screen edge.
    pub fn blit_nearest_oriented_phys(
        &mut self,
        src: &RgbaImage,
        dst_x: i32,
        dst_y: i32,
        dst_w: i32,
        dst_h: i32,
        orientation: SpriteOrientation,
    ) {
        if dst_w <= 0 || dst_h <= 0 || src.width == 0 || src.height == 0 {
            return;
        }
        let min_x = dst_x.max(0);
        let min_y = dst_y.max(0);
        let max_x = (dst_x + dst_w).min(self.width);
        let max_y = (dst_y + dst_h).min(self.height);
        if max_x <= min_x || max_y <= min_y {
            return;
        }

        let sw = src.width as i32;
        let sh = src.height as i32;

        for py in min_y..max_y {
            let dy = py - dst_y;
            let uy = ((dy * sh) / dst_h).clamp(0, sh - 1);
            for px in min_x..max_x {
                let dx = px - dst_x;
                let ux = ((dx * sw) / dst_w).clamp(0, sw - 1);
                let (sx, sy) = match orientation {
                    SpriteOrientation::Upright { flip_x: false } => (ux, uy),
                    SpriteOrientation::Upright { flip_x: true } => (sw - 1 - ux, uy),
                    SpriteOrientation::ClimbRightWall => (sw - 1 - uy, ux),
                    SpriteOrientation::ClimbLeftWall => (sw - 1 - uy, sh - 1 - ux),
                };
                let si = (sy as usize * src.width + sx as usize) * 4;
                let a = src.data[si + 3];
                if a == 0 {
                    continue;
                }
                self.blend_phys_pixel(
                    px,
                    py,
                    src.data[si],
                    src.data[si + 1],
                    src.data[si + 2],
                    a,
                );
            }
        }
    }

    /// Nearest-neighbor blits an RGBA sprite into a logical rectangle.
    pub fn blit_nearest_logical(
        &mut self,
        src: &RgbaImage,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        flip_x: bool,
    ) {
        let x0 = self.scale_px(x);
        let y0 = self.scale_px(y);
        let x1 = self.scale_px(x + w);
        let y1 = self.scale_px(y + h);
        self.blit_nearest_phys(src, x0, y0, x1 - x0, y1 - y0, flip_x);
    }
}
