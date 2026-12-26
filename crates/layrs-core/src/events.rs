use crate::tree::{DragInfo, Event, Kind, NodeId, Phase, ROOT};
use crate::Ui;

pub(crate) struct Grab {
    pub id: NodeId,
    start: (f32, f32),
}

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
                self.node(*c).is_some_and(|n| !n.style.hidden && n.kind != Kind::Tip && n.rect.contains(x, y))
            });
            match next {
                Some(child) => current = child,
                None => break,
            }
        }
        path
    }

    fn click_target(&self, path: &[NodeId]) -> Option<NodeId> {
        for (i, id) in path.iter().enumerate().rev() {
            let Some(node) = self.node(*id) else { continue };
            if node.kind == Kind::Layer {
                return (i + 1 == path.len()).then_some(*id);
            }
            if node.clickable && !node.state.disabled {
                return Some(*id);
            }
        }
        None
    }

    pub fn hovered(&self) -> &[NodeId] {
        &self.hovered
    }

    pub fn pointer_moved(&mut self, x: f32, y: f32) {
        self.pointer = Some((x, y));
        if self.scrollbar_drag(x, y) {
            return;
        }
        if self.grab.is_some() {
            self.drag_event(Phase::Move);
            return;
        }
        if self.drag_moved(x, y) {
            return;
        }
        self.mark_moved(x, y);
        self.input_pointer_moved(x, y);
        self.update_hover(x, y);
        self.track_pointer(x, y);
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
        if !on && node.extra.as_ref().is_some_and(|e| e.track) {
            self.events.push(Event::Hover(id, None));
        }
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
        self.settle_history();
        if self.scrollbar_pointer_down() {
            return;
        }
        self.set_keyboard_mode(false);
        self.mute_tip();
        self.dismiss_floats();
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
        let dragged = self.hovered.iter().rev().copied().find(|id| {
            self.node(*id).is_some_and(|n| !n.state.disabled && n.extra.as_ref().is_some_and(|e| e.drag.is_some()))
        });
        if let (Some(id), Some(start)) = (dragged, self.pointer) {
            self.grab = Some(Grab { id, start });
            self.drag_event(Phase::Start);
        }
        if input.is_none() && dragged.is_none() {
            self.start_drag();
            self.start_mark(shift);
        } else {
            self.clear_mark();
        }
    }

    fn track_pointer(&mut self, x: f32, y: f32) {
        for id in self.hovered.clone() {
            if let Some(node) = self.node(id).filter(|n| n.extra.as_ref().is_some_and(|e| e.track)) {
                let r = node.rect;
                self.events.push(Event::Hover(id, Some([x - r.x, y - r.y])));
            }
        }
    }

    fn drag_event(&mut self, phase: Phase) {
        let (Some(grab), Some(at)) = (&self.grab, self.pointer) else { return };
        let Some(node) = self.node(grab.id) else { return };
        let parent = node.parent.and_then(|p| self.node(p)).map_or(node.rect, |p| p.rect);
        let info = DragInfo { at, start: grab.start, rect: node.rect, parent };
        self.events.push(Event::Drag(grab.id, phase, info));
        self.awaiting_reply = true;
    }

    pub fn grabbed(&self) -> Option<NodeId> {
        self.grab.as_ref().map(|g| g.id)
    }

    pub fn pointer_up(&mut self) {
        if self.end_scrollbar_drag() {
            if let Some((x, y)) = self.pointer {
                self.update_hover(x, y);
            }
            return;
        }
        if self.grab.is_some() {
            self.drag_event(Phase::End);
            self.grab = None;
            if let Some((x, y)) = self.pointer {
                self.update_hover(x, y);
            }
        }
        if self.drop_here() {
            return;
        }
        if self.end_mark() && let Some(pressed) = self.press_target.take() {
            self.set_pressed(pressed, false);
            return;
        }
        self.input_pointer_up();
        let Some(pressed) = self.press_target.take() else { return };
        self.set_pressed(pressed, false);
        let Some((x, y)) = self.pointer else { return };
        let path = self.hit_path(x, y);
        if self.click_target(&path) == Some(pressed) {
            let layer = self.node(pressed).is_some_and(|n| n.kind == Kind::Layer);
            self.events.push(if layer { Event::Dismiss(pressed) } else { Event::Click(pressed) });
        }
    }

    pub fn context_origin(&self) -> (f32, f32) {
        self.context_origin
    }

    pub fn pointer(&self) -> Option<(f32, f32)> {
        self.pointer
    }

    pub fn opens_context(&self, id: NodeId) -> bool {
        self.node(id).is_some_and(|n| n.context.unwrap_or(n.kind == Kind::Input) && !n.state.disabled)
    }

    fn context_event(&mut self, id: NodeId) {
        let own = self.node(id).is_some_and(|n| n.context == Some(true));
        self.events.push(if own { Event::Context(id) } else { Event::EditMenu(id) });
    }

    pub fn context_click(&mut self) -> bool {
        let Some((x, y)) = self.pointer else { return false };
        let path = self.hit_path(x, y);
        let selectable = path.last().copied().filter(|id| self.selectable(*id));
        let own = path.iter().rev().copied().find(|id| self.opens_context(*id));
        let Some(id) = own.or(selectable) else { return false };
        self.set_keyboard_mode(false);
        self.mute_tip();
        self.dismiss_floats();
        let input = path.iter().rev().copied().find(|id| self.node(*id).is_some_and(|n| n.kind == Kind::Input));
        if let Some(input) = input {
            self.context_caret(input, x, y);
        } else if let Some(target) = self.click_target(&path).filter(|t| self.focusable(*t)) {
            self.focus(Some(target));
        }
        self.context_origin = (x, y);
        self.context_event(id);
        true
    }

    pub fn context_from_keyboard(&mut self) -> bool {
        self.focused().is_some_and(|id| !self.composing() && self.open_context(id))
    }

    pub fn open_context(&mut self, from: NodeId) -> bool {
        let Some(rect) = self.node(from).map(|n| n.rect) else { return false };
        let mut at = Some(from);
        while let Some(id) = at {
            if self.opens_context(id) {
                let (width, height) = self.size;
                self.context_origin = (rect.x.clamp(0.0, width), (rect.y + rect.h).clamp(0.0, height));
                self.context_event(id);
                return true;
            }
            at = self.node(id).and_then(|n| n.parent);
        }
        false
    }
}
