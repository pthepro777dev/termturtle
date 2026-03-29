use std::{io::{self, Write}, mem, os::windows::raw::HANDLE};
use std::ptr;

use crate::turtler::canvas::Canvas;

#[repr(C)]
struct Coord { x: i16, y: i16 }

#[repr(C)]
struct SmallRect { left: i16, top: i16, right: i16, bottom: i16 }

#[repr(C)]
struct ConsoleScreenBufferInfo {
    size: Coord,
    cursor_pos: Coord,
    attributes: u16,
    window: SmallRect,
    max_window_size: Coord,
}

#[repr(C)]
struct COORD { x: i16, y: i16 }

#[repr(C)]
struct CONSOLE_FONT_INFOEX {
    cbSize: u32,
    nFont: u32,
    dwFontSize: COORD,
    Family: u32,
    FontWeight: u32,
    FaceName: [u16; 32],
}

#[link(name = "user32")]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(nStdHandle: i32) -> *mut std::ffi::c_void;
    fn SetCurrentConsoleFontEx(
        hConsoleOutput: *mut std::ffi::c_void,
        bMaximumWindow: i32,
        lpConsoleCurrentFontEx: *mut CONSOLE_FONT_INFOEX,
    ) -> i32;
    fn GetConsoleScreenBufferInfo(h_console_output: HANDLE, info: *mut ConsoleScreenBufferInfo) -> i32;
    fn GetConsoleMode(hConsoleOutput: *mut std::ffi::c_void, lpMode: *mut u32) -> i32;
    fn SetConsoleMode(hConsoleOutput: *mut std::ffi::c_void, dwMode: u32) -> i32;
    fn GetConsoleWindow() -> *mut std::ffi::c_void;
    fn GetWindowRect(hwnd: *mut std::ffi::c_void, lpRect: *mut SmallRect) -> i32;
}

fn set_font_size(width: u16, height: u16) {
    unsafe {
        let handle = GetStdHandle(-11);
        let mut font_info: CONSOLE_FONT_INFOEX = mem::zeroed();
        font_info.cbSize = mem::size_of::<CONSOLE_FONT_INFOEX>() as u32;
        font_info.dwFontSize.x = width as i16;
        font_info.dwFontSize.y = height as i16;
        font_info.FontWeight = 400;
        let font_name = "Consolas\0".encode_utf16().collect::<Vec<u16>>();
        ptr::copy_nonoverlapping(font_name.as_ptr(), font_info.FaceName.as_mut_ptr(), font_name.len());
        if SetCurrentConsoleFontEx(handle, 0, &mut font_info) == 0 {
            eprintln!("Failed to set font.");
        }
    }
}

pub fn setup(width: u16, height: u16) {
    set_font_size(800 / width, 400 / height);
    unsafe {
        let handle = GetStdHandle(-11);
        let mut mode: u32 = 0;
        GetConsoleMode(handle, &mut mode);
        SetConsoleMode(handle, mode | 0x0004); // ENABLE_VIRTUAL_TERMINAL_PROCESSING
    }
    let rows = height / 2;
    let mut stdout = io::stdout();
    write!(stdout, "\x1b[?25l").unwrap();          // hide cursor
    write!(stdout, "\x1b[2J").unwrap();             // clear screen
    write!(stdout, "\x1b[1;1H").unwrap();           // cursor to top
    write!(stdout, "\x1b[1;{}r", rows).unwrap();   // lock scroll region
    stdout.flush().unwrap();
}

// ── Renderer ─────────────────────────────────────────────────────────────────

pub struct Renderer {
    prev_frame: Vec<(u8, u8, u8, u8, u8, u8)>,
    buf: Vec<u8>,
    width: u32,
    height: u32,
    frame_count: u32,
}

