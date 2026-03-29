/// RGB pixel
pub type Pixel = (u8, u8, u8);

/// Raster operation codes (matches GDI DWORD rop values)
#[derive(Clone, Copy, Debug)]
pub enum Rop {
    Blackness,    // 0x00000042 — fill black
    Whiteness,    // 0xFF000000 — fill white
    SrcCopy,      // 0x00CC0020 — dst = src
    SrcAnd,       // 0x008800C6 — dst = src & dst
    SrcOr,        // 0x00EE0086 — dst = src | dst
    SrcXor,       // 0x00660046 — dst = src ^ dst
    SrcInvert,    // 0x00330008 — dst = ~src
    DstInvert,    // 0x00550009 — dst = ~dst
    PatCopy,      // 0x00F00021 — dst = pat
    PatAnd,       // 0x00A000C9 — dst = pat & dst
    PatOr,        // 0x00FA0089 — dst = pat | dst
    PatXor,       // 0x005A0049 — dst = pat ^ dst
}

pub struct Canvas {
    pub pixels: Vec<Pixel>,
    pub dirty: Vec<bool>, // true = changed since last flush
    pub width: u32,
    pub height: u32,
    pub brush: Pixel,
    pub pen_pos: (i32, i32),
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Self {
        let size = (width * height) as usize;
        Self {
            pixels: vec![(0, 0, 0); (width * height) as usize],
            dirty: vec![false; size],
            width,
            height,
            brush: (255, 255, 255),
            pen_pos: (0, 0),
        }
    }

    #[inline(always)]
    pub fn idx(&self, x: u32, y: u32) -> usize {
        (y * self.width + x) as usize
    }

    /// Set brush color (equivalent to CreateSolidBrush + SelectObject)
    pub fn set_brush(&mut self, color: Pixel) {
        self.brush = color;
    }

    /// PatBlt — applies a raster operation over a rectangle using the current brush.
    /// Matches: PatBlt(hdc, x, y, w, h, rop)
    pub fn pat_blt(&mut self, x: i32, y: i32, w: i32, h: i32, rop: Rop) {
        let x0 = x.max(0) as u32;
        let y0 = y.max(0) as u32;
        let x1 = (x + w).max(0).min(self.width as i32) as u32;
        let y1 = (y + h).max(0).min(self.height as i32) as u32;
        let pat = self.brush;

        for py in y0..y1 {
            for px in x0..x1 {
                let i = self.idx(px, py);
                self.pixels[i] = apply_rop_pat(self.pixels[i], pat, rop);
            }
        }
    }

    /// BitBlt — copy/combine a region from src canvas into self.
    /// Matches: BitBlt(hdcDst, dx, dy, w, h, hdcSrc, sx, sy, rop)
    pub fn bit_blt(
        &mut self,
        dst_x: i32, dst_y: i32,
        w: i32, h: i32,
        src: &Canvas,
        src_x: i32, src_y: i32,
        rop: Rop,
    ) {
        for row in 0..h {
            let sy = src_y + row;
            let dy = dst_y + row;
            if sy < 0 || sy >= src.height as i32 { continue; }
            if dy < 0 || dy >= self.height as i32 { continue; }

            for col in 0..w {
                let sx = src_x + col;
                let dx = dst_x + col;
                if sx < 0 || sx >= src.width as i32 { continue; }
                if dx < 0 || dx >= self.width as i32 { continue; }

                let src_px = src.pixels[src.idx(sx as u32, sy as u32)];
                let dst_idx = self.idx(dx as u32, dy as u32);
                self.pixels[dst_idx] = apply_rop_src(self.pixels[dst_idx], src_px, rop);
            }
        }
    }

    /// BitBlt from self into self (region copy within same canvas).
    /// Handles overlapping regions correctly using a temp buffer.
    pub fn bit_blt_self(
        &mut self,
        dst_x: i32, dst_y: i32,
        w: i32, h: i32,
        src_x: i32, src_y: i32,
        rop: Rop,
    ) {
        let mut tmp: Vec<Pixel> = Vec::with_capacity((w * h) as usize);
        for row in 0..h {
            let sy = src_y + row;
            if sy < 0 || sy >= self.height as i32 {
                for _ in 0..w { tmp.push((0, 0, 0)); }
                continue;
            }
            for col in 0..w {
                let sx = src_x + col;
                if sx < 0 || sx >= self.width as i32 {
                    tmp.push((0, 0, 0));
                } else {
                    tmp.push(self.pixels[self.idx(sx as u32, sy as u32)]);
                }
            }
        }

        for row in 0..h {
            let dy = dst_y + row;
            if dy < 0 || dy >= self.height as i32 { continue; }
            for col in 0..w {
                let dx = dst_x + col;
                if dx < 0 || dx >= self.width as i32 { continue; }
                let src_px = tmp[(row * w + col) as usize];
                let dst_idx = self.idx(dx as u32, dy as u32);
                self.pixels[dst_idx] = apply_rop_src(self.pixels[dst_idx], src_px, rop);
            }
        }
    }

    /// Clear entire canvas to a color
    pub fn clear(&mut self, color: Pixel) {
        self.pixels.fill(color);
    }
}

// ── ROP application ───────────────────────────────────────────────────────────

#[inline(always)]
fn apply_rop_src(dst: Pixel, src: Pixel, rop: Rop) -> Pixel {
    match rop {
        Rop::Blackness   => (0, 0, 0),
        Rop::Whiteness   => (255, 255, 255),
        Rop::SrcCopy     => src,
        Rop::SrcAnd      => (dst.0 & src.0, dst.1 & src.1, dst.2 & src.2),
        Rop::SrcOr       => (dst.0 | src.0, dst.1 | src.1, dst.2 | src.2),
        Rop::SrcXor      => (dst.0 ^ src.0, dst.1 ^ src.1, dst.2 ^ src.2),
        Rop::SrcInvert   => (!src.0, !src.1, !src.2),
        Rop::DstInvert   => (!dst.0, !dst.1, !dst.2),
        Rop::PatCopy     => dst,
        Rop::PatAnd      => dst,
        Rop::PatOr       => dst,
        Rop::PatXor      => dst,
    }
}

#[inline(always)]
fn apply_rop_pat(dst: Pixel, pat: Pixel, rop: Rop) -> Pixel {
    match rop {
        Rop::Blackness   => (0, 0, 0),
        Rop::Whiteness   => (255, 255, 255),
        Rop::PatCopy     => pat,
        Rop::PatAnd      => (dst.0 & pat.0, dst.1 & pat.1, dst.2 & pat.2),
        Rop::PatOr       => (dst.0 | pat.0, dst.1 | pat.1, dst.2 | pat.2),
        Rop::PatXor      => (dst.0 ^ pat.0, dst.1 ^ pat.1, dst.2 ^ pat.2),
        Rop::DstInvert   => (!dst.0, !dst.1, !dst.2),
        Rop::SrcCopy     => dst,
        Rop::SrcAnd      => dst,
        Rop::SrcOr       => dst,
        Rop::SrcXor      => dst,
        Rop::SrcInvert   => dst,
    }
}