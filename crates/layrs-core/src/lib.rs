mod access;
mod anim;
mod defaults;
mod drag;
mod edit;
mod events;
mod float;
mod history;
mod layout;
mod resize;
mod rich;
mod windows;
mod scroll;
mod tree;
mod vlist;

use layrs_style::{Ctx, Decl, Interaction, Mode, Props, Resolved, Responsive, TextAlign, Theme};
use layrs_text::TextEngine;
use taffy::prelude::*;
use taffy::compute_leaf_layout;
use std::time::Instant;

pub use layrs_style as style;
pub use layrs_text as text;
pub use edit::{Clipboard, CursorShape, Key, Mods, Shortcut, layout_text, line_height, text_offset};
pub use anim::{Leaving, Visual};
pub use scroll::scrollbar;
pub use tree::{
    Access, Command, DragInfo, Drawing, Edit, Event, Extra, Fit, Kind, Live, Node, NodeId, Op, Phase, Picture, Place, Preedit, ROOT,
    Range64, Rect, RichSpan, Role, Rows, Scroller, Shape, Spin, Timeline, next_id,
};

pub struct Ui {
    nodes: Vec<Option<Box<Node>>>,
    taffy: TaffyTree<NodeId>,
    text: TextEngine,
    theme: Theme,
    system_dark: bool,
    size: (f32, f32),
    layout_dirty: bool,
    paint_dirty: bool,
    hovered: Vec<NodeId>,
    press_target: Option<NodeId>,
    pointer: Option<(f32, f32)>,
    focus: edit::Focus,
    events: Vec<Event>,
    scroll_drag: Option<scroll::Drag>,
    awaiting_reply: bool,
    system_timings: (Option<f32>, Option<f32>),
    animations: Vec<NodeId>,
    list_target: Option<vlist::Target>,
    modal_return: Vec<(NodeId, Option<NodeId>)>,
    modal_focus: Option<NodeId>,
    context_origin: (f32, f32),
    grab: Option<events::Grab>,
    tip: float::Tip,
    marked: Option<rich::Marked>,
    carry: Option<drag::Carry>,
    files_over: Option<NodeId>,
}

impl Default for Ui {
    fn default() -> Self {
        Self::new()
    }
}

impl Ui {
    pub fn new() -> Self {
        Self::with_text(TextEngine::new())
    }

    fn with_text(text: TextEngine) -> Self {
        let mut ui = Ui {
            nodes: Vec::new(),
            taffy: TaffyTree::new(),
            text,
            theme: Theme::default(),
            system_dark: false,
            size: (800.0, 600.0),
            layout_dirty: true,
            paint_dirty: true,
            hovered: Vec::new(),
            press_target: None,
            pointer: None,
            focus: Default::default(),
            events: Vec::new(),
            scroll_drag: None,
            awaiting_reply: false,
            system_timings: (None, None),
            animations: Vec::new(),
            list_target: None,
            modal_return: Vec::new(),
            modal_focus: None,
            context_origin: (0.0, 0.0),
            grab: None,
            tip: Default::default(),
            marked: None,
            carry: None,
            files_over: None,
        };
        ui.insert(ROOT, None, None, Kind::Box, defaults::root(), None, false);
        ui
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    pub fn is_dark(&self) -> bool {
        match self.theme.mode {
            Mode::Light => false,
            Mode::Dark => true,
            Mode::System => self.system_dark,
        }
    }

    pub fn set_system_dark(&mut self, dark: bool) {
        if self.system_dark != dark {
            self.system_dark = dark;
            self.restyle_all();
        }
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id as usize)?.as_deref()
    }

