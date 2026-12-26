use std::time::{Duration, Instant};

use layrs_core::{Clipboard, Key, Mods, NodeId, Ui};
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
    board: Board,
}

#[pymethods]
impl Headless {
    #[new]
    fn new(width: f32, height: f32) -> Headless {
        let mut ui = Ui::new();
        ui.resize(width, height);
        Headless { ui, board: Board::default() }
    }

    fn sync(&mut self) {
        for command in INBOX.drain() {
            self.ui.apply(command);
        }
        for command in std::mem::take(&mut *PENDING.lock().unwrap()) {
            self.ui.apply(command);
        }
        self.ui.layout();
    }

    fn events(&mut self, py: Python<'_>) -> Vec<PyEvent> {
        self.ui.take_events().into_iter().filter_map(|e| to_event(py, Outgoing::Event(e))).collect()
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

    #[pyo3(signature = (scale=1.0))]
    fn image<'py>(&mut self, py: Python<'py>, scale: f64) -> (u32, u32, Bound<'py, PyBytes>) {
        self.ui.layout();
        let (width, height) = self.rect(0).map_or((1.0, 1.0), |r| (r.2 as f64 * scale, r.3 as f64 * scale));
        let (width, height) = (width.round() as u32, height.round() as u32);
        let mut pixels = vec![0u32; (width * height) as usize];
        let base = self.ui.node(0).map(|n| n.style.bg).unwrap_or_default();
        let later = Instant::now() + Duration::from_secs(5);
        let mut renderer = layrs_render::CpuRenderer::new(width as u16, height as u16);
        renderer.render(&self.ui, scale, layrs_render::peniko_color(base), &mut pixels, true, later);
        let bytes: Vec<u8> = pixels.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
        (width, height, PyBytes::new(py, &bytes))
    }
}