impl Renderer {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            prev_frame: vec![(255, 255, 255, 255, 255, 255); (width * (height / 2)) as usize],
            buf: Vec::with_capacity((width * (height / 2) * 22) as usize),
            width,
            height,
            frame_count: 0,
        }
    }

    pub fn render(&mut self, frame: &[(u8, u8, u8)]) {
        self.frame_count += 1;
        // Full redraw every 8 frames to flush stale diff artifacts from motion
        if self.frame_count % 8 == 0 {
            self.prev_frame.fill((255, 255, 255, 255, 255, 255));
        }

        let stdout = io::stdout();
        let mut out = stdout.lock();
        let rows = self.height / 2;

        self.buf.clear();
        self.buf.extend_from_slice(b"\x1b[1;1H"); // cursor to absolute top

        let mut last_fg: Option<(u8, u8, u8)> = None;
        let mut last_bg: Option<(u8, u8, u8)> = None;

        for y in 0..rows {
            let mut skip_run: u16 = 0;

            for x in 0..self.width {
                let top_idx = (y * 2 * self.width + x) as usize;
                let bot_idx = top_idx + self.width as usize;
                let top = frame[top_idx];
                let bot = frame[bot_idx];
                let cache_idx = (y * self.width + x) as usize;
                let cached = self.prev_frame[cache_idx];

                if cached == (top.0, top.1, top.2, bot.0, bot.1, bot.2) {
                    skip_run += 1;
                    continue;
                }

                if skip_run > 0 {
                    write_cursor_right(&mut self.buf, skip_run);
                    skip_run = 0;
                }

                self.prev_frame[cache_idx] = (top.0, top.1, top.2, bot.0, bot.1, bot.2);

                if last_fg != Some(top) {
                    write_fg(&mut self.buf, top.0, top.1, top.2);
                    last_fg = Some(top);
                }
                if last_bg != Some(bot) {
                    write_bg(&mut self.buf, bot.0, bot.1, bot.2);
                    last_bg = Some(bot);
                }

                // ▀ UTF-8: 0xE2 0x96 0x80
                self.buf.push(0xE2);
                self.buf.push(0x96);
                self.buf.push(0x80);
            }
            self.buf.extend_from_slice(b"\x1b[0m");
            let next_row = y + 2; // +2 because terminal rows are 1-indexed and we're at row y+1
            write_cursor_pos(&mut self.buf, next_row as u16 + 1, 1);
            last_fg = None;
            last_bg = None;
        }

        let _ = out.write_all(&self.buf);
        let _ = out.flush();
    }
    pub fn render_dirty(&mut self, canvas: &mut Canvas) {
        let stdout = io::stdout();
        let mut out = stdout.lock();
        let rows = canvas.height / 2;

        self.buf.clear();

        let mut last_fg: Option<(u8, u8, u8)> = None;
        let mut last_bg: Option<(u8, u8, u8)> = None;

        for y in 0..rows {
            for x in 0..canvas.width {
                let top_idx = (y * 2 * canvas.width + x) as usize;
                let bot_idx = top_idx + canvas.width as usize;

                // Only process if either pixel in the half-block is dirty
                if !canvas.dirty[top_idx] && !canvas.dirty[bot_idx] {
                    continue;
                }

                let top = canvas.pixels[top_idx];
                let bot = canvas.pixels[bot_idx];

                // Position cursor explicitly for each dirty cell
                write_cursor_pos(&mut self.buf, y as u16 + 1, x as u16 + 1);

                if last_fg != Some(top) {
                    write_fg(&mut self.buf, top.0, top.1, top.2);
                    last_fg = Some(top);
                }
                if last_bg != Some(bot) {
                    write_bg(&mut self.buf, bot.0, bot.1, bot.2);
                    last_bg = Some(bot);
                }

                self.buf.push(0xE2);
                self.buf.push(0x96);
                self.buf.push(0x80);

                canvas.dirty[top_idx] = false;
                canvas.dirty[bot_idx] = false;
            }
        }

        self.buf.extend_from_slice(b"\x1b[0m");
        let _ = out.write_all(&self.buf);
        let _ = out.flush();
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────
pub fn get_terminal_size() -> (u32, u32) {
    unsafe {
        let handle = GetStdHandle(-11);
        let mut info: ConsoleScreenBufferInfo = mem::zeroed();
        if GetConsoleScreenBufferInfo(handle, &mut info) != 0 {
            let w = (info.window.right - info.window.left + 1) as u32;
            let h = (info.window.bottom - info.window.top) as u32;
            (w, h * 2) // *2 because half-block gives 2 pixels per row
        } else {
            (505, 298) // fallback
        }
    }
}

#[inline(always)]
fn write_cursor_pos(buf: &mut Vec<u8>, row: u16, col: u16) {
    buf.extend_from_slice(b"\x1b[");
    write_u16(buf, row);
    buf.push(b';');
    write_u16(buf, col);
    buf.push(b'H');
}

#[inline(always)]
fn write_cursor_right(buf: &mut Vec<u8>, n: u16) {
    buf.extend_from_slice(b"\x1b[");
    write_u16(buf, n);
    buf.push(b'C');
}

#[inline(always)]
fn write_fg(buf: &mut Vec<u8>, r: u8, g: u8, b: u8) {
    buf.extend_from_slice(b"\x1b[38;2;");
    write_u8(buf, r); buf.push(b';');
    write_u8(buf, g); buf.push(b';');
    write_u8(buf, b); buf.push(b'm');
}

#[inline(always)]
fn write_bg(buf: &mut Vec<u8>, r: u8, g: u8, b: u8) {
    buf.extend_from_slice(b"\x1b[48;2;");
    write_u8(buf, r); buf.push(b';');
    write_u8(buf, g); buf.push(b';');
    write_u8(buf, b); buf.push(b'm');
}

#[inline(always)]
fn write_u8(buf: &mut Vec<u8>, n: u8) {
    if n >= 100 {
        buf.push(b'0' + n / 100);
        buf.push(b'0' + (n / 10) % 10);
        buf.push(b'0' + n % 10);
    } else if n >= 10 {
        buf.push(b'0' + n / 10);
        buf.push(b'0' + n % 10);
    } else {
        buf.push(b'0' + n);
    }
}

#[inline(always)]
fn write_u16(buf: &mut Vec<u8>, n: u16) {
    if n >= 10000 { buf.push(b'0' + (n / 10000) as u8); }
    if n >= 1000  { buf.push(b'0' + ((n / 1000)  % 10) as u8); }
    if n >= 100   { buf.push(b'0' + ((n / 100)   % 10) as u8); }
    if n >= 10    { buf.push(b'0' + ((n / 10)    % 10) as u8); }
    buf.push(b'0' + (n % 10) as u8);
}