use accesskit::{
    Action, ActionData, ActionRequest, Live as AccessLive, Node as Access, NodeId as Id, Rect as Bounds, Role, TextPosition,
    TextDirection, TextSelection, TreeId, TreeInfo, TreeUpdate,
};
use layrs_core::text::parley::{Affinity, Cursor};
use layrs_core::{Kind, Live, Node, NodeId, ROOT, Rect, Ui};

const RUN: NodeId = 1 << 60;

pub(crate) fn tree(ui: &Ui, title: &str, scale: f64) -> TreeUpdate {
    let mut b = Builder { ui, scale, nodes: Vec::new(), row: None };
    b.visit(ROOT, false, &mut Vec::new());
    if let Some((_, root)) = b.nodes.iter_mut().find(|(id, _)| id.0 == ROOT) {
        root.set_label(title);
    }
    let focus = ui.focused().filter(|f| b.nodes.iter().any(|(id, _)| id.0 == *f)).unwrap_or(ROOT);
    let mut info = TreeInfo::new(Id(ROOT));
    info.toolkit_name = Some("Layrs".into());
    info.toolkit_version = Some(env!("CARGO_PKG_VERSION").into());
    TreeUpdate { nodes: b.nodes, tree: Some(info), tree_id: TreeId::ROOT, focus: Id(focus) }
}

pub(crate) fn act(ui: &mut Ui, request: ActionRequest) {
    let id = request.target_node.0 & !RUN;
    let value = match &request.data {
        Some(ActionData::Value(v)) => Some(v.clone()),
        _ => None,
    };
    match request.action {
        Action::Click => {
            ui.activate(id);
        }
        Action::Focus => ui.focus_from_keyboard(id),
        Action::Blur if ui.focused() == Some(id) => ui.focus(None),
        Action::SetValue => {
            if let Some(v) = value {
                ui.set_value(id, &v);
            }
        }
        Action::ReplaceSelectedText => {
            if let Some(v) = value {
                ui.focus_from_keyboard(id);
                ui.insert_text(&v);
            }
        }
        Action::SetTextSelection => {
            let (Some(ActionData::SetTextSelection(sel)), Some(node)) = (&request.data, ui.node(id)) else { return };
            let text = shown(node);
            let byte = |p: TextPosition| text.char_indices().nth(p.character_index).map_or(text.len(), |(b, _)| b);
            let (anchor, focus) = (byte(sel.anchor), byte(sel.focus));
            ui.select_text(id, anchor, focus);
        }
        Action::ScrollIntoView => ui.reveal(id),
        Action::ScrollUp | Action::ScrollDown | Action::ScrollLeft | Action::ScrollRight => {
            let Some(sc) = ui.node(id).and_then(|n| n.scroller) else { return };
            let (axis, page) = match request.action {
                Action::ScrollUp | Action::ScrollDown => (1, sc.viewport.h),
                _ => (0, sc.viewport.w),
            };
            let sign = if matches!(request.action, Action::ScrollUp | Action::ScrollLeft) { -1.0 } else { 1.0 };
            ui.scroll_node(id, axis, sign * page * 0.9);
        }
        _ => {}
    }
}

struct Builder<'a> {
    ui: &'a Ui,
    scale: f64,
    nodes: Vec<(Id, Access)>,
    row: Option<(usize, usize, Rect)>,
}

