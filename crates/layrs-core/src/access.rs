use layrs_text::Selection;

use crate::{Access, Event, Kind, NodeId, Ui};

impl Ui {
    pub fn activate(&mut self, id: NodeId) -> bool {
        let Some(node) = self.node(id) else { return false };
        if !node.clickable || node.state.disabled || !node.painted() {
            return false;
        }
        let layer = node.kind == Kind::Layer;
        self.events.push(if layer { Event::Dismiss(id) } else { Event::Click(id) });
        true
    }

    pub fn adjust(&mut self, id: NodeId, value: f64) {
        if self.node(id).is_some_and(|n| !n.state.disabled && n.access.as_ref().is_some_and(|a| a.range.is_some())) {
            self.events.push(Event::Adjust(id, value));
        }
    }

    pub fn can_focus(&self, id: NodeId) -> bool {
        self.focusable(id)
    }

    pub fn focus_from_keyboard(&mut self, id: NodeId) {
        if !self.focusable(id) {
            return;
        }
        self.set_keyboard_mode(true);
        self.focus(Some(id));
        self.scroll_into_view(id);
    }

    pub fn set_value(&mut self, id: NodeId, value: &str) {
        let Some(node) = self.node(id) else { return };
        if node.edit.is_none() || node.state.disabled {
            return;
        }
        if self.focused() == Some(id) {
            self.cancel_preedit();
        }
        let Some(node) = self.node(id) else { return };
        let len = crate::edit::layout_text(node).len();
        let clean = crate::edit::clean_text(node, value);
        self.replace(id, 0..len, &clean);
    }

    pub fn select_text(&mut self, id: NodeId, anchor: usize, focus: usize) {
        if self.node(id).is_none_or(|n| n.edit.is_none()) {
            return;
        }
        self.finish_preedit();
        self.focus_from_keyboard(id);
        self.select_with(id, |_, field| Selection::new(field.caret(anchor), field.caret(focus)));
    }

    pub(crate) fn set_access(&mut self, id: NodeId, f: impl FnOnce(&mut Access)) {
        let Some(node) = self.node_mut(id) else { return };
        let mut access = node.access.take().map_or_else(Access::default, |a| *a);
        f(&mut access);
        node.access = (access != Access::default()).then(|| Box::new(access));
        self.paint_dirty = true;
    }

    pub fn reveal(&mut self, id: NodeId) {
        self.scroll_into_view(id);
    }

    pub fn scroll_node(&mut self, id: NodeId, axis: usize, delta: f32) -> bool {
        let moved = self.shift(id, axis, delta);
        if moved {
            self.reposition();
        }
        moved
    }
}
