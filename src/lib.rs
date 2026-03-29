use crate::turtler::{canvas::{Canvas, Pixel}, terminal::{Renderer, get_terminal_size}};

mod terminal;
mod canvas;
#[derive(Clone, Copy, Debug)]
pub enum Speed {
    Slowest,  // 1
    Slow,     // 3
    Normal,   // 6
    Fast,     // 10
    Fastest,  // no delay
}

impl Speed {
    fn delay_ms(&self) -> u64 {
        match self {
            Speed::Slowest => 100,
            Speed::Slow    => 40,
            Speed::Normal  => 16,
            Speed::Fast    => 4,
            Speed::Fastest => 0,
        }
    }

    fn per_step(&self) -> bool {
        match self {
            Speed::Fastest => false, // flush per move, not per pixel
            _              => true,
        }
    }
}

pub struct Turtle {
    canvas: Canvas,
    renderer: Renderer,
    x: f64,
    y: f64,
    angle: f64,
    pen_down: bool,
    pen_color: Pixel,
    pen_size: u32,
    speed: Speed,
}

impl Turtle {
    pub fn new() -> Self {
        let (w, h) = get_terminal_size();
        Self::with_size(w, h)
    }

    /// Create turtle with explicit size
    pub fn with_size(width: u32, height: u32) -> Self {
        let mut canvas = Canvas::new(width, height);
        canvas.clear((0, 0, 0));
        let renderer = Renderer::new(width, height);
        let mut t = Self {
            canvas,
            renderer,
            x: width as f64 / 2.0,
            y: height as f64 / 2.0,
            angle: 0.0,
            pen_down: true,
            pen_color: (255, 255, 255),
            pen_size: 1,
            speed: Speed::Normal,
        };
        terminal::setup(width as u16, height as u16 / 2);
        t.flush();
        t
    }

    /// Returns the terminal size in pixels (w, h) — useful for sizing loops
    pub fn max_size() -> (u32, u32) {
        get_terminal_size()
    }

    /// Width of the canvas
    pub fn width(&self) -> u32 { self.canvas.width }

    /// Height of the canvas
    pub fn height(&self) -> u32 { self.canvas.height }

    // ── Speed ─────────────────────────────────────────────────────────────────

    pub fn speed(&mut self, speed: Speed) {
        self.speed = speed;
    }

    // ── Movement ──────────────────────────────────────────────────────────────

    pub fn forward(&mut self, dist: f64) {
        let rad = self.angle.to_radians();
        let nx = self.x + dist * rad.cos();
        let ny = self.y - dist * rad.sin();
        if self.pen_down {
            self.draw_line(self.x, self.y, nx, ny);
        }
        self.x = nx;
        self.y = ny;
        self.flush();
    }

    pub fn backward(&mut self, dist: f64) {
        self.forward(-dist);
    }

    pub fn goto(&mut self, x: f64, y: f64) {
        let sx = self.canvas.width as f64 / 2.0 + x;
        let sy = self.canvas.height as f64 / 2.0 - y;
        if self.pen_down {
            self.draw_line(self.x, self.y, sx, sy);
        }
        self.x = sx;
        self.y = sy;
        self.flush();
    }

    pub fn set_pos(&mut self, x: f64, y: f64) {
        self.goto(x, y);
    }

    pub fn home(&mut self) {
        self.goto(0.0, 0.0);
        self.angle = 90.0;
        self.flush();
    }

    // ── Rotation ──────────────────────────────────────────────────────────────

    pub fn left(&mut self, deg: f64) {
        self.angle = (self.angle + deg) % 360.0;
    }

    pub fn right(&mut self, deg: f64) {
        self.angle = (self.angle - deg).rem_euclid(360.0);
    }

    pub fn set_heading(&mut self, deg: f64) {
        self.angle = deg;
    }

    // ── Pen ───────────────────────────────────────────────────────────────────

    pub fn pen_up(&mut self) {
        self.pen_down = false;
    }

    pub fn pen_down(&mut self) {
        self.pen_down = true;
    }

    pub fn set_color(&mut self, color: Pixel) {
        self.pen_color = color;
    }

    pub fn set_pen_size(&mut self, size: u32) {
        self.pen_size = size.max(1);
    }

    // ── Canvas ops ────────────────────────────────────────────────────────────

    pub fn clear(&mut self) {
        self.canvas.clear((0, 0, 0));
        self.flush();
    }

    pub fn reset(&mut self) {
        let w = self.canvas.width;
        let h = self.canvas.height;
        self.canvas.clear((0, 0, 0));
        self.x = w as f64 / 2.0;
        self.y = h as f64 / 2.0;
        self.angle = 90.0;
        self.pen_down = true;
        self.pen_color = (255, 255, 255);
        self.pen_size = 1;
        self.flush();
    }

    pub fn fill_circle(&mut self, radius: f64) {
        let cx = self.x as i32;
        let cy = self.y as i32;
        let r = radius as i32;
        let color = self.pen_color;
        let w = self.canvas.width as i32;
        let h = self.canvas.height as i32;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r * r {
                    let px = cx + dx;
                    let py = cy + dy;
                    if px >= 0 && px < w && py >= 0 && py < h {
                        let idx = self.canvas.idx(px as u32, py as u32);
                        self.canvas.pixels[idx] = color;
                    }
                }
            }
        }
        self.flush();
    }

    // ── State ─────────────────────────────────────────────────────────────────

    pub fn position(&self) -> (f64, f64) {
        let cx = self.canvas.width as f64 / 2.0;
        let cy = self.canvas.height as f64 / 2.0;
        (self.x - cx, cy - self.y)
    }

    pub fn heading(&self) -> f64 {
        self.angle
    }

    pub fn is_down(&self) -> bool {
        self.pen_down
    }

    // ── Internal ──────────────────────────────────────────────────────────────

    fn flush(&mut self) {
        self.renderer.render_dirty(&mut self.canvas);
        let delay = self.speed.delay_ms();
        if delay > 0 {
            std::thread::sleep(std::time::Duration::from_millis(delay));
        }
    }

    fn draw_line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        let per_step = self.speed.per_step();
        let mut x0 = x0 as i32;
        let mut y0 = y0 as i32;
        let x1 = x1 as i32;
        let y1 = y1 as i32;
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.plot(x0, y0);
            if per_step { self.flush(); }
            if x0 == x1 && y0 == y1 { break; }
            let e2 = 2 * err;
            if e2 >= dy { err += dy; x0 += sx; }
            if e2 <= dx { err += dx; y0 += sy; }
        }
        if !per_step { self.flush(); }
    }

    fn plot(&mut self, x: i32, y: i32) {
        let color = self.pen_color;
        let s = self.pen_size as i32;
        let w = self.canvas.width as i32;
        let h = self.canvas.height as i32;
        let half = s / 2;
        for dy in -half..=half {
            for dx in -half..=half {
                let px = x + dx;
                let py = y + dy;
                if px >= 0 && px < w && py >= 0 && py < h {
                    let idx = self.canvas.idx(px as u32, py as u32);
                    self.canvas.pixels[idx] = color;
                    self.canvas.dirty[idx] = true;
                }
            }
        }
    }
}