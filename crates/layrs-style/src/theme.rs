use std::collections::HashMap;

use crate::color::{Color, ColorRef};
use crate::parse::{Border, Easing, ScrollbarShow, Timing, border, easing, expect_map, expect_num, expect_str, scrollbar_show, timing};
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
    pub focus_ring: Border,
    pub focus_ring_offset: f32,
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
    ("chart-1", "#257de0"),
    ("chart-2", "#f47230"),
    ("chart-3", "#00b894"),
    ("chart-4", "#f2a600"),
    ("chart-5", "#ee7fac"),
    ("chart-6", "#008a17"),
    ("chart-7", "#6a4ce2"),
    ("chart-8", "#ec4647"),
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
    ("chart-1", "#338ced"),
    ("chart-2", "#e76624"),
    ("chart-3", "#00a888"),
    ("chart-4", "#d28e05"),
    ("chart-5", "#e24d8b"),
    ("chart-6", "#0aac23"),
    ("chart-7", "#9887ef"),
    ("chart-8", "#eb6263"),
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
            focus_ring: Border { width: 2.0, dashed: false, color: ColorRef::Token("primary".into(), 0.6) },
            focus_ring_offset: 2.0,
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

    pub fn color_tokens(&self) -> Vec<&str> {
        [&self.scrollbar.color, &self.placeholder_color, &self.selection_color, &self.focus_ring.color]
            .into_iter()
            .filter_map(|c| match c {
                ColorRef::Token(name, _) => Some(name.as_str()),
                ColorRef::Rgba(_) => None,
            })
            .collect()
    }

    pub fn has_color(&self, name: &str) -> bool {
        self.light.contains_key(name) || self.dark.contains_key(name)
    }

    pub fn check_colors<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> Result<(), String> {
        let Some(name) = names.into_iter().find(|n| !self.has_color(n)) else { return Ok(()) };
        let mut known: Vec<&str> = self.light.keys().chain(self.dark.keys()).map(String::as_str).collect();
        known.sort_unstable();
        known.dedup();
        let limit = (name.chars().count() / 3).max(2);
        let hint = known
            .iter()
            .map(|k| (distance(k, name), *k))
            .filter(|(d, _)| *d <= limit)
            .min()
            .map(|(_, k)| format!(" (did you mean '{k}'?)"))
            .unwrap_or_default();
        Err(format!(
            "unknown color '{name}'{hint}. The theme colors are: {}. To add one: ly.theme(colors={{\"{name}\": \"#rrggbb\"}}).",
            known.join(", ")
        ))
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
                        other => return Err(format!("mode must be light, dark or system, not '{other}'")),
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
                            other => return Err(format!("scrollbar does not accept '{other}' (show, color, size, min_thumb)")),
                        }
                    }
                }
                "transition" => {
                    self.transition = match timing(v, key)? {
                        Timing::Ms(ms) => ms,
                        Timing::Theme => return Err("the theme's transition expects milliseconds".into()),
                    }
                }
                "easing" => self.easing = easing(v, key)?,
                "focus_ring" => self.focus_ring = border(v, key)?,
                "focus_ring_offset" => self.focus_ring_offset = expect_num(v, key)?,
                "scroll_step" => self.scroll_step = positive(v, key)?,
                "input_width" => self.input_width = positive(v, key)?,
                "caret_blink" => self.caret_blink = Some(expect_num(v, key)?.max(0.0)),
                "double_click" => self.double_click = Some(positive(v, key)?),
                "placeholder_color" => self.placeholder_color = ColorRef::parse(expect_str(v, key)?)?,
                "selection_color" => self.selection_color = ColorRef::parse(expect_str(v, key)?)?,
                other => return Err(format!("ly.theme does not accept '{other}'")),
            }
        }
        Ok(())
    }
}

fn positive(v: &Value, key: &str) -> Result<f32, String> {
    let n = expect_num(v, key)?;
    if n > 0.0 { Ok(n) } else { Err(format!("'{key}' must be greater than 0")) }
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let next = (row[j + 1] + 1).min(row[j] + 1).min(prev + usize::from(ca != *cb));
            prev = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

fn colors_into(target: &mut HashMap<String, Color>, v: &Value) -> Result<(), String> {
    for (name, c) in expect_map(v, "colors")? {
        let color = match ColorRef::parse(expect_str(c, name)?)? {
            ColorRef::Rgba(c) => c,
            ColorRef::Token(t, _) => {
                return Err(format!("the theme color '{name}' must be hex or from the palette, not the token '{t}'"));
            }
        };
        target.insert(name.clone(), color);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_colors_suggest_the_closest_name() {
        let mut theme = Theme::default();
        theme.apply(&Value::Map(vec![("colors".into(), Value::Map(vec![("brand".into(), "#ff6600".into())]))])).unwrap();
        assert!(theme.check_colors(["brand", "primary", "on-primary"]).is_ok());
        let err = theme.check_colors(["brnad"]).unwrap_err();
        assert!(err.contains("'brnad'") && err.contains("did you mean 'brand'?"), "{err}");
        let err = theme.check_colors(["zzzzzz"]).unwrap_err();
        assert!(!err.contains("did you mean") && err.contains("ly.theme(colors="), "{err}");
    }
}