impl Builder<'_> {
    fn visit(&mut self, id: NodeId, labelled: bool, out: &mut Vec<Id>) {
        let ui = self.ui;
        let Some(node) = ui.node(id) else { return };
        if !node.painted() || node.leaving.is_some() || labelled && matches!(node.kind, Kind::Text | Kind::Icon) {
            return;
        }
        let slot = node.parent.and_then(|p| ui.node(p)).and_then(|p| p.list.as_ref()).and_then(|l| Some((*l.slots.get(&id)?, l.count)));
        let row = match slot {
            Some((index, count)) if !node.clickable && covered(ui, id, node.rect) => {
                self.row = Some((index, count, node.rect));
                None
            }
            Some(_) => slot,
            None if node.clickable && node.parent.is_some_and(|p| choosing(ui, p)) => choice(ui, id),
            None => match self.row {
                Some((index, count, rect)) if node.clickable && node.kind == Kind::Box && near(node.rect, rect) => {
                    self.row = None;
                    Some((index, count))
                }
                _ => None,
            },
        };
        let Some(role) = self.role(id, node, row.is_some()) else {
            for child in &node.children {
                self.visit(*child, labelled, out);
            }
            if slot.is_some() {
                self.row = None;
            }
            return;
        };
        let interactive = node.kind == Kind::Button || node.clickable && node.kind != Kind::Layer;
        let mut a = Access::new(role);
        let mut children = Vec::new();
        if node.kind == Kind::Input {
            self.text_run(id, node, &mut a, &mut children);
        }
        for child in &node.children {
            self.visit(*child, labelled || interactive, &mut children);
        }
        a.set_children(children);
        let (r, s) = (node.rect, self.scale);
        a.set_bounds(Bounds::new(r.x as f64 * s, r.y as f64 * s, (r.x + r.w) as f64 * s, (r.y + r.h) as f64 * s));
        match node.kind {
            Kind::Text => a.set_value(alt(node).map_or_else(|| node.text.clone().unwrap_or_default(), str::to_string)),
            Kind::Input => {
                a.set_value(shown(node));
                if let Some(p) = node.edit.as_deref().and_then(|e| e.placeholder.as_deref()) {
                    a.set_placeholder(p);
                    a.set_label(p);
                }
                if !node.state.disabled {
                    a.add_action(Action::SetValue);
                    a.add_action(Action::ReplaceSelectedText);
                    a.add_action(Action::SetTextSelection);
                }
            }
            Kind::Spinner => a.set_busy(),
            Kind::Layer => {
                a.set_modal();
                if let Some(title) = first_text(ui, id) {
                    a.set_label(title);
                }
            }
            _ => {}
        }
        if interactive || role == Role::Group {
            let label = label(ui, id);
            if !label.is_empty() {
                a.set_label(label);
            }
        }
        if let Some(alt) = alt(node).filter(|_| node.kind != Kind::Text) {
            a.set_label(alt);
        }
        match node.access.as_ref().map_or(Live::Off, |a| a.live) {
            Live::Off => {}
            Live::Polite => a.set_live(AccessLive::Polite),
            Live::Assertive => a.set_live(AccessLive::Assertive),
        }
        if interactive && node.clickable && !node.state.disabled {
            a.add_action(Action::Click);
        }
        if ui.can_focus(id) {
            a.add_action(Action::Focus);
            a.add_action(Action::ScrollIntoView);
        }
        if node.state.disabled {
            a.set_disabled();
        }
        if role == Role::ListItem || node.state.active {
            a.set_selected(node.state.active);
        }
        if let Some((index, count)) = row {
            a.set_position_in_set(index);
            a.set_size_of_set(count);
        }
        if let Some(list) = node.list.as_ref() {
            a.set_size_of_set(list.count);
        } else if role == Role::List {
            a.set_size_of_set(node.children.iter().filter(|c| ui.node(**c).is_some_and(|c| c.clickable && c.painted())).count());
        }
        if let Some(sc) = node.scroller {
            let y = node.list.as_ref().map_or(sc.offset[1] as f64, |l| l.position());
            let y_max = node.list.as_ref().map_or(sc.max(1) as f64, |l| l.max_scroll());
            if sc.axes[1] || node.list.is_some() {
                a.set_scroll_y(y);
                a.set_scroll_y_min(0.0);
                a.set_scroll_y_max(y_max);
                a.add_action(Action::ScrollUp);
                a.add_action(Action::ScrollDown);
            }
            if sc.axes[0] {
                a.set_scroll_x(sc.offset[0] as f64);
                a.set_scroll_x_min(0.0);
                a.set_scroll_x_max(sc.max(0) as f64);
                a.add_action(Action::ScrollLeft);
                a.add_action(Action::ScrollRight);
            }
        }
        self.nodes.push((Id(id), a));
        out.push(Id(id));
    }

    fn role(&self, id: NodeId, node: &Node, row: bool) -> Option<Role> {
        if id == ROOT {
            return Some(Role::Window);
        }
        Some(match node.kind {
            Kind::Text if alt(node).is_some() || node.text.as_deref().is_some_and(|t| !t.trim().is_empty()) => Role::Label,
            Kind::Icon if alt(node).is_some() => Role::Image,
            Kind::Button => Role::Button,
            Kind::Input if node.edit.as_ref().is_some_and(|e| e.mask.is_some()) => Role::PasswordInput,
            Kind::Input => Role::TextInput,
            Kind::Scroll => Role::ScrollView,
            Kind::List => Role::List,
            Kind::Spinner => Role::ProgressIndicator,
            Kind::Layer if self.ui.modal() == Some(id) => Role::Dialog,
            Kind::Box if row || node.clickable && node.parent.is_some_and(|p| choosing(self.ui, p)) => Role::ListItem,
            Kind::Box if node.clickable => Role::Button,
            Kind::Box if choosing(self.ui, id) => Role::List,
            Kind::Box | Kind::Layer if alt(node).is_some() || node.access.as_ref().is_some_and(|a| a.live != Live::Off) => Role::Group,
            _ => return None,
        })
    }

    fn text_run(&mut self, id: NodeId, node: &Node, input: &mut Access, children: &mut Vec<Id>) {
        let (Some(layout), Some(edit)) = (node.text_layout.as_ref(), node.edit.as_deref()) else { return };
        let text = shown(node);
        let s = self.scale;
        let x_at = |byte: usize| Cursor::from_byte_index(layout, byte, Affinity::Downstream).geometry(layout, 0.0).x0 as f32;
        let mut lengths = Vec::new();
        let mut positions = Vec::new();
        let mut widths = Vec::new();
        let mut starts = Vec::new();
        let mut previous = ' ';
        for (i, (byte, c)) in text.char_indices().enumerate() {
            let (x0, x1) = (x_at(byte), x_at(byte + c.len_utf8()));
            lengths.push(c.len_utf8() as u8);
            positions.push(x0 * s as f32);
            widths.push((x1 - x0).max(0.0) * s as f32);
            if previous.is_whitespace() && !c.is_whitespace() && i <= u8::MAX as usize {
                starts.push(i as u8);
            }
            previous = c;
        }
        let (ox, oy) = layrs_core::text_offset(node);
        let height = layrs_core::line_height(node);
        let width = layout.width().max(1.0);
        let mut run = Access::new(Role::TextRun);
        run.set_bounds(Bounds::new(ox as f64 * s, oy as f64 * s, (ox + width) as f64 * s, (oy + height) as f64 * s));
        run.set_value(text.clone());
        run.set_text_direction(TextDirection::LeftToRight);
        run.set_character_lengths(lengths);
        run.set_character_positions(positions);
        run.set_character_widths(widths);
        run.set_word_starts(starts);
        let position = |byte: usize| TextPosition { node: Id(id | RUN), character_index: text[..byte.min(text.len())].chars().count() };
        input.set_text_selection(TextSelection {
            anchor: position(edit.selection.anchor().index()),
            focus: position(edit.selection.focus().index()),
        });
        self.nodes.push((Id(id | RUN), run));
        children.push(Id(id | RUN));
    }
}

