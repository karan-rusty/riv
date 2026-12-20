use std::num::NonZeroU32;
use std::rc::Rc;

mod bitmap;
mod bmp;
mod png;
mod ppm;

use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const BAR_H: u32 = 28;

struct App {
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    cur: Loaded,
    scaled: Option<image::RgbaImage>,
    files: Vec<String>,
    index: usize,
    font: fontdue::Font,
    show_bar: bool,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let title = format!("{} - imgview", self.files[self.index]);
        let attrs = Window::default_attributes().with_title(title);
        let window = Rc::new(event_loop.create_window(attrs).unwrap());
        let context = softbuffer::Context::new(window.clone()).unwrap();
        self.surface = Some(softbuffer::Surface::new(&context, window.clone()).unwrap());
        self.window = Some(window);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    match event.logical_key.as_ref() {
                        Key::Named(NamedKey::Escape) | Key::Character("q") => event_loop.exit(),
                        Key::Named(NamedKey::ArrowRight) | Key::Character("n") => {
                            self.index = next(self.index, self.files.len());
                            self.show()
                        }
                        Key::Named(NamedKey::ArrowLeft) | Key::Character("p") => {
                            self.index = prev(self.index, self.files.len());
                            self.show();
                        }
                        Key::Character("i") => {
                            self.show_bar = !self.show_bar;
                            self.window.as_ref().unwrap().request_redraw();
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let t = std::time::Instant::now();
                let size = self.window.as_ref().unwrap().inner_size();
                let surface = self.surface.as_mut().unwrap();
                let w = NonZeroU32::new(size.width).unwrap();
                let h = NonZeroU32::new(size.height).unwrap();
                surface.resize(w, h).unwrap();
                let mut buffer = surface.buffer_mut().unwrap();
                for p in buffer.iter_mut() {
                    *p = 0x00202020;
                }
                let caption = caption(&self.files[self.index]);
                let bar_h = match (self.show_bar, caption.is_some()) {
                    (false, _) => 0,
                    (true, true) => BAR_H + 20,
                    (true, false) => BAR_H,
                };
                let area_h = size.height.saturating_sub(bar_h);
                let (iw, ih) = self.cur.img.dimensions();
                let scale = (size.width as f32 / iw as f32).min(area_h as f32 / ih as f32);
                let dw = (iw as f32 * scale) as u32;
                let dh = (ih as f32 * scale) as u32;
                let (ox, oy) = ((size.width - dw) / 2, (area_h - dh) / 2);
                if self.scaled.as_ref().map(|s| s.dimensions()) != Some((dw, dh)) {
                    self.scaled = Some(if scale < 1.0 {
                        downscale(&self.cur.img, dw, dh)
                    } else {
                        upscale(&self.cur.img, dw, dh)
                    });
                }
                let raw = self.scaled.as_ref().unwrap().as_raw();
                for y in 0..dh {
                    let row = &raw[(y * dw * 4) as usize..];
                    let out = ((oy + y) * size.width + ox) as usize;
                    for x in 0..dw as usize {
                        let px = &row[x * 4..x * 4 + 4];
                        let (mut r, mut g, mut b) = (px[0] as u32, px[1] as u32, px[2] as u32);
                        let a = px[3] as u32;
                        if a != 255 {
                            let bg = if (x / 8 + y as usize / 8) % 2 == 0 {
                                0x99
                            } else {
                                0x66
                            };
                            r = (r * a + bg * (255 - a)) / 255;
                            g = (g * a + bg * (255 - a)) / 255;
                            b = (b * a + bg * (255 - a)) / 255;
                        }
                        buffer[out + x] = (r << 16) | (g << 8) | b;
                    }
                }
                if self.show_bar {
                    let pos = format!("{}/{}", self.index + 1, self.files.len());
                    let pos_w = text_width(&self.font, &pos);
                    let room = size.width as f32 - pos_w - 32.0;
                    let desc = describe(&self.files[self.index], &self.cur);
                    let (w, h) = (size.width, size.height);
                    draw_text(
                        &mut buffer,
                        w,
                        h,
                        &self.font,
                        8,
                        h as i32 - 9,
                        &fit_text(&self.font, &desc, room),
                    );
                    draw_text(
                        &mut buffer,
                        w,
                        h,
                        &self.font,
                        (w as f32 - pos_w) as i32 - 8,
                        h as i32 - 9,
                        &pos,
                    );
                    if let Some(c) = caption {
                        let c = fit_text(&self.font, &c, w as f32 - 16.0);
                        draw_text(&mut buffer, w, h, &self.font, 8, h as i32 - 29, &c);
                    }
                }
                buffer.present().unwrap();
                eprintln!(
                    "redraw {}x{} took {:?}",
                    size.width,
                    size.height,
                    t.elapsed()
                );
            }
            _ => {}
        }
    }
}

