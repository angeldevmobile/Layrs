use std::collections::HashMap;
use std::sync::OnceLock;

use kurbo::BezPath;

pub const VIEWBOX: f64 = 24.0;
pub const LICENSE: &str = include_str!("../data/LICENSE-lucide");

static DATA: &str = include_str!("../data/lucide.txt");

pub struct Icon {
    pub stroke: BezPath,
    pub fill: BezPath,
}

enum Entry {
    Icon(&'static str, &'static str, OnceLock<Icon>),
    Alias(&'static str),
}

fn index() -> &'static HashMap<&'static str, Entry> {
    static INDEX: OnceLock<HashMap<&'static str, Entry>> = OnceLock::new();
    INDEX.get_or_init(|| {
        DATA.lines()
            .filter_map(|line| {
                let mut parts = line.split('\t');
                let name = parts.next()?;
                let first = parts.next()?;
                let entry = match first.strip_prefix('=') {
                    Some(target) => Entry::Alias(target),
                    None => Entry::Icon(first, parts.next().unwrap_or(""), OnceLock::new()),
                };
                Some((name, entry))
            })
            .collect()
    })
}

fn parse(d: &str) -> BezPath {
    let mut path = BezPath::new();
    for part in d.split('|').filter(|p| !p.is_empty()) {
        if let Ok(p) = BezPath::from_svg(part) {
            path.extend(p.iter());
        }
    }
    path
}

pub fn get(name: &str) -> Option<&'static Icon> {
    match index().get(name)? {
        Entry::Alias(target) => get(target),
        Entry::Icon(stroke, fill, cell) => Some(cell.get_or_init(|| {
            let fill = parse(fill);
            let mut stroke = parse(stroke);
            stroke.extend(fill.iter());
            Icon { stroke, fill }
        })),
    }
}

pub fn exists(name: &str) -> bool {
    index().contains_key(name)
}

pub fn names() -> Vec<&'static str> {
    let mut names: Vec<_> = index().keys().copied().collect();
    names.sort_unstable();
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::Shape;

    #[test]
    fn every_icon_parses_inside_the_viewbox() {
        for (name, entry) in index() {
            if let Entry::Icon(stroke, fill, _) = entry {
                for d in [stroke, fill].into_iter().flat_map(|d| d.split('|')).filter(|d| !d.is_empty()) {
                    BezPath::from_svg(d).unwrap_or_else(|e| panic!("{name}: {e:?}"));
                }
            }
            let icon = get(name).unwrap_or_else(|| panic!("{name}: alias roto"));
            let b = icon.stroke.bounding_box();
            assert!(b.x0 >= -0.5 && b.y0 >= -0.5 && b.x1 <= 24.5 && b.y1 <= 24.5, "{name}: {b:?}");
        }
        assert!(names().len() > 2000);
    }

    #[test]
    fn aliases_and_filled_parts() {
        assert!(exists("git-commit") && get("git-commit").is_some());
        assert!(get("no-existe").is_none());
        let brain = get("brain-circuit").unwrap();
        assert!(!brain.fill.is_empty());
    }
}