fn alt(node: &Node) -> Option<&str> {
    node.access.as_ref().and_then(|a| a.alt.as_deref())
}

fn shown(node: &Node) -> String {
    let text = node.text.as_deref().unwrap_or("");
    match node.edit.as_deref().and_then(|e| e.mask) {
        Some(mask) => text.chars().map(|_| mask).collect(),
        None => text.replace('\t', " "),
    }
}

fn first_text(ui: &Ui, id: NodeId) -> Option<String> {
    let node = ui.node(id).filter(|n| n.painted())?;
    if node.kind == Kind::Text
        && let Some(text) = node.text.as_deref().map(str::trim).filter(|t| !t.is_empty())
    {
        return Some(text.to_string());
    }
    node.children.iter().find_map(|c| first_text(ui, *c))
}

fn near(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() <= 2.0 && (a.y - b.y).abs() <= 2.0 && (a.w - b.w).abs() <= 4.0 && (a.h - b.h).abs() <= 4.0
}

fn covered(ui: &Ui, id: NodeId, rect: Rect) -> bool {
    ui.node(id).is_some_and(|n| {
        n.children.iter().any(|c| {
            ui.node(*c).is_some_and(|c| c.painted() && if c.clickable { c.kind == Kind::Box && near(c.rect, rect) } else { false })
                || covered(ui, *c, rect)
        })
    })
}