    fn node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes.get_mut(id as usize)?.as_deref_mut()
    }

    pub fn needs_paint(&self) -> bool {
        self.paint_dirty || self.layout_dirty
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn mark_painted(&mut self) {
        self.paint_dirty = false;
    }

    fn ctx(&self) -> Ctx<'_> {
        Ctx { theme: &self.theme, dark: self.is_dark(), width: self.size.0 }
    }

    pub fn apply(&mut self, command: Command) {
        match command {
            Command::Create { id, parent, index, kind, decl, text, clickable } => {
                let full = defaults::with_defaults(kind, &decl);
                let parent = parent.unwrap_or(ROOT);
                if matches!(kind, Kind::Layer | Kind::Float | Kind::Tip) {
                    self.insert(id, Some(ROOT), None, kind, full, text, false);
                    if let Some(node) = self.node_mut(id) {
                        node.anchor = Some(parent);
                        node.focusable = false;
                    }
                    if kind != Kind::Tip && self.node(id).is_some_and(|n| !n.style.hidden) {
                        self.layer_toggled(id, true);
                    }
                } else {
                    let index = index.or_else(|| (parent == ROOT).then(|| self.first_layer()).flatten());
                    self.insert(id, Some(parent), index, kind, full, text, clickable);
                }
            }
            Command::SetText { id, text } => {
                let Some(node) = self.node_mut(id) else { return };
                let text = if node.multiline() { edit::unix_lines(&text) } else { text };
                if node.text.as_deref() == Some(text.as_str()) {
                    return;
                }
                let at = text.len();
                let old = node.text.replace(text);
                node.text_layout = None;
                if let Some(extra) = node.extra.as_mut() {
                    extra.spans.clear();
                }
                if let Some(edit) = node.edit.as_mut() {
                    edit.history.replaced(old.as_deref().unwrap_or(""), node.text.as_deref().unwrap_or(""));
                    edit.preedit = None;
                }
                self.forget_mark(id);
                self.rebuild_text(id);
                self.collapse_at(id, at);
            }
            Command::SetPlaceholder { id, text } => {
                if let Some(edit) = self.node_mut(id).and_then(|n| n.edit.as_mut()) {
                    edit.placeholder = text;
                    edit.placeholder_layout = None;
                    self.rebuild_text(id);
                }
            }
            Command::SetSystemTimings { caret_blink, double_click } => {
                self.system_timings = (caret_blink, double_click);
            }
            Command::SetMask { id, mask } => {
                if self.focused() == Some(id) {
                    self.finish_preedit();
                }
                let Some(node) = self.node_mut(id) else { return };
                let Some(edit) = node.edit.as_mut() else { return };
                if edit.mask != mask {
                    edit.mask = mask;
                    edit.history.clear();
                    let at = node.text.as_ref().map_or(0, String::len);
                    self.rebuild_text(id);
                    self.collapse_at(id, at);
                }
            }
            Command::SetRows { id, min, max } => {
                let Some(node) = self.node_mut(id) else { return };
                let Some(edit) = node.edit.as_mut() else { return };
                let min = min.max(1);
                edit.history.clear();
                edit.rows = Some(Rows { min, max: max.max(min) });
                node.scroller.get_or_insert(Scroller { axes: [false, true], ..Default::default() });
                if let Some(text) = node.text.as_mut() {
                    *text = edit::unix_lines(text);
                }
                self.rebuild_text(id);
            }
            Command::SetImage { id, picture } => self.set_picture(id, |node| {
                node.picture_since = picture.is_some().then(Instant::now);
                node.picture = picture;
                node.picture_size = None;
            }),
            Command::SetImageSize { id, size } => self.set_picture(id, |node| node.picture_size = Some(size)),
            Command::SetFit { id, fit } => {
                if let Some(node) = self.node_mut(id) {
                    node.fit = fit;
                    self.paint_dirty = true;
                }
            }
            Command::Focus { id } => self.focus(id),
            Command::SetScrollAxes { id, x, y } => {
                if let Some(sc) = self.node_mut(id).and_then(|n| n.scroller.as_mut()) {
                    sc.axes = [x, y];
                    self.layout_dirty = true;
                }
            }
            Command::ScrollTo { id, x, y } => self.scroll_to(id, x, y),
            Command::ListConfig { id, count, gap, estimate, overscan } => {
                if let Some(list) = self.list_mut(id) {
                    list.configure(count, gap, estimate, overscan);
                    self.layout_dirty = true;
                }
            }
            Command::ListReset { id, count, kept } => {
                if let Some(list) = self.list_mut(id) {
                    list.reset(count, &kept);
                    self.layout_dirty = true;
                }
            }
            Command::ListSlot { id, node, index } => {
                if let Some(list) = self.list_mut(id) {
                    list.slot(node, index);
                    self.layout_dirty = true;
                }
            }
            Command::ListScrollToIndex { id, index } => self.list_scroll_to_index(id, index),
            Command::WatchScroll { id } => {
                if let Some(sc) = self.node_mut(id).and_then(|n| n.scroller.as_mut()) {
                    sc.watched = true;
                }
            }
            Command::SetDecl { id, decl } => {
                if let Some(node) = self.node_mut(id) {
                    node.decl = defaults::with_defaults(node.kind, &decl);
                    self.restyle(id);
                }
            }
            Command::SetDisabled { id, disabled } => {
                if let Some(node) = self.node_mut(id) {
                    node.state.disabled = disabled;
                    self.restyle(id);
                    if disabled && self.focused() == Some(id) {
                        self.focus(None);
                    }
                }
            }
            Command::SetActive { id, active } => {
                if let Some(node) = self.node_mut(id).filter(|n| n.state.active != active) {
                    node.state.active = active;
                    if node.decl.active.is_some() {
                        self.restyle(id);
                    }
                }
            }
            Command::SetArrows { id, on } => {
                if let Some(node) = self.node_mut(id) {
                    node.arrows = on;
                }
            }
            Command::SetContext { id, on } => {
                if let Some(node) = self.node_mut(id) {
                    node.context = Some(on);
                }
            }
            Command::SetAlt { id, text } => self.set_access(id, |a| a.alt = text),
            Command::SetLive { id, live } => self.set_access(id, |a| a.live = live),
            Command::SetRole { id, role } => self.set_access(id, |a| a.role = Some(role)),
            Command::SetRange { id, range } => self.set_access(id, |a| a.range = range),
            Command::SetExpanded { id, expanded } => self.set_access(id, |a| a.expanded = Some(expanded)),
            Command::SetMixed { id, mixed } => self.set_access(id, |a| a.mixed = mixed),
            Command::SetCurrent { id, node } => self.set_access(id, |a| a.current = node),
            Command::SetDrag { id, cursor } => self.set_extra(id, |e| e.drag = Some(cursor)),
            Command::SetKeys { id, keys } => self.set_extra(id, |e| e.keys = keys),
            Command::SetTip { id, text } => self.set_tip(id, text),
            Command::SetFollow { id, source } => {
                self.set_extra(id, |e| e.follow = Some(source));
                self.layout_dirty = true;
            }
            Command::SetPlace { id, place } => {
                self.set_extra(id, |e| e.place = place);
                self.layout_dirty = true;
            }
            Command::SetSpans { id, text, spans } => {
                self.set_extra(id, |e| e.spans = spans);
                if let Some(node) = self.node_mut(id) {
                    node.text = Some(text);
                    self.forget_mark(id);
                    self.rebuild_text(id);
                }
            }
            Command::SetSelectable { id, on } => {
                self.set_extra(id, |e| e.selectable = on);
                self.forget_mark(id);
            }
            Command::SetDrawing { id, ops } => self.set_drawing(id, ops),
            Command::AddWindow { .. } | Command::TitleWindow { .. } | Command::ShowWindow { .. } => {}
            Command::TrackPointer { id } => self.set_extra(id, |e| e.track = true),
            Command::SetSource { id, group } => self.set_extra(id, |e| e.source = group),
            Command::SetTarget { id, group } => self.set_extra(id, |e| e.target = group),
            Command::AcceptFiles { id } => self.set_extra(id, |e| e.files = true),
            Command::SetSpin { id, spin } => {
                self.set_extra(id, |e| e.spin = spin);
                self.paint_dirty = true;
            }
            Command::ListWidth { id } => {
                if let Some(list) = self.list_mut(id) {
                    list.forget_width();
                    self.layout_dirty = true;
                }
            }
            Command::SetFocusable { id, focusable } => {
                if let Some(node) = self.node_mut(id) {
                    node.focusable = focusable;
                    if !focusable && self.focused() == Some(id) {
                        self.focus(None);
                    }
                }
            }
            Command::Remove { id } => self.remove(id),
            Command::Theme(layrs_style::Value::Null) => {
                self.theme = Theme::default();
                self.restyle_all();
            }
            Command::Theme(patch) => {
                if self.theme.apply(&patch).is_ok() {
                    self.restyle_all();
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn insert(
        &mut self,
        id: NodeId,
        parent: Option<NodeId>,
        index: Option<usize>,
        kind: Kind,
        decl: Decl,
        text: Option<String>,
        clickable: bool,
    ) {
        let style = Resolved::new(&decl.effective(Interaction::default()), self.ctx());
        let input = kind == Kind::Input;
        let text = if input || kind == Kind::Image { Some(text.unwrap_or_default()) } else { text };
        let layout_node = if text.is_some() {
            self.taffy.new_leaf_with_context(layout::taffy_style(kind, &style, None), id)
        } else {
            self.taffy.new_leaf(layout::taffy_style(kind, &style, None))
        }
        .expect("taffy node");
        let slot = id as usize;
        if self.nodes.len() <= slot {
            self.nodes.resize_with(slot + 1, || None);
        }
        self.nodes[slot] = Some(Box::new(Node {
            kind,
            parent,
            anchor: None,
            children: Vec::new(),
            decl,
            text,
            clickable,
            arrows: false,
            focusable: true,
            context: None,
            state: Interaction::default(),
            style,
            rect: Rect::default(),
            content: Rect::default(),
            bounds: Rect::default(),
            text_layout: None,
            text_sizes: Default::default(),
            truncated: None,
            edit: input.then(Default::default),
            scroller: matches!(kind, Kind::Scroll | Kind::List)
                .then_some(Scroller { axes: [false, true], watched: kind == Kind::List, ..Default::default() }),
            list: (kind == Kind::List).then(Default::default),
            transition: None,
            leaving: None,
            resize: None,
            layout_node,
            access: None,
            picture: None,
            picture_since: None,
            picture_size: None,
            fit: Fit::default(),
            extra: None,
        }));
        self.rebuild_text(id);
        if let Some(parent) = parent.and_then(|p| self.node_mut(p)) {
            let at = index.unwrap_or(parent.children.len()).min(parent.children.len());
            parent.children.insert(at, id);
            if parent.list.is_none() {
                let parent_layout = parent.layout_node;
                self.taffy.insert_child_at_index(parent_layout, at, layout_node).expect("taffy child");
            }
        }
        self.layout_dirty = true;
        self.enter(id, Instant::now());
    }

    fn first_layer(&self) -> Option<usize> {
        self.node(ROOT)?.children.iter().position(|c| self.node(*c).is_some_and(|n| matches!(n.kind, Kind::Layer | Kind::Float | Kind::Tip)))
    }

    pub fn modal(&self) -> Option<NodeId> {
        self.node(ROOT)?.children.iter().rev().copied().find(|c| {
            self.node(*c).is_some_and(|n| n.kind == Kind::Layer && !n.style.hidden && n.leaving.is_none())
        })
    }

    fn layer_toggled(&mut self, id: NodeId, shown: bool) {
        if shown {
            let previous = self.focused().filter(|f| !self.contains(id, *f));
            self.modal_return.retain(|(layer, _)| *layer != id);
            self.modal_return.push((id, previous));
            self.modal_focus = Some(id);
            return;
        }
        if self.modal_focus == Some(id) {
            self.modal_focus = None;
        }
        let Some(at) = self.modal_return.iter().position(|(layer, _)| *layer == id) else { return };
        let (_, previous) = self.modal_return.remove(at);
        let inside = self.focused().is_some_and(|f| self.contains(id, f));
        if self.focused().is_none() || inside {
            self.focus(previous.filter(|p| self.focusable(*p) && self.shown_in_tree(*p)));
        }
    }

    fn shown_in_tree(&self, mut id: NodeId) -> bool {
        loop {
            let Some(node) = self.node(id) else { return false };
            if node.style.hidden {
                return false;
            }
            match node.parent {
                Some(parent) => id = parent,
                None => return true,
            }
        }
    }

    fn reach_modal_focus(&mut self) {
        let Some(layer) = self.modal_focus.take() else { return };
        if self.top() != Some(layer) || self.focused().is_some_and(|f| self.contains(layer, f)) {
            return;
        }
        let mut order = Vec::new();
        self.collect_focusable(layer, &mut order);
        match order.first() {
            Some(first) => self.focus(Some(*first)),
            None => self.focus(None),
        }
    }

    fn remove(&mut self, id: NodeId) {
        let anchored: Vec<NodeId> = self.node(ROOT).map_or(Vec::new(), |root| {
            root.children.iter().copied().filter(|c| {
                *c != id && self.node(*c).and_then(|n| n.anchor).is_some_and(|a| self.contains(id, a))
            }).collect()
        });
        for layer in anchored {
            self.remove(layer);
        }
        if self.node(id).is_some_and(|n| matches!(n.kind, Kind::Layer | Kind::Float) && !n.style.hidden) {
            self.layer_toggled(id, false);
        }
        if !self.leave(id, Instant::now()) {
            self.remove_now(id);
        }
    }

    fn remove_now(&mut self, id: NodeId) {
        if id == ROOT {
            return;
        }
        let Some(node) = self.nodes.get_mut(id as usize).and_then(Option::take) else {
            return;
        };
        for child in node.children {
            self.remove_now(child);
        }
        let _ = self.taffy.remove(node.layout_node);
        if let Some(parent) = node.parent.and_then(|p| self.node_mut(p)) {
            if let Some(at) = parent.children.iter().rposition(|c| *c == id) {
                parent.children.remove(at);
            }
            if let Some(list) = parent.list.as_mut() {
                list.forget(id);
            }
        }
        self.hovered.retain(|h| *h != id);
        if self.press_target == Some(id) {
            self.press_target = None;
        }
        if self.grab.as_ref().is_some_and(|g| g.id == id) {
            self.grab = None;
        }
        self.forget_mark(id);
        self.forget_focus(id);
        self.modal_return.retain(|(layer, _)| *layer != id);
        if self.scroll_drag.as_ref().is_some_and(|d| d.id == id) {
            self.scroll_drag = None;
        }
        self.layout_dirty = true;
    }

    fn rebuild_text(&mut self, id: NodeId) {
        let Some(node) = self.nodes.get_mut(id as usize).and_then(Option::as_deref_mut) else {
            return;
        };
        let Some(text) = &node.text else { return };
        if matches!(node.kind, Kind::Icon | Kind::Image) {
            let _ = self.taffy.mark_dirty(node.layout_node);
            self.paint_dirty = true;
            return;
        }
        if let Some(edit) = node.edit.as_mut() {
            let mut props = node.style.text.clone();
            props.truncate = !edit.multiline();
            let width = (edit.multiline() && node.content.w > 0.0).then_some(node.content.w);
            let align = if edit.multiline() { props.align } else { TextAlign::Start };
            let shown = edit::edit_text(text, edit);
            edit.field.update(&mut self.text, shown, &props, width, align);
            edit.selection = edit.field.refresh(edit.selection);
            edit.placeholder_layout = edit.placeholder.as_ref().map(|p| {
                let mut l = self.text.build_field(p, &props);
                layrs_text::break_lines(&mut l, width, align);
                l
            });
        } else {
            let spans = node.extra.as_ref().map_or(&[][..], |e| &e.spans);
            node.text_layout = Some(if spans.is_empty() {
                self.text.build(&shown_text(text), &node.style.text)
            } else {
                let mono = &self.theme.mono_font;
                let family = |s: &RichSpan| if s.mono { Some(mono.clone()) } else { s.span.family.clone() };
                let spans: Vec<_> = spans.iter().map(|s| layrs_text::Span { family: family(s), ..s.span.clone() }).collect();
                self.text.build_rich(text, &node.style.text, &spans)
            });
        }
        node.truncated = None;
        node.text_sizes = Default::default();
        let _ = self.taffy.mark_dirty(node.layout_node);
        self.layout_dirty = true;
        self.paint_dirty = true;
    }

    fn truncate_text(&mut self, id: NodeId) {
        let node = self.node(id).unwrap();
        let (Some(text), props, width) = (node.text.as_deref().map(shown_text), node.style.text.clone(), node.content.w)
        else {
            return;
        };
        let mut dots = self.text.build("…", &props);
        dots.break_all_lines(None);
        let room = (width - dots.width()).max(0.0);
        let mut cut = {
            let layout = self.node(id).unwrap().text_layout.as_ref().unwrap();
            layrs_text::parley::Cursor::from_point(layout, room, 0.0).index().min(text.len())
        };
        let layout = loop {
            while !text.is_char_boundary(cut) {
                cut -= 1;
            }
            let mut layout = self.text.build(&format!("{}…", text[..cut].trim_end()), &props);
            layout.break_all_lines(None);
            if layout.width() <= width + 0.5 || cut == 0 {
                break layout;
            }
            cut -= 1;
        };
        self.node_mut(id).unwrap().truncated = Some((width, layout));
    }

    fn set_picture(&mut self, id: NodeId, change: impl FnOnce(&mut Node)) {
        let Some(node) = self.node_mut(id).filter(|n| n.kind == Kind::Image) else { return };
        let before = node.natural();
        change(node);
        let natural = node.natural();
        if before != natural {
            let style = layout::taffy_style(node.kind, &node.style, natural);
            let layout_node = node.layout_node;
            self.taffy.set_style(layout_node, style).expect("taffy style");
            let _ = self.taffy.mark_dirty(layout_node);
            self.layout_dirty = true;
        }
        self.paint_dirty = true;
    }

    fn collapse_at(&mut self, id: NodeId, value_index: usize) {
        let Some(node) = self.node_mut(id) else { return };
        let node_multiline = node.multiline();
        let (Some(edit), Some(value)) = (node.edit.as_mut(), node.text.as_ref()) else { return };
        let at = match edit.mask {
            Some(mask) => value[..value_index].chars().count() * mask.len_utf8(),
            None => value_index,
        };
        edit.selection = edit.field.caret(at).into();
        if !node_multiline || self.focused() == Some(id) {
            self.want_caret(id);
        }
    }

    pub(crate) fn restyle(&mut self, id: NodeId) {
        let Some(node) = self.node(id).filter(|n| n.leaving != Some(Leaving::Remove)) else { return };
        let style = Resolved::new(&self.effective(node), self.ctx());
        if style == node.style {
            return;
        }
        let now = Instant::now();
        let before = node.visual(now);
        let was_hidden = node.style.hidden;
        let spacing = resize::Spacing::of(&node.style);
        let node = self.node_mut(id).unwrap();
        let text_changed = style.text != node.style.text;
        let (kind, natural) = (node.kind, node.natural());
        let layout_changed = layout::taffy_style(kind, &style, natural) != layout::taffy_style(kind, &node.style, natural);
        node.style = style;
        let layout_node = node.layout_node;
        if layout_changed {
            let s = layout::taffy_style(kind, &self.node(id).unwrap().style, natural);
            self.taffy.set_style(layout_node, s).expect("taffy style");
            self.layout_dirty = true;
        }
        if text_changed {
            self.rebuild_text(id);
        }
        let hides = !was_hidden && self.node(id).unwrap().style.hidden;
        let shows = was_hidden && !self.node(id).unwrap().style.hidden;
        self.start_transition(id, before, (was_hidden, spacing, layout_changed), now);
        self.paint_dirty = true;
        if hides && self.focused().is_some_and(|f| self.contains(id, f)) {
            self.focus(None);
        }
        if matches!(kind, Kind::Layer | Kind::Float) && (hides || shows) {
            self.layer_toggled(id, shows);
        }
    }

    pub(crate) fn contains(&self, ancestor: NodeId, mut id: NodeId) -> bool {
        loop {
            if id == ancestor {
                return true;
            }
            match self.node(id).and_then(|n| n.parent) {
                Some(parent) => id = parent,
                None => return false,
            }
        }
    }

    pub(crate) fn effective(&self, node: &Node) -> Props {
        let mut props = node.decl.effective(node.state);
        if node.state.focus_visible && node.kind != Kind::Input && node.decl.focus_visible.is_none() && props.ring.is_none() {
            props.ring = Some(Responsive::One(self.theme.focus_ring.clone()));
        }
        props
    }

    fn restyle_all(&mut self) {
        let ids: Vec<NodeId> = (0..self.nodes.len() as NodeId).filter(|id| self.node(*id).is_some()).collect();
        for id in ids {
            self.restyle(id);
        }
        self.paint_dirty = true;
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        if self.size == (width, height) {
            return;
        }
        let bucket_changed = self.theme.bucket(width) != self.theme.bucket(self.size.0);
        self.size = (width, height);
        if bucket_changed {
            let ids: Vec<NodeId> = (0..self.nodes.len() as NodeId)
                .filter(|id| self.node(*id).is_some_and(|n| n.decl.responsive()))
                .collect();
            for id in ids {
                self.restyle(id);
            }
        }
        self.layout_dirty = true;
    }

    pub fn layout(&mut self) {
        if !self.layout_dirty {
            return;
        }
        let now = Instant::now();
        self.step_resizes(now);
        self.compute_layout();
        if self.measure_resizes(now) | self.fit_floats() {
            self.compute_layout();
        }
        self.layout_dirty = false;
        self.paint_dirty = true;
        self.reach_list_target();
        self.reach_modal_focus();
        if let Some((x, y)) = self.pointer
            && self.scroll_drag.is_none()
        {
            self.update_hover(x, y);
        }
    }

    fn compute_layout(&mut self) {
        let (width, height) = self.size;
        let root = self.node(ROOT).unwrap().layout_node;
        let mut root_style = layout::taffy_style(Kind::Box, &self.node(ROOT).unwrap().style, None);
        root_style.size = Size { width: Dimension::length(width), height: Dimension::length(height) };
        self.taffy.set_style(root, root_style).expect("taffy style");

        let (nodes, engine) = (&mut self.nodes, &mut self.text);
        let input_width = self.theme.input_width;
        let available = Size { width: AvailableSpace::Definite(width), height: AvailableSpace::Definite(height) };
        self.taffy
            .compute_layout_with_measure(root, available, |inputs, _, id, style| {
                let node = id.and_then(|id| nodes.get_mut(*id as usize)).and_then(Option::as_deref_mut);
                compute_leaf_layout(inputs, style, |_, _| 0.0, |known, avail| match node {
                    Some(node) => measure_text(node, engine, known, avail, input_width),
                    None => Size::ZERO,
                })
            })
            .expect("taffy layout");

        self.place(ROOT, 0.0, 0.0);
    }

    fn place(&mut self, id: NodeId, origin_x: f32, origin_y: f32) {
        let Some(node) = self.node(id).filter(|n| n.leaving.is_none() || n.kept_in_layout()) else { return };
        let l = *self.taffy.layout(node.layout_node).expect("layout");
        let mut rect = Rect { x: origin_x + l.location.x, y: origin_y + l.location.y, w: l.size.width, h: l.size.height };
        if matches!(node.kind, Kind::Float | Kind::Tip) {
            (rect.x, rect.y) = self.float_origin(node, rect.w, rect.h);
        }
        let content = Rect {
            x: rect.x + l.padding.left + l.border.left,
            y: rect.y + l.padding.top + l.border.top,
            w: (rect.w - l.padding.left - l.padding.right - l.border.left - l.border.right).max(0.0),
            h: (rect.h - l.padding.top - l.padding.bottom - l.border.top - l.border.bottom).max(0.0),
        };
        let node = self.node_mut(id).unwrap();
        node.rect = rect;
        node.content = content;
        if node.kind == Kind::Canvas {
            let extra = node.extra.get_or_insert_with(Default::default);
            let size = Some([rect.w, rect.h]);
            if extra.size != size {
                extra.size = size;
                self.awaiting_reply = true;
                self.events.push(Event::Size(id, [rect.w, rect.h]));
            }
        }
        let node = self.node_mut(id).unwrap();
        let truncate = node.style.text.truncate;
        let align = node.style.text.align;
        let input = node.edit.is_some();
        let is_list = node.list.is_some();
        let multiline = node.multiline();
        if multiline {
            let node = self.nodes[id as usize].as_deref_mut().unwrap();
            let edit = node.edit.as_mut().unwrap();
            edit.field.fit(&mut self.text, Some(content.w), align);
            if let Some(placeholder) = edit.placeholder_layout.as_mut() {
                layrs_text::break_lines(placeholder, Some(content.w), align);
            }
            edit.selection = edit.field.refresh(edit.selection);
        }
        let node = self.node_mut(id).unwrap();
        if !input {
            node.break_text(if truncate { None } else { Some(content.w + 0.5) }, align);
        }
        let overflows = truncate && !input && node.text_layout.as_ref().is_some_and(|l| l.width() > content.w + 0.5);
        if !overflows {
            node.truncated = None;
        } else if node.truncated.as_ref().is_none_or(|(w, _)| *w != content.w) {
            self.truncate_text(id);
        }
        let node = self.node(id).unwrap();
        let children = node.children.clone();
        if input && !multiline {
            self.reveal_caret(id);
        }
        if is_list {
            self.place_list(id, &l);
            self.node_mut(id).unwrap().bounds = rect;
            return;
        }
        let offset = self.measure_scroll(id, &l);
        if multiline && std::mem::take(&mut self.node_mut(id).unwrap().edit.as_mut().unwrap().reveal) {
            self.reveal_caret(id);
        }
        let mut bounds = rect;
        let clips = self.node(id).is_some_and(|n| n.style.clip || n.scroller.is_some());
        for child in children {
            self.place(child, rect.x - offset[0], rect.y - offset[1]);
            if !clips && let Some(c) = self.node(child).filter(|c| !c.style.hidden || c.leaving.is_some()) {
                bounds = bounds.union(&c.bounds);
            }
        }
        self.node_mut(id).unwrap().bounds = bounds;
    }
}

fn shown_text(text: &str) -> String {
    text.replace('\t', "    ")
}

fn measure_text(node: &mut Node, engine: &mut TextEngine, known: Size<Option<f32>>, avail: Size<AvailableSpace>, input_width: f32) -> Size<f32> {
    if node.kind == Kind::Input {
        let natural = if avail.width == AvailableSpace::MinContent { 0.0 } else { input_width };
        if let Some((edit, rows)) = node.edit.as_mut().and_then(|e| e.rows.map(|r| (e, r))) {
            let row = node.style.text.size * node.style.text.line_height;
            let width = known.width.unwrap_or(natural);
            let height = known.height.unwrap_or_else(|| {
                let text = if rows.max > rows.min { edit.field.height_at(engine, width, row * rows.max as f32) } else { 0.0 };
                text.clamp(row * rows.min as f32, row * rows.max as f32).ceil()
            });
            return Size { width, height };
        }
        return Size {
            width: known.width.unwrap_or(natural),
            height: known.height.unwrap_or(edit::line_height(node).ceil()),
        };
    }
    if node.kind == Kind::Icon {
        let edge = (node.style.text.size * 1.25).round();
        let w = known.width.or(known.height).unwrap_or(edge);
        return Size { width: w, height: known.height.unwrap_or(w) };
    }
    if node.kind == Kind::Image {
        let [w, h] = node.natural().unwrap_or([0.0, 0.0]);
        let ratio = if h > 0.0 { w / h } else { 1.0 };
        let shown = match (known.width, known.height, avail.width) {
            (Some(w), _, _) => w,
            (None, Some(_), _) if w == 0.0 => 0.0,
            (None, Some(h), _) => h * ratio,
            (None, None, AvailableSpace::Definite(room)) => w.min(room),
            _ => w,
        };
        let height = known.height.unwrap_or(if w > 0.0 { shown / ratio } else { 0.0 });
        return Size { width: shown, height };
    }
    if node.text_layout.is_none() {
        return Size::ZERO;
    }
    let truncate = node.style.text.truncate;
    let max = known.width.or(match avail.width {
        AvailableSpace::Definite(w) => Some(w),
        AvailableSpace::MinContent => Some(0.0),
        AvailableSpace::MaxContent => None,
    });
    let (w, h) = node.text_size(if truncate { None } else { max });
    let natural_w = if truncate && avail.width == AvailableSpace::MinContent { 0.0 } else { w.ceil() };
    Size { width: known.width.unwrap_or(natural_w), height: known.height.unwrap_or(h.ceil()) }
}