impl App {
    fn show(&mut self) {
        self.cur = load(&self.files[self.index]);
        self.scaled = None;
        let window = self.window.as_ref().unwrap();
        window.set_title(&format!("{} - riv", self.files[self.index]));
        window.request_redraw();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1] == "--headless" {
        headless(&args[2..]);
        return;
    }
    if args.len() > 3 && args[1] == "--dump" {
        dump(&args[2], &args[3]);
        return;
    }
    let files = list_files(&args[1..]);
    let event_loop = EventLoop::new().unwrap();
    let cur = load(&files[0]);
    let ttf = include_bytes!("/usr/share/fonts/Adwaita/AdwaitaMono-Bold.ttf");
    let font = fontdue::Font::from_bytes(&ttf[..], fontdue::FontSettings::default()).unwrap();
    let mut app = App {
        window: None,
        surface: None,
        cur,
        scaled: None,
        files,
        index: 0,
        font,
        show_bar: true,
    };
    event_loop.run_app(&mut app).unwrap();
}

fn dump(path: &str, out: &str) {
    let cur = load(path);
    if let Some(e) = cur.error {
        eprintln!("can't open {}: {}", path, e);
        std::process::exit(1);
    }
    let img = cur.img;
    let mut data = format!("P6\n{} {}\n255\n", img.width(), img.height()).into_bytes();
    for px in img.pixels() {
        data.extend_from_slice(&px.0[..3]);
    }
    std::fs::write(out, data).unwrap();
}

fn draw_text(buf: &mut [u32], w: u32, h: u32, font: &fontdue::Font, x: i32, y: i32, text: &str) {
    let mut pen = x as f32;
    for ch in text.chars() {
        let (m, cov) = font.rasterize(ch, 16.0);
        let gx = pen as i32 + m.xmin;
        let gy = y - m.height as i32 - m.ymin;
        for row in 0..m.height {
            for col in 0..m.width {
                let (px, py) = (gx + col as i32, gy + row as i32);
                if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 {
                    continue;
                }
                let a = cov[row * m.width + col] as u32;
                let i = (py as u32 * w + px as u32) as usize;
                let old = buf[i];
                let mix = |s: u32| (((old >> s) & 255) * (255 - a) + 255 * a) / 255;
                buf[i] = (mix(16) << 16) | (mix(8) << 8) | mix(0);
            }
        }
        pen += m.advance_width;
    }
}

fn headless(args: &[String]) {
    let split = args
        .iter()
        .position(|a| a == "--keys")
        .unwrap_or(args.len());
    let files = list_files(&args[..split]);
    let mut index = 0;
    let keys = args.get(split + 1).cloned().unwrap_or_default();
    for k in keys.split_whitespace() {
        match k {
            "n" | "right" => index = next(index, files.len()),
            "p" | "left" => index = prev(index, files.len()),
            _ => panic!("unknow key {k}"),
        }
    }
    let cur = load(&files[index]);
    println!("{}", files[index]);
    let desc = describe(&files[index], &cur);
    println!("{} · {}/{}", desc, index + 1, files.len());
    if let Some(c) = caption(&files[index]) {
        println!("{}", c);
    }
}

fn caption(path: &str) -> Option<String> {
    let text = std::fs::read_to_string(format!("{}.txt", path)).ok()?;
    Some(text.trim().to_string())
}

fn describe(path: &str, cur: &Loaded) -> String {
    let name = std::path::Path::new(path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    if let Some(e) = &cur.error {
        return format!("{} · can't open: {}", name, e,);
    }
    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let size = if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    };
    let (w, h) = cur.img.dimensions();
    format!("{} · {} · {}×{} · {}", name, cur.format, w, h, size,)
}

fn text_width(font: &fontdue::Font, text: &str) -> f32 {
    text.chars()
        .map(|c| font.metrics(c, 16.0).advance_width)
        .sum()
}

fn fit_text(font: &fontdue::Font, text: &str, max_w: f32) -> String {
    if text_width(font, text) <= max_w {
        return text.to_string();
    }
    let mut s = text.to_string();
    while !s.is_empty() && text_width(font, &s) + text_width(font, "…") > max_w {
        s.pop();
    }
    s + "…"
}

fn next(i: usize, len: usize) -> usize {
    (i + 1) % len
}

fn prev(i: usize, len: usize) -> usize {
    (i + len - 1) % len
}

fn list_files(args: &[String]) -> Vec<String> {
    let mut files = Vec::new();
    for arg in args {
        if !std::path::Path::new(arg).is_dir() {
            files.push(arg.to_string());
            continue;
        }
        let mut in_dir = Vec::new();
        for entry in std::fs::read_dir(arg).unwrap() {
            let path = entry.unwrap().path().to_string_lossy().to_string();
            let lower = path.to_lowercase();
            if [".png", ".jpg", ".jpeg", ".bmp", ".ppm"]
                .iter()
                .any(|e| lower.ends_with(e))
            {
                in_dir.push(path);
            }
        }
        in_dir.sort();
        files.extend(in_dir);
    }
    if files.is_empty() {
        eprintln!("usage: riv <images or folders...>\nno images found");
        std::process::exit(1);
    }
    files
}

struct Loaded {
    img: image::RgbaImage,
    format: &'static str,
    error: Option<String>,
}

