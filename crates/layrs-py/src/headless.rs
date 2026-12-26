use std::time::{Duration, Instant};

use layrs_core::{Clipboard, Command, Key, Mods, NodeId, ROOT, Ui};
use layrs_platform::Outgoing;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::{INBOX, PENDING, PyEvent, to_event};

#[derive(Default)]
struct Board(Option<String>);

impl Clipboard for Board {
    fn get(&mut self) -> Option<String> {
        self.0.clone()
    }

    fn set(&mut self, text: &str) {
        self.0 = Some(text.into());
    }
}

#[pyclass(unsendable)]
pub struct Headless {
    ui: Ui,
    key: NodeId,
    others: Vec<(NodeId, Ui)>,
    windows: Vec<(NodeId, String, bool)>,
    size: (f32, f32),
    born: Instant,
    board: Board,
}

impl Headless {
    fn each(&mut self) -> impl Iterator<Item = (NodeId, &mut Ui)> {
        std::iter::once((self.key, &mut self.ui)).chain(self.others.iter_mut().map(|(key, ui)| (*key, ui)))
    }

    fn route(&mut self, command: Command) {
        match command {
            Command::AddWindow { id, title, .. } => {
                let mut ui = self.ui.sibling();
                ui.resize(self.size.0, self.size.1);
                self.others.push((id, ui));
                self.windows.push((id, title, false));
            }
            Command::TitleWindow { id, title } => self.windows.iter_mut().filter(|w| w.0 == id).for_each(|w| w.1 = title.clone()),
            Command::ShowWindow { id, on } => self.windows.iter_mut().filter(|w| w.0 == id).for_each(|w| w.2 = on),
            Command::Remove { id } if self.windows.iter().any(|w| w.0 == id) => {
                if self.key == id {
                    self.enter(ROOT);
                }
                self.others.retain(|(key, _)| *key != id);
                self.windows.retain(|w| w.0 != id);
            }
            command => match command.target() {
                None => self.each().for_each(|(_, ui)| ui.apply(command.clone())),
                Some(id) => {
                    let owner = self.each().find(|(key, ui)| *key == id || id != ROOT && ui.node(id).is_some()).map_or(ROOT, |w| w.0);
                    if let Some((_, ui)) = self.each().find(|(key, _)| *key == owner) {
                        ui.apply(command.inside(owner));
                    }
                }
            },
        }
    }
}

#[pymethods]
impl Headless {
    #[new]
    fn new(width: f32, height: f32) -> Headless {
        let mut ui = Ui::new();
        ui.resize(width, height);
        Headless { ui, key: ROOT, others: Vec::new(), windows: Vec::new(), size: (width, height), born: Instant::now(), board: Board::default() }
    }

    #[pyo3(signature = (id=0))]
    fn enter(&mut self, id: NodeId) {
        if let Some(at) = self.others.iter().position(|(key, _)| *key == id) {
            std::mem::swap(&mut self.ui, &mut self.others[at].1);
            std::mem::swap(&mut self.key, &mut self.others[at].0);
        }
    }

    fn windows(&self) -> Vec<(NodeId, String, bool)> {
        self.windows.clone()
    }

    fn sync(&mut self) {
        for command in INBOX.drain() {
            self.route(command);
        }
        for command in std::mem::take(&mut *PENDING.lock().unwrap()) {
            self.route(command);
        }
        self.each().for_each(|(_, ui)| ui.layout());
    }

    fn events(&mut self, py: Python<'_>) -> Vec<PyEvent> {
        let found: Vec<_> = self.each().flat_map(|(_, ui)| ui.take_events()).collect();
        found.into_iter().filter_map(|e| to_event(py, Outgoing::Event(e))).collect()
    }

    fn pointer(&mut self, x: f32, y: f32) {
        self.ui.pointer_moved(x, y);
    }

    fn press(&mut self) {
        self.ui.pointer_down(false);
    }

    fn release(&mut self) {
        self.ui.pointer_up();
    }

