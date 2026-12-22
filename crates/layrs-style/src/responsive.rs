use crate::theme::Theme;
use crate::value::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum Responsive<T> {
    One(T),
    By(Vec<(String, T)>),
}

impl<T> Responsive<T> {
    pub fn pick(&self, theme: &Theme, width: f32) -> Option<&T> {
        match self {
            Responsive::One(v) => Some(v),
            Responsive::By(entries) => entries
                .iter()
                .filter_map(|(bp, v)| theme.breakpoint(bp).map(|min| (min, v)))
                .filter(|(min, _)| width >= *min)
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, v)| v),
        }
    }

    pub fn parse(v: &Value, key: &str, parse: impl Fn(&Value, &str) -> Result<T, String>) -> Result<Self, String> {
        match v {
            Value::Map(entries) => entries
                .iter()
                .map(|(bp, value)| Ok((bp.clone(), parse(value, &format!("{key}[{bp}]"))?)))
                .collect::<Result<_, String>>()
                .map(Responsive::By),
            _ => parse(v, key).map(Responsive::One),
        }
    }
}