fn choosing(ui: &Ui, id: NodeId) -> bool {
    let Some(n) = ui.node(id) else { return false };
    let in_list = n.parent.and_then(|p| ui.node(p)).is_some_and(|p| p.list.is_some());
    let items = || n.children.iter().filter_map(|c| ui.node(*c)).filter(|c| c.clickable && c.painted());
    n.kind == Kind::Box && n.list.is_none() && !in_list && items().count() >= 2 && items().any(|c| c.state.active)
}

fn choice(ui: &Ui, id: NodeId) -> Option<(usize, usize)> {
    let parent = ui.node(ui.node(id)?.parent?)?;
    let items: Vec<NodeId> = parent.children.iter().copied().filter(|c| ui.node(*c).is_some_and(|c| c.clickable && c.painted())).collect();
    Some((items.iter().position(|c| *c == id)?, items.len()))
}

fn label(ui: &Ui, id: NodeId) -> String {
    let mut parts = Vec::new();
    collect(ui, id, true, &mut parts);
    if parts.is_empty() {
        icon(ui, id, &mut parts);
    }
    parts.join(" ")
}

fn collect(ui: &Ui, id: NodeId, top: bool, parts: &mut Vec<String>) {
    let Some(node) = ui.node(id) else { return };
    if !node.painted() || !top && (node.clickable || matches!(node.kind, Kind::Button | Kind::Input)) {
        return;
    }
    if !top && let Some(alt) = alt(node) {
        parts.push(alt.to_string());
        return;
    }
    if matches!(node.kind, Kind::Text | Kind::Button)
        && let Some(text) = node.text.as_deref().map(str::trim).filter(|t| !t.is_empty())
    {
        parts.push(text.to_string());
    }
    for child in &node.children {
        collect(ui, *child, false, parts);
    }
}

