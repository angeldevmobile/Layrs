use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

mod headless;
mod images;

use layrs_core::{Command, CursorShape, Event, Fit, Kind, Live, Op, Phase, Place, Range64, Rect, RichSpan, Role, Shape, Shortcut, Spin, next_id};
use layrs_platform::{FileDialog, FileRequest, Image, Inbox, MenuEntry, MenuUpdate, Outgoing, Render, Shell, WindowConfig};
use layrs_style::{ColorRef, Decl, Theme, Value};
use pyo3::exceptions::{PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};

static INBOX: LazyLock<Inbox> = LazyLock::new(Inbox::default);
static PENDING: Mutex<Vec<Command>> = Mutex::new(Vec::new());
static KNOWN_THEME: LazyLock<Mutex<Theme>> = LazyLock::new(Default::default);
static CHANNEL: LazyLock<(Mutex<Sender<Outgoing>>, Mutex<Receiver<Outgoing>>)> = LazyLock::new(|| {
    let (tx, rx) = mpsc::channel();
    (Mutex::new(tx), Mutex::new(rx))
});

type PyEvent = (&'static str, Option<u64>, Option<Py<PyAny>>);

fn queue(command: Command) {
    PENDING.lock().unwrap().push(command);
}

fn to_value(obj: &Bound<'_, PyAny>) -> PyResult<Value> {
    if obj.is_none() {
        Ok(Value::Null)
    } else if obj.is_instance_of::<PyBool>() {
        Ok(Value::Bool(obj.extract()?))
    } else if obj.is_instance_of::<PyInt>() || obj.is_instance_of::<PyFloat>() {
        Ok(Value::Num(obj.extract()?))
    } else if obj.is_instance_of::<PyString>() {
        Ok(Value::Str(obj.extract()?))
    } else if let Ok(dict) = obj.cast::<PyDict>() {
        dict.iter().map(|(k, v)| Ok((k.extract::<String>()?, to_value(&v)?))).collect::<PyResult<_>>().map(Value::Map)
    } else if obj.is_instance_of::<PyList>() || obj.is_instance_of::<PyTuple>() {
        obj.try_iter()?.map(|item| to_value(&item?)).collect::<PyResult<_>>().map(Value::List)
    } else {
        let name = obj.get_type().name()?;
        Err(PyTypeError::new_err(format!("unsupported style value: {name}")))
    }
}

fn to_decl(styles: &Bound<'_, PyList>) -> PyResult<Decl> {
    let mut decl = Decl::default();
    for item in styles.iter() {
        let Value::Map(entries) = to_value(&item)? else {
            return Err(PyTypeError::new_err("each style must be a dict"));
        };
        decl.merge(&Decl::parse(&entries).map_err(PyValueError::new_err)?);
    }
    KNOWN_THEME.lock().unwrap().check_colors(decl.color_tokens()).map_err(PyValueError::new_err)?;
    Ok(decl)
}

fn kind(name: &str) -> PyResult<Kind> {
    match name {
        "box" => Ok(Kind::Box),
        "text" => Ok(Kind::Text),
        "button" => Ok(Kind::Button),
        "input" => Ok(Kind::Input),
        "scroll" => Ok(Kind::Scroll),
        "list" => Ok(Kind::List),
        "icon" => Ok(Kind::Icon),
        "image" => Ok(Kind::Image),
        "spinner" => Ok(Kind::Spinner),
        "layer" => Ok(Kind::Layer),
        "float" => Ok(Kind::Float),
        "sweep" => Ok(Kind::Sweep),
        "canvas" => Ok(Kind::Canvas),
        "dial" => Ok(Kind::Dial),
        other => Err(PyValueError::new_err(format!("unknown node kind '{other}'"))),
    }
}

#[pyfunction]
fn new_id() -> u64 {
    next_id()
}

#[pyfunction]
#[pyo3(signature = (id, kind_name, parent, styles, text=None, clickable=false, index=None))]
fn create(
    id: u64,
    kind_name: &str,
    parent: Option<u64>,
    styles: &Bound<'_, PyList>,
    text: Option<String>,
    clickable: bool,
    index: Option<usize>,
) -> PyResult<()> {
    let decl = to_decl(styles)?;
    queue(Command::Create { id, parent, index, kind: kind(kind_name)?, decl, text, clickable });
    Ok(())
}

#[pyfunction]
fn set_style(id: u64, styles: &Bound<'_, PyList>) -> PyResult<()> {
    queue(Command::SetDecl { id, decl: to_decl(styles)? });
    Ok(())
}

#[pyfunction]
fn set_text(id: u64, text: String) {
    queue(Command::SetText { id, text });
}

#[pyfunction]
fn set_disabled(id: u64, disabled: bool) {
    queue(Command::SetDisabled { id, disabled });
}

#[pyfunction]
#[pyo3(signature = (id, text=None))]
fn set_placeholder(id: u64, text: Option<String>) {
    queue(Command::SetPlaceholder { id, text });
}

#[pyfunction]
#[pyo3(signature = (id, mask=None))]
fn set_mask(id: u64, mask: Option<char>) {
    queue(Command::SetMask { id, mask });
}

#[pyfunction]
fn set_rows(id: u64, min: u16, max: u16) {
    queue(Command::SetRows { id, min, max });
}

#[pyfunction]
#[pyo3(signature = (id, source=None, name=None))]
fn set_image(id: u64, source: Option<&Bound<'_, PyAny>>, name: Option<String>) -> PyResult<()> {
    let source = match source {
        None => None,
        Some(s) if s.is_instance_of::<PyBytes>() => Some(images::Source::Bytes(s.extract()?, name)),
        Some(s) => Some(images::Source::File(s.extract()?)),
    };
    if let Some(command) = images::request(id, source) {
        queue(command);
    }
    Ok(())
}

#[pyfunction]
fn set_fit(id: u64, fit: &str) -> PyResult<()> {
    let fit = match fit {
        "contain" => Fit::Contain,
        "cover" => Fit::Cover,
        "fill" => Fit::Fill,
        other => return Err(PyValueError::new_err(format!("unknown fit '{other}'"))),
    };
    queue(Command::SetFit { id, fit });
    Ok(())
}

#[pyfunction]
#[pyo3(signature = (id=None))]
fn focus(id: Option<u64>) {
    queue(Command::Focus { id });
}

#[pyfunction]
fn set_scroll_axes(id: u64, x: bool, y: bool) {
    queue(Command::SetScrollAxes { id, x, y });
}

#[pyfunction]
#[pyo3(signature = (id, x=None, y=None))]
fn scroll_to(id: u64, x: Option<f32>, y: Option<f32>) {
    queue(Command::ScrollTo { id, x, y });
}

#[pyfunction]
#[pyo3(signature = (id, count, gap=0.0, estimate=None, overscan=200.0))]
fn list_config(id: u64, count: usize, gap: f32, estimate: Option<f32>, overscan: f32) {
    queue(Command::ListConfig { id, count, gap, estimate, overscan });
}

#[pyfunction]
fn list_reset(id: u64, count: usize, kept: Vec<(u64, usize)>) {
    queue(Command::ListReset { id, count, kept });
}

#[pyfunction]
fn list_slot(id: u64, node: u64, index: usize) {
    queue(Command::ListSlot { id, node, index });
}

#[pyfunction]
fn list_scroll_to_index(id: u64, index: usize) {
    queue(Command::ListScrollToIndex { id, index });
}

#[pyfunction]
fn watch_scroll(id: u64) {
    queue(Command::WatchScroll { id });
}

#[pyfunction]
fn set_active(id: u64, active: bool) {
    queue(Command::SetActive { id, active });
}

#[pyfunction]
fn set_arrows(id: u64, on: bool) {
    queue(Command::SetArrows { id, on });
}

#[pyfunction]
fn set_focusable(id: u64, focusable: bool) {
    queue(Command::SetFocusable { id, focusable });
}

#[pyfunction]
#[pyo3(signature = (id, text=None))]
fn set_alt(id: u64, text: Option<String>) {
    queue(Command::SetAlt { id, text });
}

#[pyfunction]
fn set_live(id: u64, live: &str) -> PyResult<()> {
    let live = match live {
        "off" => Live::Off,
        "polite" => Live::Polite,
        "assertive" => Live::Assertive,
        other => return Err(PyValueError::new_err(format!("live must be 'off', 'polite' or 'assertive', not '{other}'"))),
    };
    queue(Command::SetLive { id, live });
    Ok(())
}

#[pyfunction]
fn set_role(id: u64, role: &str) -> PyResult<()> {
    let role = Role::parse(role).ok_or_else(|| PyValueError::new_err(format!("unknown role '{role}'")))?;
    queue(Command::SetRole { id, role });
    Ok(())
}

#[pyfunction]
#[pyo3(signature = (id, value=None, min=0.0, max=1.0, step=0.0))]
fn set_range(id: u64, value: Option<f64>, min: f64, max: f64, step: f64) {
    queue(Command::SetRange { id, range: value.map(|value| Range64 { value, min, max, step }) });
}

#[pyfunction]
fn set_expanded(id: u64, expanded: bool) {
    queue(Command::SetExpanded { id, expanded });
}

#[pyfunction]
fn set_mixed(id: u64, mixed: bool) {
    queue(Command::SetMixed { id, mixed });
}

#[pyfunction]
#[pyo3(signature = (id, node=None))]
fn set_current(id: u64, node: Option<u64>) {
    queue(Command::SetCurrent { id, node });
}

#[pyfunction]
fn set_drag(id: u64, cursor: &str) -> PyResult<()> {
    let cursor = match cursor {
        "default" => CursorShape::Default,
        "pointer" => CursorShape::Pointer,
        "columns" => CursorShape::Columns,
        other => return Err(PyValueError::new_err(format!("unknown cursor '{other}'"))),
    };
    queue(Command::SetDrag { id, cursor });
    Ok(())
}

#[pyfunction]
fn set_keys(id: u64, keys: Vec<String>) -> PyResult<()> {
    let keys = keys.iter().map(|k| Shortcut::parse(k)).collect::<Result<_, _>>().map_err(PyValueError::new_err)?;
    queue(Command::SetKeys { id, keys });
    Ok(())
}

#[pyfunction]
#[pyo3(signature = (id, text=None))]
fn set_tip(id: u64, text: Option<String>) {
    queue(Command::SetTip { id, text });
}

#[pyfunction]
fn set_follow(id: u64, source: u64) {
    queue(Command::SetFollow { id, source });
}

#[pyfunction]
fn set_place(id: u64, above: bool, align: f32, gap: f32, match_width: bool) {
    queue(Command::SetPlace { id, place: Place { above, align, gap, match_width } });
}

#[pyfunction]
fn list_forget_width(id: u64) {
    queue(Command::ListWidth { id });
}

fn to_color(name: Option<String>) -> PyResult<Option<ColorRef>> {
    let Some(name) = name else { return Ok(None) };
    let color = ColorRef::parse(&name).map_err(PyValueError::new_err)?;
    if let ColorRef::Token(token, _) = &color {
        KNOWN_THEME.lock().unwrap().check_colors([token.as_str()]).map_err(PyValueError::new_err)?;
    }
    Ok(Some(color))
}

type PySpan = (usize, Option<String>, Option<Py<PyAny>>, Option<Py<PyAny>>, [bool; 5]);

#[pyfunction]
fn set_spans(py: Python<'_>, id: u64, text: String, spans: Vec<PySpan>) -> PyResult<()> {
    let (mut start, mut found) = (0, Vec::with_capacity(spans.len()));
    let mut ends = text.char_indices().map(|(i, _)| i).chain([text.len()]);
    ends.next();
    for (i, (length, color, size, weight, [mono, italic, underline, strike, link])) in spans.into_iter().enumerate() {
        let end = if length == 0 { start } else { ends.nth(length - 1).unwrap_or(text.len()) };
        let size = size.map(|v| to_value(v.bind(py))).transpose()?;
        let weight = weight.map(|v| to_value(v.bind(py))).transpose()?;
        let span = layrs_core::text::Span {
            range: start..end,
            ink: i as u16,
            size: size.map(|v| layrs_style::parse::font_size(&v, "size")).transpose().map_err(PyValueError::new_err)?,
            weight: weight.map(|v| layrs_style::parse::font_weight(&v, "weight")).transpose().map_err(PyValueError::new_err)?,
            family: None,
            italic,
            underline,
            strike,
        };
        found.push(RichSpan { span, color: to_color(color)?, mono, link });
        start = end;
    }
    queue(Command::SetSpans { id, text, spans: found });
    Ok(())
}

#[pyfunction]
fn set_selectable(id: u64, on: bool) {
    queue(Command::SetSelectable { id, on });
}

type PyOp = (String, Vec<f32>, Option<String>, Option<String>, f32, bool, String, f32);

fn to_shape(kind: &str, n: &[f32], text: String, weight: f32) -> Option<Shape> {
    Some(match (kind, n) {
        ("line" | "smooth" | "polygon", n) if n.len() % 2 == 0 => {
            Shape::Path { points: n.to_vec(), closed: kind == "polygon", smooth: kind == "smooth" }
        }
        ("path", _) => Shape::Svg(text),
        ("rect", &[x, y, w, h, a, b, c, d]) => Shape::Rect { rect: Rect { x, y, w, h }, radius: [a, b, c, d] },
        ("ellipse", &[x, y, rx, ry]) => Shape::Ellipse { at: [x, y], radius: [rx, ry] },
        ("arc", &[x, y, outer, inner, from, to]) => Shape::Arc { at: [x, y], outer, inner, from, to },
        ("text", &[x, y, ax, ay, size]) => Shape::Text { at: [x, y], anchor: [ax, ay], text, size, weight, layout: None },
        _ => return None,
    })
}

#[pyfunction]
fn set_drawing(id: u64, ops: Vec<PyOp>) -> PyResult<()> {
    let mut found = Vec::with_capacity(ops.len());
    for (kind, nums, fill, stroke, width, dashed, text, weight) in ops {
        if !nums.iter().chain([&width, &weight]).all(|n| n.is_finite()) {
            return Err(PyValueError::new_err(format!("the numbers of a drawing must be finite ({kind})")));
        }
        if kind == "path" {
            layrs_render::check_path(&text).map_err(|e| PyValueError::new_err(format!("invalid path {text:?}: {e}")))?;
        }
        let shape = to_shape(&kind, &nums, text, weight)
            .ok_or_else(|| PyValueError::new_err(format!("wrong numbers for a drawing of kind '{kind}'")))?;
        found.push(Op { shape, fill: to_color(fill)?, stroke: to_color(stroke)?, width, dashed });
    }
    queue(Command::SetDrawing { id, ops: found });
    Ok(())
}

#[pyfunction]
fn track_pointer(id: u64) {
    queue(Command::TrackPointer { id });
}

#[pyfunction]
#[pyo3(signature = (id, group=None))]
fn set_source(id: u64, group: Option<String>) {
    queue(Command::SetSource { id, group });
}

#[pyfunction]
#[pyo3(signature = (id, group=None))]
fn set_target(id: u64, group: Option<String>) {
    queue(Command::SetTarget { id, group });
}

#[pyfunction]
fn set_spin(id: u64, kind: &str) -> PyResult<()> {
    let spin = match kind {
        "ring" => Spin::Ring,
        "dots" => Spin::Dots,
        "bars" => Spin::Bars,
        "orbit" => Spin::Orbit,
        "pulse" => Spin::Pulse,
        "wave" => Spin::Wave,
        other => {
            let known = "'ring', 'dots', 'bars', 'orbit', 'pulse' or 'wave'";
            return Err(PyValueError::new_err(format!("kind must be {known}, not '{other}'")));
        }
    };
    queue(Command::SetSpin { id, spin });
    Ok(())
}

#[pyfunction]
fn accept_files(id: u64) {
    queue(Command::AcceptFiles { id });
}

#[pyfunction]
fn spanish() -> bool {
    layrs_platform::spanish()
}

#[pyfunction]
#[pyo3(signature = (mode, title=None, filters=Vec::new(), folder=None, name=None))]
fn file_dialog(
    py: Python<'_>,
    mode: &str,
    title: Option<String>,
    filters: Vec<(String, Vec<String>)>,
    folder: Option<std::path::PathBuf>,
    name: Option<String>,
) -> PyResult<Vec<String>> {
    let mode = FileDialog::parse(mode).ok_or_else(|| PyValueError::new_err(format!("unknown dialog mode: '{mode}'")))?;
    let request = FileRequest { title, filters, folder, name };
    let paths = py.detach(move || layrs_platform::file_dialog(mode, request));
    Ok(paths.into_iter().map(|p| p.to_string_lossy().into_owned()).collect())
}

#[pyfunction]
fn set_context(id: u64, on: bool) {
    queue(Command::SetContext { id, on });
}

type PyItem<'py> = (u64, String, Option<String>, bool, Option<bool>, Option<Vec<Bound<'py, PyAny>>>);

