// going past the last image
use std::num::NonZeroU32;
use std::rc::Rc;

use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

struct App {
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    img: image::RgbaImage,
    files: Vec<String>,
    index: usize,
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
                        _ => {}
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let size = self.window.as_ref().unwrap().inner_size();
                let surface = self.surface.as_mut().unwrap();
                let w = NonZeroU32::new(size.width).unwrap();
                let h = NonZeroU32::new(size.height).unwrap();
                surface.resize(w, h).unwrap();
                let mut buffer = surface.buffer_mut().unwrap();
                for p in buffer.iter_mut() {
                    *p = 0x00202020;
                }
                let (iw, ih) = (self.img.width(), self.img.height());
                let scale = (size.width as f32 / iw as f32).min(size.height as f32 / ih as f32);
                let dw = (iw as f32 * scale) as u32;
                let dh = (ih as f32 * scale) as u32;
                let (ox, oy) = ((size.width - dw) / 2, (size.height - dh) / 2);
                for y in 0..dh {
                    for x in 0..dw {
                        let sx = ((x as f32 / scale) as u32).min(iw - 1);
                        let sy = ((y as f32 / scale) as u32).min(ih - 1);
                        let px = self.img.get_pixel(sx, sy);
                        let bg = if (x / 8 + y) % 2 == 0 { 0x99 } else { 0x66 };
                        let a = px[3] as u32;
                        let r = (px[0] as u32 * a + bg * (255 - a)) / 255;
                        let g = (px[1] as u32 * a + bg * (255 - a)) / 255;
                        let b = (px[2] as u32 * a + bg * (255 - a)) / 255;
                        buffer[((oy + y) * size.width + ox + x) as usize] =
                            (r << 16) | (g << 8) | b;
                    }
                }
                buffer.present().unwrap();
            }
            _ => {}
        }
    }
}

impl App {
    fn show(&mut self) {
        self.img = load(&self.files[self.index]);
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
    let files = list_files(&args[1..]);
    let event_loop = EventLoop::new().unwrap();
    let img = load(&files[0]);
    let mut app = App {
        window: None,
        surface: None,
        img,
        files,
        index: 0,
    };
    event_loop.run_app(&mut app).unwrap();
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
    let img = load(&files[index]);
    println!("{} {}x{}", files[index], img.width(), img.height());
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

fn load(path: &str) -> image::RgbaImage {
    let t = std::time::Instant::now();
    match image::open(path) {
        Ok(img) => {
            let img = img.to_rgba8();
            eprintln!(
                "load {} ({}x{}) in {:?}",
                path,
                img.width(),
                img.height(),
                t.elapsed()
            );
            img
        }
        Err(e) => {
            eprintln!("can't open {}: {}", path, e);
            image::RgbaImage::new(0, 0)
        }
    }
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
}