fn icon(ui: &Ui, id: NodeId, parts: &mut Vec<String>) {
    let Some(node) = ui.node(id) else { return };
    if node.kind == Kind::Icon
        && let Some(name) = node.text.as_deref()
    {
        parts.push(name.replace('-', " "));
        return;
    }
    for child in &node.children {
        if parts.is_empty() {
            icon(ui, *child, parts);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use layrs_core::style::{Decl, Value};
    use layrs_core::{Command, Event, next_id};

    fn create(ui: &mut Ui, parent: NodeId, kind: Kind, text: Option<&str>, clickable: bool) -> NodeId {
        let id = next_id();
        let decl = Decl::parse(&[("h".to_string(), Value::from(40.0))]).unwrap();
        ui.apply(Command::Create { id, parent: Some(parent), index: None, kind, decl, text: text.map(Into::into), clickable });
        id
    }

    fn get(update: &TreeUpdate, id: NodeId) -> &Access {
        &update.nodes.iter().find(|(n, _)| n.0 == id).unwrap_or_else(|| panic!("falta el nodo {id}")).1
    }

    fn has(update: &TreeUpdate, id: NodeId) -> bool {
        update.nodes.iter().any(|(n, _)| n.0 == id)
    }

    #[test]
    fn widgets_map_to_roles_names_and_actions() {
        let mut ui = Ui::new();
        ui.resize(800.0, 600.0);
        let wrapper = create(&mut ui, ROOT, Kind::Box, None, false);
        let title = create(&mut ui, wrapper, Kind::Text, Some("Ajustes"), false);
        let save = create(&mut ui, wrapper, Kind::Button, Some("Guardar"), true);
        let close = create(&mut ui, wrapper, Kind::Box, None, true);
        let close_icon = create(&mut ui, close, Kind::Icon, Some("circle-x"), false);
        let card = create(&mut ui, wrapper, Kind::Box, None, true);
        let card_text = create(&mut ui, card, Kind::Text, Some("Abrir proyecto"), false);
        let search = create(&mut ui, wrapper, Kind::Input, Some("hola"), true);
        ui.apply(Command::SetPlaceholder { id: search, text: Some("Buscar".into()) });
        let password = create(&mut ui, wrapper, Kind::Input, Some("secreto"), true);
        ui.apply(Command::SetMask { id: password, mask: Some('•') });
        ui.apply(Command::SetDisabled { id: save, disabled: true });
        ui.layout();
        let update = tree(&ui, "Prueba", 1.25);

        assert_eq!(get(&update, ROOT).role(), Role::Window);
        assert_eq!(get(&update, ROOT).label(), Some("Prueba"));
        assert!(!has(&update, wrapper), "las cajas sin significado no aparecen");
        assert_eq!(get(&update, title).role(), Role::Label);
        assert_eq!(get(&update, title).value(), Some("Ajustes"));
        let s = get(&update, save);
        assert_eq!((s.role(), s.label()), (Role::Button, Some("Guardar")));
        assert!(s.is_disabled() && !s.supports_action(Action::Click));
        assert_eq!(get(&update, close).label(), Some("circle x"));
        assert!(!has(&update, close_icon));
        let c = get(&update, card);
        assert_eq!((c.role(), c.label()), (Role::Button, Some("Abrir proyecto")));
        assert!(c.supports_action(Action::Click) && c.supports_action(Action::Focus));
        assert!(!has(&update, card_text), "el texto de un clicable va en su nombre");
        let i = get(&update, search);
        assert_eq!((i.role(), i.value(), i.label()), (Role::TextInput, Some("hola"), Some("Buscar")));
        assert!(i.supports_action(Action::SetValue));
        let p = get(&update, password);
        assert_eq!((p.role(), p.value()), (Role::PasswordInput, Some("•••••••")));
        let r = get(&update, title).bounds().unwrap();
        assert_eq!(r.width(), ui.node(title).unwrap().rect.w as f64 * 1.25);
        assert_eq!(update.focus.0, ROOT);
    }

    #[test]
    fn groups_with_an_active_item_and_list_rows_are_lists() {
        let mut ui = Ui::new();
        ui.resize(800.0, 600.0);
        let nav = create(&mut ui, ROOT, Kind::Box, None, false);
        let items: Vec<_> = ["Inicio", "Ajustes"].iter().map(|t| {
            let item = create(&mut ui, nav, Kind::Box, None, true);
            create(&mut ui, item, Kind::Text, Some(t), false);
            item
        }).collect();
        ui.apply(Command::SetActive { id: items[1], active: true });
        let list = create(&mut ui, ROOT, Kind::List, None, false);
        ui.apply(Command::ListConfig { id: list, count: 50, gap: 0.0, estimate: Some(40.0), overscan: 0.0 });
        let slot = create(&mut ui, list, Kind::Box, None, false);
        let row = create(&mut ui, slot, Kind::Box, None, true);
        create(&mut ui, row, Kind::Text, Some("Fila 3"), false);
        ui.apply(Command::ListSlot { id: list, node: slot, index: 3 });
        ui.apply(Command::SetActive { id: row, active: true });
        ui.layout();
        let update = tree(&ui, "Prueba", 1.0);

        assert_eq!(get(&update, nav).role(), Role::List);
        assert_eq!(get(&update, nav).size_of_set(), Some(2));
        assert_eq!(get(&update, items[1]).position_in_set(), Some(1));
        assert_eq!(get(&update, list).size_of_set(), Some(50));
        assert_eq!(get(&update, items[0]).role(), Role::ListItem);
        assert_eq!(get(&update, items[0]).is_selected(), Some(false));
        assert_eq!(get(&update, items[1]).is_selected(), Some(true));
        assert_eq!(get(&update, list).role(), Role::List);
        assert!(!has(&update, slot), "la fila clicable que ocupa el hueco es el elemento de la lista");
        assert_eq!(get(&update, list).children(), &[Id(row)], "una fila seleccionada no se vuelve otra lista");
        assert_eq!(get(&update, row).is_selected(), Some(true));
        let r = get(&update, row);
        assert_eq!((r.role(), r.label()), (Role::ListItem, Some("Fila 3")));
        assert_eq!((r.position_in_set(), r.size_of_set()), (Some(3), Some(50)));
    }

    #[test]
    fn alt_names_things_and_live_regions_are_marked() {
        let mut ui = Ui::new();
        ui.resize(800.0, 600.0);
        let close = create(&mut ui, ROOT, Kind::Box, None, true);
        create(&mut ui, close, Kind::Icon, Some("x"), false);
        ui.apply(Command::SetAlt { id: close, text: Some("Cerrar".into()) });
        let done = create(&mut ui, ROOT, Kind::Icon, Some("check"), false);
        ui.apply(Command::SetAlt { id: done, text: Some("Hecho".into()) });
        let star = create(&mut ui, ROOT, Kind::Box, None, true);
        let star_icon = create(&mut ui, star, Kind::Icon, Some("star"), false);
        ui.apply(Command::SetAlt { id: star_icon, text: Some("Favorito".into()) });
        let count = create(&mut ui, ROOT, Kind::Text, Some("4"), false);
        ui.apply(Command::SetAlt { id: count, text: Some("4 resultados".into()) });
        ui.apply(Command::SetLive { id: count, live: Live::Polite });
        let decorative = create(&mut ui, ROOT, Kind::Icon, Some("sparkles"), false);
        ui.layout();
        let update = tree(&ui, "Prueba", 1.0);

        assert_eq!(get(&update, close).label(), Some("Cerrar"));
        let d = get(&update, done);
        assert_eq!((d.role(), d.label()), (Role::Image, Some("Hecho")));
        assert_eq!(get(&update, star).label(), Some("Favorito"));
        let c = get(&update, count);
        assert_eq!((c.value(), c.live()), (Some("4 resultados"), Some(AccessLive::Polite)));
        assert!(!has(&update, decorative), "un icono sin alt es decorativo");
        ui.apply(Command::SetAlt { id: close, text: None });
        ui.layout();
        assert_eq!(tree(&ui, "Prueba", 1.0).nodes.iter().find(|(n, _)| n.0 == close).unwrap().1.label(), Some("x"));
    }

    #[test]
    fn inputs_expose_their_text_and_caret() {
        let mut ui = Ui::new();
        ui.resize(800.0, 600.0);
        let input = create(&mut ui, ROOT, Kind::Input, Some("hola mundo"), true);
        ui.layout();
        let request = |data| ActionRequest { action: Action::SetTextSelection, target_tree: TreeId::ROOT, target_node: Id(input | RUN), data };
        let at = |i| TextPosition { node: Id(input | RUN), character_index: i };
        act(&mut ui, request(Some(ActionData::SetTextSelection(TextSelection { anchor: at(5), focus: at(10) }))));
        ui.layout();
        let update = tree(&ui, "Prueba", 1.0);
        let i = get(&update, input);
        assert_eq!(i.children(), &[Id(input | RUN)]);
        let sel = i.text_selection().unwrap();
        assert_eq!((sel.anchor.character_index, sel.focus.character_index), (5, 10));
        assert_eq!(ui.focused(), Some(input));
        let run = get(&update, input | RUN);
        assert_eq!((run.role(), run.value()), (Role::TextRun, Some("hola mundo")));
        assert_eq!(run.character_lengths().len(), 10);
        assert_eq!(run.word_starts(), &[0, 5]);
        assert_eq!(run.text_direction(), Some(TextDirection::LeftToRight));
        let positions = run.character_positions().unwrap();
        assert!(positions.windows(2).all(|w| w[1] > w[0]), "las posiciones crecen: {positions:?}");
    }

    #[test]
    fn actions_reach_the_ui() {
        let mut ui = Ui::new();
        ui.resize(800.0, 600.0);
        let button = create(&mut ui, ROOT, Kind::Button, Some("Sumar"), true);
        let input = create(&mut ui, ROOT, Kind::Input, Some(""), true);
        ui.layout();
        let request = |action, id, data| ActionRequest { action, target_tree: TreeId::ROOT, target_node: Id(id), data };
        act(&mut ui, request(Action::Click, button, None));
        act(&mut ui, request(Action::Focus, input, None));
        act(&mut ui, request(Action::SetValue, input, Some(ActionData::Value("nuevo".into()))));
        let events = ui.take_events();
        assert!(events.iter().any(|e| matches!(e, Event::Click(id) if *id == button)));
        assert!(events.iter().any(|e| matches!(e, Event::Change(id, v) if *id == input && v == "nuevo")));
        assert_eq!(ui.focused(), Some(input));
        ui.layout();
        assert_eq!(tree(&ui, "Prueba", 1.0).focus.0, input);
    }
}