fn to_menu(items: &[Bound<'_, PyAny>]) -> PyResult<Vec<MenuEntry>> {
    let entry = |item: &Bound<'_, PyAny>| {
        if item.is_none() {
            return Ok(MenuEntry::Separator);
        }
        let (id, label, key, enabled, checked, children): PyItem = item.extract()?;
        Ok(match children {
            Some(children) => MenuEntry::Submenu { id, label, enabled, items: to_menu(&children)? },
            None => MenuEntry::Item { id, label, key, enabled, checked },
        })
    };
    items.iter().map(entry).collect()
}

fn to_image(icon: &str, color: &str) -> PyResult<Image> {
    if !layrs_icons::exists(icon) {
        return Image::png(std::path::Path::new(icon)).map_err(PyValueError::new_err);
    }
    let color = match ColorRef::parse(color).map_err(PyValueError::new_err)? {
        ColorRef::Rgba(c) => c,
        ColorRef::Token(name, alpha) => {
            let theme = KNOWN_THEME.lock().unwrap();
            theme.check_colors([name.as_str()]).map_err(PyValueError::new_err)?;
            theme.color(&name, false).or(theme.color(&name, true)).unwrap_or_default().with_alpha(alpha)
        }
    };
    Ok(Image::icon(icon, color))
}

