use std::collections::HashMap;

use crate::color::{Color, ColorRef};
use crate::parse::{Easing, ScrollbarShow, Timing, easing, expect_map, expect_num, expect_str, scrollbar_show, timing};
use crate::value::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Light,
    Dark,
    System,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub light: HashMap<String, Color>,
    pub dark: HashMap<String, Color>,
    pub radius: f32,
    pub font: String,
    pub mono_font: String,
    pub mode: Mode,
    pub rem: f32,
    pub breakpoints: Vec<(String, f32)>,
    pub scrollbar: ScrollbarTheme,
    pub scroll_step: f32,
    pub input_width: f32,
    pub caret_blink: Option<f32>,
    pub double_click: Option<f32>,
    pub placeholder_color: ColorRef,
    pub selection_color: ColorRef,
    pub transition: f32,
    pub easing: Easing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScrollbarTheme {
    pub show: ScrollbarShow,
    pub color: ColorRef,
    pub size: f32,
    pub min_thumb: f32,
}

const LIGHT: &[(&str, &str)] = &[
    ("background", "#ffffff"),
    ("surface", "#ffffff"),
    ("text", "#18181b"),
    ("muted", "#71717a"),
    ("subtle", "#e4e4e7"),
    ("primary", "#2563eb"),
    ("on-primary", "#ffffff"),
    ("danger", "#dc2626"),
    ("on-danger", "#ffffff"),
    ("success", "#16a34a"),
    ("warning", "#d97706"),
];

const DARK: &[(&str, &str)] = &[
    ("background", "#09090b"),
    ("surface", "#18181b"),
    ("text", "#fafafa"),
    ("muted", "#a1a1aa"),
    ("subtle", "#27272a"),
    ("primary", "#3b82f6"),
    ("danger", "#ef4444"),
    ("success", "#22c55e"),
    ("warning", "#f59e0b"),
];

fn table(entries: &[(&str, &str)]) -> HashMap<String, Color> {
    entries.iter().map(|(k, v)| (k.to_string(), Color::hex(v).unwrap())).collect()
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            light: table(LIGHT),
            dark: table(DARK),
            radius: 6.0,
            font: "system-ui, Segoe UI, sans-serif".into(),
            mono_font: "ui-monospace, Cascadia Mono, Consolas, Menlo, monospace".into(),
            mode: Mode::System,
            rem: 16.0,
            breakpoints: vec![
                ("sm".into(), 640.0),
                ("md".into(), 768.0),
                ("lg".into(), 1024.0),
                ("xl".into(), 1280.0),
            ],
            scrollbar: ScrollbarTheme {
                show: ScrollbarShow::Hover,
                color: ColorRef::Token("muted".into(), 1.0),
                size: 6.0,
                min_thumb: 24.0,
            },
            scroll_step: 48.0,
            input_width: 200.0,
            transition: 120.0,
            easing: Easing::Ease,
            caret_blink: None,
            double_click: None,
            placeholder_color: ColorRef::Token("muted".into(), 1.0),
            selection_color: ColorRef::Token("primary".into(), 0.3),
        }
    }
}

impl Theme {
    pub fn color(&self, token: &str, dark: bool) -> Option<Color> {
        if dark && let Some(c) = self.dark.get(token) {
            return Some(*c);
        }
        self.light.get(token).copied()
    }

    pub fn breakpoint(&self, name: &str) -> Option<f32> {
        if name == "base" {
            return Some(0.0);
        }
        self.breakpoints.iter().find(|(n, _)| n == name).map(|(_, w)| *w)
    }

    pub fn bucket(&self, width: f32) -> usize {
        self.breakpoints.iter().filter(|(_, w)| width >= *w).count()
    }

    pub fn apply(&mut self, patch: &Value) -> Result<(), String> {
        let entries = expect_map(patch, "theme")?;
        let mut ordered: Vec<_> = entries.iter().collect();
        ordered.sort_by_key(|(k, _)| k != "colors");
        for (key, v) in ordered {
            match key.as_str() {
                "colors" => {
                    colors_into(&mut self.light, v)?;
                    for (name, _) in expect_map(v, key)? {
                        self.dark.remove(name);
                    }
                }
                "dark" => colors_into(&mut self.dark, v)?,
                "radius" => self.radius = expect_num(v, key)?,
                "font" => self.font = expect_str(v, key)?.to_string(),
                "mono_font" => self.mono_font = expect_str(v, key)?.to_string(),
                "rem" => self.rem = expect_num(v, key)?,
                "mode" => {
                    self.mode = match expect_str(v, key)? {
                        "light" => Mode::Light,
                        "dark" => Mode::Dark,
                        "system" => Mode::System,
                        other => return Err(format!("mode debe ser light, dark o system, no '{other}'")),
                    }
                }
                "breakpoints" => {
                    let mut bps = Vec::new();
                    for (name, w) in expect_map(v, key)? {
                        bps.push((name.clone(), expect_num(w, name)?));
                    }
                    bps.sort_by(|a, b| a.1.total_cmp(&b.1));
                    self.breakpoints = bps;
                }
                "scrollbar" => {
                    for (k, v) in expect_map(v, key)? {
                        match k.as_str() {
                            "show" => self.scrollbar.show = scrollbar_show(v, k)?,
                            "color" => self.scrollbar.color = ColorRef::parse(expect_str(v, k)?)?,
                            "size" => self.scrollbar.size = positive(v, k)?,
                            "min_thumb" => self.scrollbar.min_thumb = positive(v, k)?,
                            other => return Err(format!("scrollbar no acepta '{other}' (show, color, size, min_thumb)")),
                        }
                    }
                }
                "transition" => {
                    self.transition = match timing(v, key)? {
                        Timing::Ms(ms) => ms,
                        Timing::Theme => return Err("transition del tema espera milisegundos".into()),
                    }
                }
                "easing" => self.easing = easing(v, key)?,
                "scroll_step" => self.scroll_step = positive(v, key)?,
                "input_width" => self.input_width = positive(v, key)?,
                "caret_blink" => self.caret_blink = Some(expect_num(v, key)?.max(0.0)),
                "double_click" => self.double_click = Some(positive(v, key)?),
                "placeholder_color" => self.placeholder_color = ColorRef::parse(expect_str(v, key)?)?,
                "selection_color" => self.selection_color = ColorRef::parse(expect_str(v, key)?)?,
                other => return Err(format!("ly.theme no acepta '{other}'")),
            }
        }
        Ok(())
    }
}

fn positive(v: &Value, key: &str) -> Result<f32, String> {
    let n = expect_num(v, key)?;
    if n > 0.0 { Ok(n) } else { Err(format!("'{key}' debe ser mayor que 0")) }
}

fn colors_into(target: &mut HashMap<String, Color>, v: &Value) -> Result<(), String> {
    for (name, c) in expect_map(v, "colors")? {
        let color = match ColorRef::parse(expect_str(c, name)?)? {
            ColorRef::Rgba(c) => c,
            ColorRef::Token(t, _) => {
                return Err(format!("el color '{name}' del tema debe ser hex o de paleta, no el token '{t}'"));
            }
        };
        target.insert(name.clone(), color);
    }
    Ok(())
}