fn load(path: &str) -> Loaded {
    let t = std::time::Instant::now();
    match decode(path) {
        Ok((img, format)) => {
            eprintln!(
                "loaded {} ({}x{}) in {:?}",
                path,
                img.width(),
                img.height(),
                t.elapsed()
            );
            Loaded {
                img,
                format,
                error: None,
            }
        }
        Err(e) => {
            eprintln!("can't open {}: {}", path, e);
            Loaded {
                img: image::RgbaImage::new(0, 0),
                format: "",
                error: Some(e),
            }
        }
    }
}

fn decode(path: &str) -> Result<(image::RgbaImage, &'static str), String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    match data.get(..2) {
        Some(b"BM") => return Ok((bmp::decode(&data)?.into_rgba_image(), "BMP")),
        Some(b"P3") | Some(b"P6") => return Ok((ppm::decode(&data)?.into_rgba_image(), "PPM")),
        Some(b"\x89P") => return Ok((png::decode(&data)?.into_rgba_image(), "PNG")),
        _ => {}
    }
    if !matches!(image::guess_format(&data), Ok(image::ImageFormat::Jpeg)) {
        return Err("not an image format i know".into());
    }
    let (fmt, name) = (image::ImageFormat::Jpeg, "JPEG");
    let img = image::load_from_memory_with_format(&data, fmt).map_err(|e| e.to_string())?;
    Ok((img.to_rgba8(), name))
}

fn downscale(img: &image::RgbaImage, dw: u32, dh: u32) -> image::RgbaImage {
    let (iw, ih) = (img.width() as usize, img.height() as usize);
    let (dw, dh) = (dw as usize, dh as usize);
    let mut out = image::RgbaImage::new(dw as u32, dh as u32);
    for y in 0..dh {
        let y0 = y * ih / dh;
        let y1 = ((y + 1) * ih / dh).max(y0 + 1);
        for x in 0..dw {
            let x0 = x * iw / dw;
            let x1 = ((x + 1) * iw / dw).max(x0 + 1);
            let mut sum = [0u32; 4];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let p = img.get_pixel(sx as u32, sy as u32);
                    for c in 0..4 {
                        sum[c] += p[c] as u32;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            let px = [sum[0] / n, sum[1] / n, sum[2] / n, sum[3] / n].map(|v| v as u8);
            out.put_pixel(x as u32, y as u32, image::Rgba(px));
        }
    }
    out
}

fn upscale(img: &image::RgbaImage, dw: u32, dh: u32) -> image::RgbaImage {
    let (iw, ih) = (img.width(), img.height());
    if dw >= iw * 4 {
        return nearest(img, dw, dh);
    }
    let mut out = image::RgbaImage::new(dw, dh);
    for y in 0..dh {
        let fy = ((y as f32 + 0.5) * ih as f32 / dh as f32 - 0.5).max(0.0);
        let (y0, ty) = ((fy as u32).min(ih - 1), fy.fract());
        let y1 = (y0 + 1).min(ih - 1);
        for x in 0..dw {
            let fx = ((x as f32 + 0.5) * iw as f32 / dw as f32 - 0.5).max(0.0);
            let (x0, tx) = ((fx as u32).min(iw - 1), fx.fract());
            let x1 = (x0 + 1).min(iw - 1);
            let (a, b) = (img.get_pixel(x0, y0), img.get_pixel(x1, y0));
            let (c, d) = (img.get_pixel(x0, y1), img.get_pixel(x1, y1));
            let mut px = [0u8; 4];
            for i in 0..4 {
                let top = a[i] as f32 * (1.0 - tx) + b[i] as f32 * tx;
                let bot = c[i] as f32 * (1.0 - tx) + d[i] as f32 * tx;
                px[i] = (top * (1.0 - ty) + bot * ty).round() as u8;
            }
            out.put_pixel(x, y, image::Rgba(px));
        }
    }
    out
}

fn nearest(img: &image::RgbaImage, dw: u32, dh: u32) -> image::RgbaImage {
    let (iw, ih) = (img.width(), img.height());
    image::RgbaImage::from_fn(dw, dh, |x, y| *img.get_pixel(x * iw / dw, y * ih / dh))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_both_ways() {
        assert_eq!(next(0, 3), 1);
        assert_eq!(next(2, 3), 0);
        assert_eq!(prev(0, 3), 2);
        assert_eq!(prev(1, 3), 0);
    }

    #[test]
    fn box_filter_averages() {
        let img = image::RgbaImage::from_fn(2, 2, |x, y| {
            let v = if (x + y) % 2 == 0 { 0 } else { 255 };
            image::Rgba([v, v, v, 255])
        });
        assert_eq!(
            downscale(&img, 1, 1).get_pixel(0, 0).0,
            [127, 127, 127, 255]
        );
    }

    #[test]
    fn big_zoom_is_nearest() {
        let img = image::RgbaImage::from_fn(2, 1, |x, _| image::Rgba([x as u8 * 200, 0, 0, 255]));
        let big = upscale(&img, 8, 4);
        assert_eq!(big.get_pixel(3, 0)[0], 0);
        assert_eq!(big.get_pixel(4, 0)[0], 200);
    }
}
