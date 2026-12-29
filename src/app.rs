use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

use crate::App;
use crate::files;
use crate::load::load;

impl App {
    pub fn key(&mut self, key: Key<&str>, event_loop: &ActiveEventLoop) {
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
}
