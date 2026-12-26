use layrs_style::{TextAlign, TextProps};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontStyle, FontWeight, LayoutContext, LineHeight,
    OverflowWrap, StyleProperty, TextWrapMode,
};

pub use parley;

const LONG_WORD: usize = 20;

pub type TextLayout = parley::Layout<()>;

pub struct TextEngine {
    fonts: FontContext,
    layouts: LayoutContext<()>,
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

    pub fn build(&mut self, text: &str, props: &TextProps) -> TextLayout {
        self.build_with(text, props, LONG_WORD)
    }

    pub fn build_field(&mut self, text: &str, props: &TextProps) -> TextLayout {
        self.build_with(text, props, 0)
    }

    fn build_with(&mut self, text: &str, props: &TextProps, breakable: usize) -> TextLayout {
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
