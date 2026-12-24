use crate::tree::{Event, Kind, NodeId, ROOT};
use crate::Ui;

impl Ui {
    pub fn hit_path(&self, x: f32, y: f32) -> Vec<NodeId> {
        let mut path = Vec::new();
        let mut current = ROOT;
        loop {
            let Some(node) = self.node(current) else { break };
            if node.style.hidden || !node.rect.contains(x, y) {
                break;
            }
            path.push(current);
            let next = node.children.iter().rev().copied().find(|c| {
                self.node(*c).is_some_and(|n| !n.style.hidden && n.rect.contains(x, y))
            });
            match next {
                Some(child) => current = child,
                None => break,
            }
        }
        path
    }

    fn click_target(&self, path: &[NodeId]) -> Option<NodeId> {
        path.iter().rev().copied().find(|id| self.node(*id).is_some_and(|n| n.clickable && !n.state.disabled))
    }

    pub fn hovered(&self) -> &[NodeId] {
        &self.hovered
    }

    pub fn pointer_moved(&mut self, x: f32, y: f32) {
        self.pointer = Some((x, y));
        if self.scrollbar_drag(x, y) {
            return;
        }
        self.input_pointer_moved(x, y);
        self.update_hover(x, y);
    }

    pub(crate) fn update_hover(&mut self, x: f32, y: f32) {
        let path = self.hit_path(x, y);
        if path == self.hovered {
            return;
        }
        let previous = std::mem::replace(&mut self.hovered, path.clone());
        for id in previous.iter().filter(|id| !path.contains(id)) {
            self.set_hover(*id, false);
        }
        for id in path.iter().filter(|id| !previous.contains(id)) {
            self.set_hover(*id, true);
        }
    }

    pub fn pointer_left(&mut self) {
        self.pointer = None;
        for id in std::mem::take(&mut self.hovered) {
            self.set_hover(id, false);
        }
    }

    fn set_hover(&mut self, id: NodeId, on: bool) {
        let Some(node) = self.node_mut(id) else { return };
        node.state.hovered = on;
        let (scroller, styled) = (node.scroller.is_some(), node.decl.hover.is_some());
        self.paint_dirty |= scroller;
        if styled {
            self.restyle(id);
        }
    }

    pub(crate) fn set_pressed(&mut self, id: NodeId, on: bool) {
        if let Some(node) = self.node_mut(id) {
            node.state.pressed = on;
            if node.decl.pressed.is_some() {
                self.restyle(id);
            }
        }
    }

    pub fn pointer_down(&mut self, shift: bool) {
        if self.scrollbar_pointer_down() {
            return;
        }
        self.set_keyboard_mode(false);
        let input = self.hovered.iter().rev().copied().find(|id| self.node(*id).is_some_and(|n| n.kind == Kind::Input));
        let target = self.click_target(&self.hovered);
        match input {
            Some(_) => self.input_pointer_down(input, shift),
            None if target.is_none_or(|t| self.focusable(t)) => self.focus(target),
            None => {}
        }
        self.press_target = target;
        if let Some(id) = target {
            self.set_pressed(id, true);
        }
    }

    pub fn pointer_up(&mut self) {
        if self.end_scrollbar_drag() {
            if let Some((x, y)) = self.pointer {
                self.update_hover(x, y);
            }
            return;
        }
        self.input_pointer_up();
        let Some(pressed) = self.press_target.take() else { return };
        self.set_pressed(pressed, false);
        let Some((x, y)) = self.pointer else { return };
        let path = self.hit_path(x, y);
        if self.click_target(&path) == Some(pressed) {
            self.events.push(Event::Click(pressed));
        }
    }
}
