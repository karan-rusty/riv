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
                            self.index = (self.index + 1) % self.files.len();
                            self.show()
                        }
                        Key::Named(NamedKey::ArrowLeft) | Key::Character("p") => {
                            self.index = (self.index + self.files.len() - 1) % self.files.len();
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
                for y in 0..self.img.height().min(size.height) {
                    for x in 0..self.img.width().min(size.width) {
                        let px = self.img.get_pixel(x, y);
                        let bg = if (x / 8 + y) % 2 == 0 { 0x99 } else { 0x66 };
                        let a = px[3] as u32;
                        let r = (px[0] as u32 * a + bg * (255 - a)) / 255;
                        let g = (px[1] as u32 * a + bg * (255 - a)) / 255;
                        let b = (px[2] as u32 * a + bg * (255 - a)) / 255;
                        buffer[(y * size.width + x) as usize] = (r << 16) | (g << 8) | b;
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
    let event_loop = EventLoop::new().unwrap();
    let files = list_files(args.get(1).expect("usage: riv <image or folder>"));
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
    let files = list_files(args.get(1).expect("usage: riv <image or folder>"));
    let mut index = 0;
    let keys = if args.len() > 2 && args[1] == "--keys" {
        args[2].clone()
    } else {
        String::new()
    };

    for k in keys.split_whitespace() {
        match k {
            "n" | "right" => index = (index + 1) % files.len(),
            "p" | "left" => index = (index + files.len() - 1) % files.len(),
            _ => panic!("unknow key {k}"),
        }
    }
    let img = load(&files[index]);
    println!("{} {}x{}", files[index], img.width(), img.height());
}

fn list_files(arg: &str) -> Vec<String> {
    let mut files = Vec::new();
    if std::path::Path::new(arg).is_dir() {
        for entry in std::fs::read_dir(arg).unwrap() {
            let path = entry.unwrap().path().to_string_lossy().to_string();
            let lower = path.to_lowercase();
            if [".png", ".jpg", ".jpeg", ".bmp", ".ppm"]
                .iter()
                .any(|e| lower.ends_with(e))
            {
                files.push(path);
            }
        }
        files.sort();
    } else {
        files.push(arg.to_string());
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