#[pyfunction]
fn check_key(key: &str) -> PyResult<()> {
    layrs_platform::check_key(key).map_err(PyValueError::new_err)
}

#[pyfunction]
#[pyo3(signature = (items=None))]
fn menu_bar(items: Option<Vec<Bound<'_, PyAny>>>) -> PyResult<()> {
    INBOX.shell(Shell::MenuBar(items.map(|i| to_menu(&i)).transpose()?));
    Ok(())
}

#[pyfunction]
fn popup_menu(items: Vec<Bound<'_, PyAny>>) -> PyResult<()> {
    INBOX.shell(Shell::Popup(to_menu(&items)?));
    Ok(())
}

#[pyfunction]
#[pyo3(signature = (id, label=None, enabled=None, checked=None))]
fn menu_update(id: u64, label: Option<String>, enabled: Option<bool>, checked: Option<bool>) {
    INBOX.shell(Shell::Update(MenuUpdate { id, label, enabled, checked }));
}

#[pyfunction]
fn tray(id: u64, icon: &str, color: &str, tooltip: String, close_to_tray: bool) -> PyResult<()> {
    INBOX.shell(Shell::Tray { id, image: to_image(icon, color)?, tooltip, close_to_tray });
    Ok(())
}

#[pyfunction]
fn tray_icon(icon: &str, color: &str) -> PyResult<()> {
    INBOX.shell(Shell::TrayImage(to_image(icon, color)?));
    Ok(())
}

