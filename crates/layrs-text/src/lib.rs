mod field;

use layrs_style::{TextAlign, TextProps};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontStyle, FontWeight, LayoutContext, LineHeight,
    OverflowWrap, StyleProperty, TextWrapMode,
};

pub use field::{Caret, Field, FieldLine, Selection};
pub use parley;

const LONG_WORD: usize = 20;

pub type Ink = u16;
pub type TextLayout = parley::Layout<Ink>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    pub range: std::ops::Range<usize>,
    pub ink: Ink,
    pub size: Option<f32>,
    pub weight: Option<f32>,
    pub family: Option<String>,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
}

pub struct TextEngine {
    fonts: FontContext,
    layouts: LayoutContext<Ink>,
}

impl Default for TextEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TextEngine {
    pub fn new() -> Self {
        TextEngine { fonts: FontContext::new(), layouts: LayoutContext::new() }
    }

    pub fn sibling(&self) -> Self {
        TextEngine { fonts: self.fonts.clone(), layouts: LayoutContext::new() }
    }

    pub fn build(&mut self, text: &str, props: &TextProps) -> TextLayout {
        self.build_with(text, props, LONG_WORD, &[])
    }

    pub fn build_rich(&mut self, text: &str, props: &TextProps, spans: &[Span]) -> TextLayout {
        self.build_with(text, props, LONG_WORD, spans)
    }

    pub fn build_field(&mut self, text: &str, props: &TextProps) -> TextLayout {
        self.build_with(text, props, 0, &[])
    }

    fn build_with(&mut self, text: &str, props: &TextProps, breakable: usize, spans: &[Span]) -> TextLayout {
        let mut builder = self.layouts.ranged_builder(&mut self.fonts, text, 1.0, true);
        builder.push_default(StyleProperty::FontFamily(FontFamily::Source(props.family.as_str().into())));
        builder.push_default(StyleProperty::FontSize(props.size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(props.weight)));
        builder.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(props.line_height)));
        if props.italic {
            builder.push_default(StyleProperty::FontStyle(FontStyle::Italic));
        }
        if props.truncate {
            builder.push_default(StyleProperty::TextWrapMode(TextWrapMode::NoWrap));
        } else if breakable == 0 {
            builder.push_default(StyleProperty::OverflowWrap(OverflowWrap::BreakWord));
        } else {
            for word in text.split_whitespace().filter(|w| w.len() >= breakable && w.chars().count() >= breakable) {
                let start = word.as_ptr() as usize - text.as_ptr() as usize;
                builder.push(StyleProperty::OverflowWrap(OverflowWrap::BreakWord), start..start + word.len());
            }
        }
        for span in spans.iter().filter(|s| !s.range.is_empty()) {
            let mut push = |property: StyleProperty<'_, Ink>| builder.push(property, span.range.clone());
            push(StyleProperty::Brush(span.ink));
            if let Some(size) = span.size {
                push(StyleProperty::FontSize(size));
            }
            if let Some(weight) = span.weight {
                push(StyleProperty::FontWeight(FontWeight::new(weight)));
            }
            if let Some(family) = &span.family {
                push(StyleProperty::FontFamily(FontFamily::Source(family.as_str().into())));
            }
            if span.italic {
                push(StyleProperty::FontStyle(FontStyle::Italic));
            }
            if span.underline {
                push(StyleProperty::Underline(true));
            }
            if span.strike {
                push(StyleProperty::Strikethrough(true));
            }
        }
        builder.build(text)
    }
}

pub fn break_lines(layout: &mut TextLayout, max_width: Option<f32>, align: TextAlign) {
    let alignment = match align {
        TextAlign::Start => Alignment::Start,
        TextAlign::Center => Alignment::Center,
        TextAlign::End => Alignment::End,
    };
    layout.set_alignment(alignment, AlignmentOptions::default());
    layout.break_all_lines(max_width);
}

#[cfg(test)]
mod tests {
    use super::*;
    use layrs_style::{Ctx, Props, Resolved, Theme};

    #[test]
    fn wraps_text_to_width() {
        let theme = Theme::default();
        let style = Resolved::new(&Props::default(), Ctx { theme: &theme, dark: false, width: 800.0 });
        let mut engine = TextEngine::new();
        let mut layout = engine.build("Hola mundo desde Layrs, una librería de interfaces", &style.text);
        break_lines(&mut layout, None, TextAlign::Start);
        let one_line = layout.height();
        assert!(layout.width() > 100.0);
        break_lines(&mut layout, Some(100.0), TextAlign::Start);
        assert!(layout.height() > one_line);
    }

    const PIECES: [&str; 12] =
        ["a", "palabra ", "\n", "\n\n", "  ", "una frase larga que se parte en líneas", "😀", "ñ", ".", "foo-bar ", "\n x", "9"];

    fn random(seed: &mut u32) -> usize {
        *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (*seed >> 16) as usize
    }

