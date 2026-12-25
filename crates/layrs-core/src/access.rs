use crate::{Event, Kind, NodeId, Ui};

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
        let len = crate::edit::layout_text(node).len();
        let clean: String = value.chars().filter(|c| !c.is_control()).collect();
        self.replace(id, 0..len, &clean);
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
