use std::sync::Arc;

use layrs_style::{Color, ColorRef};
use layrs_text::parley::{Cluster, Selection};
use layrs_text::TextLayout;

use crate::tree::{Drawing, Event, Node, NodeId, Op, ROOT, Shape, next_id};
use crate::{Clipboard, Key, Ui, shown_text};

pub(crate) struct Marked {
    node: NodeId,
    selection: Selection,
    dragging: bool,
}

fn marked_text(node: &Node) -> String {
    let text = node.text.as_deref().unwrap_or("");
    if node.extra.as_ref().is_some_and(|e| !e.spans.is_empty()) { text.into() } else { shown_text(text) }
}

impl Ui {
    pub fn color(&self, color: &ColorRef) -> Color {
        match color {
            ColorRef::Rgba(c) => *c,
            ColorRef::Token(name, alpha) => self.theme.color(name, self.is_dark()).unwrap_or_default().with_alpha(*alpha),
        }
    }

    pub(crate) fn set_drawing(&mut self, id: NodeId, mut ops: Vec<Op>) {
        let Some(props) = self.node(id).map(|n| n.style.text.clone()) else { return };
        for op in &mut ops {
            if let Shape::Text { text, size, weight, layout, .. } = &mut op.shape {
                let mut props = props.clone();
                (props.size, props.weight, props.truncate) = (*size, *weight, false);
                let mut made = self.text.build(text, &props);
                made.break_all_lines(None);
                *layout = Some(Box::new(made));
            }
        }
        self.set_extra(id, |e| e.drawing = Some(Arc::new(Drawing { id: next_id(), ops })));
        self.paint_dirty = true;
    }

    pub(crate) fn selectable(&self, id: NodeId) -> bool {
        self.node(id).is_some_and(|n| n.extra.as_ref().is_some_and(|e| e.selectable) && n.text_layout.is_some())
    }

    fn mark_point(&self, id: NodeId) -> Option<(f32, f32, &TextLayout)> {
        let (node, (x, y)) = (self.node(id)?, self.pointer?);
        Some((x - node.content.x, y - node.content.y, node.text_layout.as_ref()?))
    }

    pub(crate) fn start_mark(&mut self, shift: bool) {
        let Some(id) = self.hovered.last().copied().filter(|id| self.selectable(*id)) else {
            self.clear_mark();
            return;
        };
        let count = self.count_click(id);
        let old = self.marked.as_ref().filter(|m| m.node == id && shift).map(|m| m.selection);
        let Some((x, y, layout)) = self.mark_point(id) else { return };
        let selection = match (count, old) {
            (1, Some(old)) => old.refresh(layout).shift_click_extension(layout, x, y),
            (1, None) => Selection::from_point(layout, x, y),
            (2, _) => Selection::word_from_point(layout, x, y),
            _ => Selection::hard_line_from_point(layout, x, y),
        };
        self.marked = Some(Marked { node: id, selection, dragging: true });
        self.paint_dirty = true;
    }

    pub(crate) fn mark_moved(&mut self, _: f32, _: f32) {
        let Some((id, old)) = self.marked.as_ref().filter(|m| m.dragging).map(|m| (m.node, m.selection)) else { return };
        let Some((x, y, layout)) = self.mark_point(id) else { return };
        let new = old.refresh(layout).extend_to_point(layout, x, y);
        self.marked.as_mut().unwrap().selection = new;
        self.paint_dirty = true;
    }

    pub(crate) fn end_mark(&mut self) -> bool {
        let link = self.link_here();
        let marked = self.marked.as_mut().is_some_and(|m| std::mem::take(&mut m.dragging) && !m.selection.is_collapsed());
        if let (false, Some((id, index))) = (marked, link) {
            self.events.push(Event::Link(id, index));
            return true;
        }
        marked
    }

    pub(crate) fn clear_mark(&mut self) {
        self.paint_dirty |= self.marked.take().is_some();
    }

    pub(crate) fn forget_mark(&mut self, id: NodeId) {
        if self.marked.as_ref().is_some_and(|m| m.node == id) {
            self.clear_mark();
        }
    }

    pub fn marked(&self, id: NodeId) -> Option<Selection> {
        let marked = self.marked.as_ref().filter(|m| m.node == id && !m.selection.is_collapsed())?;
        Some(marked.selection.refresh(self.node(id)?.text_layout.as_ref()?))
    }

    pub fn marked_text(&self) -> Option<String> {
        let id = self.marked.as_ref()?.node;
        let range = self.marked(id)?.text_range();
        marked_text(self.node(id)?).get(range).map(str::to_string)
    }

    pub fn mark_all(&mut self, id: NodeId) {
        if !self.selectable(id) {
            return;
        }
        let layout = self.node(id).unwrap().text_layout.as_ref().unwrap();
        let selection = Selection::from_byte_index(layout, 0, Default::default()).move_lines(layout, isize::MAX, true).line_end(layout, true);
        self.marked = Some(Marked { node: id, selection, dragging: false });
        self.paint_dirty = true;
    }

    pub(crate) fn marked_key(&mut self, key: Key, clipboard: &mut dyn Clipboard) -> bool {
        let Key::Char(c) = key else { return false };
        if self.focused().and_then(|id| self.node(id)).is_some_and(|n| n.edit.is_some()) {
            return false;
        }
        match (c.to_ascii_lowercase(), self.marked_text()) {
            ('c', Some(text)) => {
                clipboard.set(&text);
                true
            }
            ('a', _) if self.marked.is_some() => {
                self.mark_all(self.marked.as_ref().unwrap().node);
                true
            }
            _ => false,
        }
    }

    fn link_here(&self) -> Option<(NodeId, usize)> {
        let id = self.hovered.last().copied().filter(|id| *id != ROOT)?;
        let spans = &self.node(id)?.extra.as_ref()?.spans;
        if !spans.iter().any(|s| s.link) {
            return None;
        }
        let (x, y, layout) = self.mark_point(id)?;
        let at = Cluster::from_point_exact(layout, x, y)?.0.text_range().start;
        let index = spans.iter().position(|s| s.link && s.span.range.contains(&at))?;
        Some((id, index))
    }

    pub(crate) fn over_link(&self) -> bool {
        self.link_here().is_some()
    }
}