    fn sample(seed: &mut u32) -> String {
        (0..random(seed) % 14).map(|_| PIECES[random(seed) % PIECES.len()]).collect()
    }

    fn same(engine: &mut TextEngine, field: &mut Field, props: &TextProps, text: &str, width: f32, align: TextAlign, seed: &mut u32) {
        use parley::{Affinity, Cursor, Selection as Whole};
        let mut whole = engine.build_field(text, props);
        break_lines(&mut whole, Some(width), align);
        let near = |a: f64, b: f64| (a - b).abs() < 0.3 * whole.len() as f64;
        assert_eq!(field.line_count(), whole.len(), "{text:?}");
        assert!(near(field.height() as f64, whole.height() as f64), "{text:?}");
        assert!(near(field.height_at(engine, width, f32::MAX) as f64, whole.height() as f64), "{text:?}");
        field.fit(engine, Some(width), align);
        let ranges: Vec<_> = field.lines(None).map(|l| l.range).collect();
        assert_eq!(ranges, whole.lines().map(|l| l.text_range()).collect::<Vec<_>>(), "{text:?}");
        for (l, w) in field.lines(None).zip(whole.lines()) {
            let (l, w) = (l.line.metrics(), w.metrics());
            assert!((l.offset - w.offset).abs() < 0.05 && (l.advance - w.advance).abs() < 0.05, "{align:?} {l:?} {w:?}");
        }
        for at in text.char_indices().map(|(i, _)| i).chain([text.len()]) {
            let c = Cursor::from_byte_index(&whole, at, Affinity::Downstream);
            let s: Selection = field.caret(at).into();
            assert_eq!(s.focus().index(), c.index(), "{text:?} {at}");
            let (a, b) = (field.caret_box(s.focus(), 1.0), c.geometry(&whole, 1.0));
            assert!((a.x0 - b.x0).abs() < 0.1 && near(a.y0, b.y0) && near(a.y1, b.y1), "{text:?} {at} {a:?} {b:?}");
            let w = Whole::from(c);
            let check = |name: &str, s: Selection, w: Whole| {
                assert_eq!(s.text_range(), w.text_range(), "{name} {text:?} {at} {width}");
            };
            check("right", field.step(s, true, false, true), w.next_visual(&whole, true));
            check("left", field.step(s, false, false, true), w.previous_visual(&whole, true));
            check("word right", field.step(s, true, true, true), w.next_visual_word(&whole, true));
            check("word left", field.step(s, false, true, true), w.previous_visual_word(&whole, true));
            check("home", field.line_start(s, true), w.line_start(&whole, true));
            check("end", field.line_end(s, true), w.line_end(&whole, true));
            for n in [-3, -1, 1, 2, isize::MAX, isize::MIN] {
                check(&format!("lines {n} {align:?} {:?} {:?}", field.caret_box(s.focus(), 0.0), c.geometry(&whole, 0.0)), field.move_lines(s, n, true), w.move_lines(&whole, n, true));
            }
            if at < text.len() {
                assert_eq!(field.previous_word(s.focus()), c.previous_logical_word(&whole).index(), "{text:?} {at}");
            }
            assert_eq!(field.next_word(s.focus()), c.next_logical_word(&whole).index(), "{text:?} {at}");
            let to = random(seed) % (text.len() + 1);
            if text.is_char_boundary(to) && to > at {
                let mut boxes = Vec::new();
                field.boxes(at..to, None, |b, _| boxes.push(b));
                let marked = Whole::new(c, Cursor::from_byte_index(&whole, to, Affinity::Upstream)).geometry(&whole);
                let area = |b: &parley::BoundingBox| (b.x1 - b.x0) * (b.y1 - b.y0);
                let (a, b) = (boxes.iter().map(area).sum::<f64>(), marked.iter().map(|(b, _)| area(b)).sum::<f64>());
                assert!(near(a / width as f64, b / width as f64), "{text:?} {at}..{to}: {boxes:?} {marked:?}");
            }
        }
        let middles: Vec<f32> =
            whole.lines().map(|l| (l.metrics().block_min_coord + l.metrics().block_max_coord) / 2.0).collect();
        for _ in 0..20 {
            let (x, y) = ((random(seed) % 260) as f32 - 10.0, middles[random(seed) % middles.len()]);
            let at = |name: &str, s: Selection, w: Whole| assert_eq!(s.text_range(), w.text_range(), "{name} {text:?} {x},{y} {width}");
            at("point", field.caret_at(x, y).into(), Whole::from_point(&whole, x, y));
            at("word", field.word_at(x, y), Whole::word_from_point(&whole, x, y));
            at("paragraph", field.paragraph_at(y), Whole::hard_line_from_point(&whole, x, y));
            let (x2, y2) = (width - x, middles[random(seed) % middles.len()]);
            at("target", field.word_at(x2, y2), Whole::word_from_point(&whole, x2, y2));
            at("drag", field.extend_to(field.word_at(x, y), x2, y2), Whole::word_from_point(&whole, x, y).extend_to_point(&whole, x2, y2));
        }
    }