#[pyfunction]
fn tray_tooltip(text: String) {
    INBOX.shell(Shell::TrayTooltip(text));
}

#[pyfunction]
fn tray_menu(items: Vec<Bound<'_, PyAny>>) -> PyResult<()> {
    INBOX.shell(Shell::TrayMenu(to_menu(&items)?));
    Ok(())
}

#[pyfunction]
fn notify(id: u64, title: String, body: String) {
    INBOX.shell(Shell::Notify { id, title, body });
}

#[pyfunction]
fn window(action: &str) -> PyResult<()> {
    INBOX.shell(match action {
        "show" => Shell::Show,
        "hide" => Shell::Hide,
        "quit" => Shell::Quit,
        "remove_tray" => Shell::RemoveTray,
        other => return Err(PyValueError::new_err(format!("unknown window action: '{other}'"))),
    });
    Ok(())
}

#[pyfunction]
fn add_window(id: u64, title: String, width: f64, height: f64) {
    queue(Command::AddWindow { id, title, size: [width, height] });
}

#[pyfunction]
fn title_window(id: u64, title: String) {
    queue(Command::TitleWindow { id, title });
}

#[pyfunction]
fn show_window(id: u64, on: bool) {
    queue(Command::ShowWindow { id, on });
}

#[pyfunction]
fn icon_names() -> Vec<&'static str> {
    layrs_icons::names()
}