    fn wheel(&mut self, dx: f32, dy: f32) {
        self.ui.scroll_by(dx, dy);
    }

    fn key(&mut self, name: &str) -> PyResult<()> {
        let mut parts: Vec<&str> = name.split('+').collect();
        let last = parts.pop().unwrap_or("");
        let control = parts.contains(&"Ctrl");
        let mods = Mods { shift: parts.contains(&"Shift"), alt: parts.contains(&"Alt"), control, command: control, word: control };
        let key = match last {
            "Left" => Key::Left,
            "Right" => Key::Right,
            "Up" => Key::Up,
            "Down" => Key::Down,
            "Home" => Key::Home,
            "End" => Key::End,
            "Backspace" => Key::Backspace,
            "Delete" => Key::Delete,
            "Enter" => Key::Enter,
            "Tab" => Key::Tab,
            "Escape" => Key::Escape,
            "Space" => Key::Space,
            "PageUp" => Key::PageUp,
            "PageDown" => Key::PageDown,
            f if f.len() > 1 && f.starts_with('F') => Key::F(f[1..].parse()?),
            c => Key::Char(c.chars().next().unwrap_or(' ')),
        };
        if !self.ui.key_down(key, mods, &mut self.board)
            && let (Key::Char(c), false) = (key, control)
        {
            self.ui.insert_text(&c.to_string());
        }
        self.ui.key_up(key);
        Ok(())
    }

    fn context(&mut self) {
        self.ui.context_click();
    }

    fn clipboard(&self) -> Option<String> {
        self.board.0.clone()
    }

    fn marked(&self) -> Option<String> {
        self.ui.marked_text()
    }

    fn files(&mut self, paths: Vec<String>) {
        let at = self.ui.pointer();
        self.ui.files_moved(at);
        self.ui.files_dropped(at, paths);
    }

    fn wait(&mut self, seconds: f64) {
        self.ui.tick(Instant::now());
        self.ui.tick(Instant::now() + Duration::from_secs_f64(seconds));
        self.ui.layout();
    }

    fn rect(&self, id: NodeId) -> Option<(f32, f32, f32, f32)> {
        self.ui.node(id).filter(|n| n.painted()).map(|n| (n.rect.x, n.rect.y, n.rect.w, n.rect.h))
    }

    fn focused(&self) -> Option<NodeId> {
        self.ui.focused()
    }

    #[pyo3(signature = (id=0))]
    fn texts(&self, id: NodeId) -> Vec<(NodeId, String)> {
        let mut found = Vec::new();
        let mut pending = vec![id];
        while let Some(id) = pending.pop() {
            let Some(node) = self.ui.node(id).filter(|n| n.painted() && n.leaving.is_none()) else { continue };
            if let Some(text) = &node.text {
                found.push((id, text.clone()));
            }
            pending.extend(node.children.iter().rev());
        }
        found
    }

    #[pyo3(signature = (scale=1.0, at=None))]
    fn image<'py>(&mut self, py: Python<'py>, scale: f64, at: Option<f64>) -> (u32, u32, Bound<'py, PyBytes>) {
        self.ui.layout();
        let (width, height) = self.rect(0).map_or((1.0, 1.0), |r| (r.2 as f64 * scale, r.3 as f64 * scale));
        let (width, height) = (width.round() as u32, height.round() as u32);
        let mut pixels = vec![0u32; (width * height) as usize];
        let base = self.ui.node(0).map(|n| n.style.bg).unwrap_or_default();
        let later = at.map_or_else(|| Instant::now() + Duration::from_secs(5), |s| self.born + Duration::from_secs_f64(s));
        let mut renderer = layrs_render::CpuRenderer::new(width as u16, height as u16);
        renderer.render(&self.ui, scale, layrs_render::peniko_color(base), &mut pixels, true, later);
        let bytes: Vec<u8> = pixels.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
        (width, height, PyBytes::new(py, &bytes))
    }
}