    #[test]
    fn fields_behave_like_one_layout() {
        let theme = Theme::default();
        let style = Resolved::new(&Props::default(), Ctx { theme: &theme, dark: false, width: 800.0 });
        let mut engine = TextEngine::new();
        let mut field = Field::default();
        let mut seed = 5;
        for round in 0..300 {
            let align = [TextAlign::Start, TextAlign::Center, TextAlign::End][round % 3];
            let text = sample(&mut seed);
            let width = 60.0 + (random(&mut seed) % 200) as f32;
            field.update(&mut engine, text.clone(), &style.text, Some(width), align);
            same(&mut engine, &mut field, &style.text, &text, width, align, &mut seed);
        }
    }

    #[test]
    fn long_paragraphs_edited_in_pieces_stay_the_same() {
        let words = ["a ", "palabra ", "una frase larga ", "😀 ", "ñandú, ", "foo-bar ", "   ", "9 ", "larguísimasinespaciosquenocabeenlalínea "];
        let rounds = move |first: usize| {
            let theme = Theme::default();
            let style = Resolved::new(&Props::default(), Ctx { theme: &theme, dark: false, width: 800.0 });
            let (mut engine, mut field, mut pieces) = (TextEngine::new(), Field::default(), 0);
            let mut seed = 11 + first as u32;
            for round in first..first + 3 {
                let align = [TextAlign::Start, TextAlign::Start, TextAlign::Center][round % 3];
                let mut width = 90.0 + (random(&mut seed) % 200) as f32;
                let mut text: String = (0..70).map(|_| words[random(&mut seed) % words.len()]).collect();
                field.update(&mut engine, text.clone(), &style.text, Some(width), align);
                for step in 0..16 {
                    let near = |at: usize, text: &str| (at..=text.len()).find(|i| text.is_char_boundary(*i)).unwrap();
                    let from = near(random(&mut seed) % (text.len() + 1), &text);
                    let to = near((from + [0, 0, 0, 1, 30][random(&mut seed) % 5]).min(text.len()), &text);
                    let insert = ["x", " ", "\n", "", "palabra nueva ", "\n\nz", "שלום", "a"][random(&mut seed) % if step > 12 { 8 } else { 6 }];
                    text.replace_range(from..to, insert);
                    if step == 9 {
                        width += 25.0;
                    }
                    field.update(&mut engine, text.clone(), &style.text, Some(width), align);
                    pieces += field.pieces();
                    if !text.contains('ש') {
                        same(&mut engine, &mut field, &style.text, &text, width, align, &mut seed);
                    } else {
                        assert_eq!(field.pieces(), 0, "right-to-left text stays whole");
                        text = text.replace("שלום", "");
                        field.update(&mut engine, text.clone(), &style.text, Some(width), align);
                    }
                }
            }
            pieces
        };
        let pieces: usize = std::thread::scope(|s| {
            let running: Vec<_> = [0, 3, 6, 9].map(|first| s.spawn(move || rounds(first))).into();
            running.into_iter().map(|t| t.join().unwrap()).sum()
        });
        assert!(pieces > 200, "{pieces}");
    }

    #[test]
    fn erasing_a_word_at_the_end_keeps_the_previous_one() {
        let theme = Theme::default();
        let style = Resolved::new(&Props::default(), Ctx { theme: &theme, dark: false, width: 800.0 });
        let mut engine = TextEngine::new();
        let mut field = Field::default();
        for (text, start) in [("foo x", 4), ("foo xy", 4), ("foo x ", 4), ("foo\nx", 4), ("foo\n", 0), ("x", 0), ("", 0)] {
            field.update(&mut engine, text.into(), &style.text, None, TextAlign::Start);
            assert_eq!(field.previous_word(field.caret(usize::MAX)), start, "{text:?}");
        }
    }

    #[test]
    fn only_long_words_break() {
        let theme = Theme::default();
        let style = Resolved::new(&Props::default(), Ctx { theme: &theme, dark: false, width: 800.0 });
        let mut engine = TextEngine::new();
        let mut lines = |text: &str, width: f32| {
            let mut layout = engine.build(text, &style.text);
            break_lines(&mut layout, Some(width), TextAlign::Start);
            (layout.len(), layout.width())
        };
        assert_eq!(lines("Guardar", 10.0).0, 1);
        assert_eq!(lines("Guardar cambios", 10.0).0, 2);
        let (count, width) = lines("ñandú https://example.com/una/ruta/muy/larga/sin/espacios?id=0123456789abcdef", 120.0);
        assert!(count > 3 && width <= 120.0, "{count} {width}");
    }
}