#[pyfunction]
fn icon_license() -> &'static str {
    layrs_icons::LICENSE
}

#[pyfunction]
fn remove(id: u64) {
    queue(Command::Remove { id });
}

#[pyfunction]
fn theme(patch: &Bound<'_, PyDict>) -> PyResult<()> {
    let value = to_value(patch.as_any())?;
    let mut known = KNOWN_THEME.lock().unwrap();
    let mut next = known.clone();
    next.apply(&value).map_err(PyValueError::new_err)?;
    next.check_colors(next.color_tokens()).map_err(PyValueError::new_err)?;
    *known = next;
    queue(Command::Theme(value));
    Ok(())
}

#[pyfunction]
fn reset_theme() {
    *KNOWN_THEME.lock().unwrap() = Theme::default();
    queue(Command::Theme(Value::Null));
}

#[pyfunction]
fn has_pending() -> bool {
    !PENDING.lock().unwrap().is_empty()
}

#[pyfunction]
fn flush() {
    let batch = std::mem::take(&mut *PENDING.lock().unwrap());
    INBOX.push(batch);
    images::dispatch();
}

#[pyfunction]
#[pyo3(signature = (title, width, height, reply_wait=0.032, render="auto", icon=None))]
fn run(
    py: Python<'_>, title: String, width: f64, height: f64, reply_wait: f64, render: &str, icon: Option<std::path::PathBuf>,
) -> PyResult<()> {
    let render = Render::parse(render)
        .ok_or_else(|| PyValueError::new_err(format!("render={render:?} is not valid: use \"auto\", \"cpu\" or \"gpu\"")))?;
    let icon = icon.map(|path| Image::png(&path)).transpose().map_err(PyValueError::new_err)?;
    flush();
    let out = CHANNEL.0.lock().unwrap().clone();
    let reply_wait = Duration::from_secs_f64(reply_wait.max(0.0));
    let config = WindowConfig { title, width, height, reply_wait, render, icon };
    py.detach(move || layrs_platform::run(config, &INBOX, out)).map_err(PyRuntimeError::new_err)
}

