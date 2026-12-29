use std::num::NonZeroU32;
use std::rc::Rc;

use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use crate::bitmap::Bitmap;
use crate::load::{Loaded, load};
use crate::{files, info, render, scale};

pub struct App {
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    cur: Loaded,
    scaled: Option<Bitmap>,
    files: Vec<String>,
    index: usize,
    show_bar: bool,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let title = format!("{} - riv", self.files[self.index]);
        let attrs = Window::default_attributes().with_title(title);
        let window = Rc::new(event_loop.create_window(attrs).unwrap());
        let context = softbuffer::Context::new(window.clone()).unwrap();
        self.surface = Some(softbuffer::Surface::new(&context, window.clone()).unwrap());
        self.window = Some(window);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.key(event.logical_key.as_ref(), event_loop)
            }
            WindowEvent::RedrawRequested => self.redraw(),
            _ => {}
        }
    }
}

impl App {
    pub fn new(files: Vec<String>, cur: Loaded) -> App {
        App {
            window: None,
            surface: None,
            cur,
            scaled: None,
            files,
            index: 0,
            show_bar: true,
        }
    }
    fn key(&mut self, key: Key<&str>, event_loop: &ActiveEventLoop) {
        match key {
            Key::Named(NamedKey::Escape) | Key::Character("q") => event_loop.exit(),
            Key::Named(NamedKey::ArrowRight) | Key::Character("n") => {
                self.index = files::next(self.index, self.files.len());
                self.show();
            }
            Key::Named(NamedKey::ArrowLeft) | Key::Character("p") => {
                self.index = files::prev(self.index, self.files.len());
                self.show();
            }
            Key::Character("i") => {
                self.show_bar = !self.show_bar;
                self.window.as_ref().unwrap().request_redraw();
            }
            _ => {}
        }
    }

    fn show(&mut self) {
        self.cur = load(&self.files[self.index]);
        self.scaled = None;
        let window = self.window.as_ref().unwrap();
        window.set_title(&format!("{} - riv", self.files[self.index]));
        window.request_redraw();
    }

    fn redraw(&mut self) {
        let size = self.window.as_ref().unwrap().inner_size();
        let surface = self.surface.as_mut().unwrap();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return;
        };
        surface.resize(w, h).unwrap();
        let mut buffer = surface.buffer_mut().unwrap();
        buffer.fill(render::BACKGROUND);
        let bar = self.show_bar.then(|| render::Bar {
            desc: info::describe(&self.files[self.index], &self.cur),
            pos: format!("{}/{}", self.index + 1, self.files.len()),
            caption: info::caption(&self.files[self.index]),
        });
        let area_h = size
            .height
            .saturating_sub(bar.as_ref().map_or(0, |b| b.height()));
        let img = &self.cur.img;
        let (dw, dh) = scale::fit(img.width, img.height, size.width, area_h);
        let (ox, oy) = ((size.width - dw) / 2, (area_h - dh) / 2);
        if self.scaled.as_ref().map(|s| (s.width, s.height)) != Some((dw, dh)) {
            self.scaled = Some(scale::resize(img, dw, dh));
        }
        render::image(
            &mut buffer,
            size.width,
            self.scaled.as_ref().unwrap(),
            ox,
            oy,
        );
        if let Some(bar) = &bar {
            render::bar(&mut buffer, size.width, size.height, bar);
        }
        buffer.present().unwrap();
    }
}
