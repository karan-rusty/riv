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

fn main() {
    let event_loop = EventLoop::new().unwrap();
    let arg = std::env::args()
        .nth(1)
        .expect("usage: riv <image or folder>");
    let mut files = Vec::new();
    if std::path::Path::new(&arg).is_dir() {
        for entry in std::fs::read_dir(&arg).unwrap() {
            files.push(entry.unwrap().path().to_string_lossy().to_string());
        }
    } else {
        files.push(arg);
    }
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

fn load(path: &str) -> image::RgbaImage {
    let t = std::time::Instant::now();
    let img = image::open(path).unwrap().to_rgba8();
    eprintln!(
        "loaded {} ({}x{}) in {:?}",
        path,
        img.width(),
        img.height(),
        t.elapsed()
    );
    img
}