#[pyfunction]
#[pyo3(signature = (timeout=None))]
fn next_event(py: Python<'_>, timeout: Option<f64>) -> Option<PyEvent> {
    let received = py.detach(|| {
        let rx = CHANNEL.1.lock().unwrap();
        match timeout {
            Some(t) => rx.recv_timeout(Duration::from_secs_f64(t)),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        }
    });
    to_event(py, received.ok()?)
}

fn to_event(py: Python<'_>, event: Outgoing) -> Option<PyEvent> {
    match event {
        Outgoing::Event(Event::Click(id)) => Some(("click", Some(id), None)),
        Outgoing::Event(Event::Change(id, text)) => {
            Some(("change", Some(id), Some(PyString::new(py, &text).into_any().unbind())))
        }
        Outgoing::Event(Event::ListRange(id, start, end, keep)) => {
            let range = PyTuple::new(py, [Some(start), Some(end), keep]).ok()?;
            Some(("range", Some(id), Some(range.into_any().unbind())))
        }
        Outgoing::Event(Event::Scroll(id, [x, y, w, h])) => {
            let info = PyTuple::new(py, [x, y, w, h]).ok()?;
            Some(("scroll", Some(id), Some(info.into_any().unbind())))
        }
        Outgoing::Event(Event::Drag(id, phase, d)) => {
            let (r, p) = (d.rect, d.parent);
            let info = [d.at.0, d.at.1, d.start.0, d.start.1, r.x, r.y, r.w, r.h, p.x, p.y, p.w, p.h];
            let name = match phase {
                Phase::Start => "drag_start",
                Phase::Move => "drag",
                Phase::End => "drag_end",
            };
            Some((name, Some(id), Some(PyTuple::new(py, info).ok()?.into_any().unbind())))
        }
        Outgoing::Event(Event::Key(id, name)) => Some(("key", Some(id), Some(PyString::new(py, &name).into_any().unbind()))),
        Outgoing::Event(Event::Adjust(id, value)) => Some(("adjust", Some(id), Some(PyFloat::new(py, value).into_any().unbind()))),
        Outgoing::Event(Event::Link(id, index)) => Some(("link", Some(id), Some(index.into_pyobject(py).ok()?.into_any().unbind()))),
        Outgoing::Event(Event::Size(id, size)) => Some(("size", Some(id), Some(PyTuple::new(py, size).ok()?.into_any().unbind()))),
        Outgoing::Event(Event::Hover(id, at)) => {
            let at = at.map(|at| PyTuple::new(py, at)).transpose().ok()?;
            Some(("hover", Some(id), Some(at.map_or_else(|| py.None(), |at| at.into_any().unbind()))))
        }
        Outgoing::Event(Event::Drop(id, source)) => {
            Some(("drop", Some(id), Some(source.into_pyobject(py).ok()?.into_any().unbind())))
        }
        Outgoing::Event(Event::Files(id, paths)) => Some(("files", Some(id), Some(PyList::new(py, paths).ok()?.into_any().unbind()))),
        Outgoing::Event(Event::Submit(id)) => Some(("submit", Some(id), None)),
        Outgoing::Event(Event::Focus(id)) => Some(("focus", Some(id), None)),
        Outgoing::Event(Event::Blur(id)) => Some(("blur", Some(id), None)),
        Outgoing::Event(Event::Context(id)) => Some(("context", Some(id), None)),
        Outgoing::Event(Event::EditMenu(_)) => None,
        Outgoing::Event(Event::Dismiss(id)) => Some(("dismiss", Some(id), None)),
        Outgoing::ImageError(id, message) => {
            Some(("image_error", Some(id), Some(PyString::new(py, &message).into_any().unbind())))
        }
        Outgoing::Closed => Some(("closed", None, None)),
    }
}

#[pymodule]
fn _layrs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<headless::Headless>()?;
    m.add_function(wrap_pyfunction!(new_id, m)?)?;
    m.add_function(wrap_pyfunction!(create, m)?)?;
    m.add_function(wrap_pyfunction!(set_style, m)?)?;
    m.add_function(wrap_pyfunction!(set_text, m)?)?;
    m.add_function(wrap_pyfunction!(set_disabled, m)?)?;
    m.add_function(wrap_pyfunction!(set_rows, m)?)?;
    m.add_function(wrap_pyfunction!(set_image, m)?)?;
    m.add_function(wrap_pyfunction!(set_fit, m)?)?;
    m.add_function(wrap_pyfunction!(set_placeholder, m)?)?;
    m.add_function(wrap_pyfunction!(set_mask, m)?)?;
    m.add_function(wrap_pyfunction!(focus, m)?)?;
    m.add_function(wrap_pyfunction!(set_scroll_axes, m)?)?;
    m.add_function(wrap_pyfunction!(scroll_to, m)?)?;
    m.add_function(wrap_pyfunction!(watch_scroll, m)?)?;
    m.add_function(wrap_pyfunction!(list_config, m)?)?;
    m.add_function(wrap_pyfunction!(list_reset, m)?)?;
    m.add_function(wrap_pyfunction!(list_slot, m)?)?;
    m.add_function(wrap_pyfunction!(list_scroll_to_index, m)?)?;
    m.add_function(wrap_pyfunction!(set_active, m)?)?;
    m.add_function(wrap_pyfunction!(set_arrows, m)?)?;
    m.add_function(wrap_pyfunction!(set_focusable, m)?)?;
    m.add_function(wrap_pyfunction!(set_alt, m)?)?;
    m.add_function(wrap_pyfunction!(file_dialog, m)?)?;
    m.add_function(wrap_pyfunction!(set_live, m)?)?;
    m.add_function(wrap_pyfunction!(set_role, m)?)?;
    m.add_function(wrap_pyfunction!(set_range, m)?)?;
    m.add_function(wrap_pyfunction!(set_expanded, m)?)?;
    m.add_function(wrap_pyfunction!(set_mixed, m)?)?;
    m.add_function(wrap_pyfunction!(set_current, m)?)?;
    m.add_function(wrap_pyfunction!(set_drag, m)?)?;
    m.add_function(wrap_pyfunction!(set_keys, m)?)?;
    m.add_function(wrap_pyfunction!(set_tip, m)?)?;
    m.add_function(wrap_pyfunction!(set_follow, m)?)?;
    m.add_function(wrap_pyfunction!(set_place, m)?)?;
    m.add_function(wrap_pyfunction!(list_forget_width, m)?)?;
    m.add_function(wrap_pyfunction!(spanish, m)?)?;
    m.add_function(wrap_pyfunction!(set_spans, m)?)?;
    m.add_function(wrap_pyfunction!(set_selectable, m)?)?;
    m.add_function(wrap_pyfunction!(set_drawing, m)?)?;
    m.add_function(wrap_pyfunction!(track_pointer, m)?)?;
    m.add_function(wrap_pyfunction!(set_source, m)?)?;
    m.add_function(wrap_pyfunction!(set_target, m)?)?;
    m.add_function(wrap_pyfunction!(accept_files, m)?)?;
    m.add_function(wrap_pyfunction!(set_spin, m)?)?;
    m.add_function(wrap_pyfunction!(reset_theme, m)?)?;
    m.add_function(wrap_pyfunction!(has_pending, m)?)?;
    m.add_function(wrap_pyfunction!(set_context, m)?)?;
    m.add_function(wrap_pyfunction!(check_key, m)?)?;
    m.add_function(wrap_pyfunction!(menu_bar, m)?)?;
    m.add_function(wrap_pyfunction!(popup_menu, m)?)?;
    m.add_function(wrap_pyfunction!(menu_update, m)?)?;
    m.add_function(wrap_pyfunction!(tray, m)?)?;
    m.add_function(wrap_pyfunction!(tray_icon, m)?)?;
    m.add_function(wrap_pyfunction!(tray_tooltip, m)?)?;
    m.add_function(wrap_pyfunction!(tray_menu, m)?)?;
    m.add_function(wrap_pyfunction!(window, m)?)?;
    m.add_function(wrap_pyfunction!(notify, m)?)?;
    m.add_function(wrap_pyfunction!(add_window, m)?)?;
    m.add_function(wrap_pyfunction!(title_window, m)?)?;
    m.add_function(wrap_pyfunction!(show_window, m)?)?;
    m.add_function(wrap_pyfunction!(icon_names, m)?)?;
    m.add_function(wrap_pyfunction!(icon_license, m)?)?;
    m.add_function(wrap_pyfunction!(remove, m)?)?;
    m.add_function(wrap_pyfunction!(theme, m)?)?;
    m.add_function(wrap_pyfunction!(flush, m)?)?;
    m.add_function(wrap_pyfunction!(run, m)?)?;
    m.add_function(wrap_pyfunction!(next_event, m)?)?;
    Ok(())
}
