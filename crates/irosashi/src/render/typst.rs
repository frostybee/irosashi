use std::fmt::Write;

use crate::render::Renderer;
use crate::token::{TokenStyle, TokensResult};

const DEFAULT_FONT: &str = "DejaVu Sans Mono";

/// Layout of the Typst block.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TypstOptions {
    /// Font family for the code. The default is DejaVu Sans Mono, which the Typst
    /// compiler bundles. An empty string keeps the document's font.
    pub font: String,
    /// Text size as a Typst length, for example `9pt` or `0.9em`. `None`, or a value
    /// that is not a number followed by a unit, keeps the document's size.
    pub size: Option<String>,
    /// Spaces written for a tab. Zero falls back to 4.
    pub tab_width: usize,
    /// Wraps the code in a block filled with the theme background.
    pub background: bool,
}

impl Default for TypstOptions {
    fn default() -> Self {
        Self {
            font: DEFAULT_FONT.to_owned(),
            size: None,
            tab_width: 4,
            background: true,
        }
    }
}

/// Typst markup that compiles on its own: one block holding a `text` call per styled
/// run and a `linebreak()` between lines. Source text is only ever written inside
/// string literals, so nothing in it can be read as markup.
#[derive(Debug, Default)]
pub struct TypstRenderer;

impl Renderer for TypstRenderer {
    type Options = TypstOptions;
    type Output = String;

    fn render(&mut self, result: &TokensResult, options: &TypstOptions) -> String {
        let tab_width = if options.tab_width == 0 {
            4
        } else {
            options.tab_width
        };
        let fg = result.fg();
        let bg = result.bg();
        let mut out = String::with_capacity(result.source.len() * 3 + 128);

        if options.background && !bg.is_empty() {
            let _ = write!(
                out,
                "#block(fill: rgb(\"{}\"), inset: 8pt, radius: 4pt, width: 100%)[",
                escape(bg, tab_width)
            );
        } else {
            out.push_str("#[");
        }
        out.push_str("\n#set text(");
        let mut args = Vec::new();
        if !fg.is_empty() {
            args.push(format!("fill: rgb(\"{}\")", escape(fg, tab_width)));
        }
        if !options.font.is_empty() {
            args.push(format!("font: \"{}\"", escape(&options.font, tab_width)));
        }
        if let Some(size) = options.size.as_deref().filter(|size| is_length(size)) {
            args.push(format!("size: {size}"));
        }
        // Code is not prose: no ligatures such as `--` or `fi`, no hyphenation where a
        // long line wraps.
        args.push("ligatures: false".to_owned());
        args.push("hyphenate: false".to_owned());
        out.push_str(&args.join(", "));
        out.push_str(")\n#set par(justify: false)\n");

        for (index, line) in result.lines.iter().enumerate() {
            if index > 0 {
                out.push_str("#linebreak()\n");
            }
            let text = result.line_text(line);
            // Neighbouring tokens with one style become one run.
            let mut tokens = line.tokens.iter().peekable();
            while let Some(first) = tokens.next() {
                let mut end = first.end;
                while let Some(next) = tokens.next_if(|next| next.style == first.style) {
                    end = next.end;
                }
                write_run(
                    &mut out,
                    &text[first.start..end],
                    first.style,
                    result,
                    tab_width,
                );
            }
        }
        out.push_str("]\n");
        out
    }
}

fn write_run(
    out: &mut String,
    text: &str,
    style: TokenStyle,
    result: &TokensResult,
    tab_width: usize,
) {
    let mut args: Vec<String> = Vec::new();
    if let Some(id) = style.color {
        let color = result.color(id);
        if !color.is_empty() && !color.eq_ignore_ascii_case(result.fg()) {
            args.push(format!("fill: rgb(\"{}\")", escape(color, tab_width)));
        }
    }
    let font_style = style.font_style;
    if font_style.is_bold() {
        args.push("weight: \"bold\"".to_owned());
    }
    if font_style.is_italic() {
        args.push("style: \"italic\"".to_owned());
    }

    let mut wrappers = 0;
    if let Some(id) = style.bg {
        let bg = result.color(id);
        if !bg.is_empty() && !bg.eq_ignore_ascii_case(result.bg()) {
            let _ = write!(out, "#highlight(fill: rgb(\"{}\"))[", escape(bg, tab_width));
            wrappers += 1;
        }
    }
    if font_style.is_underline() {
        out.push_str("#underline[");
        wrappers += 1;
    }
    if font_style.is_strikethrough() {
        out.push_str("#strike[");
        wrappers += 1;
    }

    if args.is_empty() {
        out.push_str("#\"");
        out.push_str(&escape(text, tab_width));
        out.push('"');
    } else {
        out.push_str("#text(");
        for arg in &args {
            out.push_str(arg);
            out.push_str(", ");
        }
        out.push('"');
        out.push_str(&escape(text, tab_width));
        out.push_str("\")");
    }
    for _ in 0..wrappers {
        out.push(']');
    }
}

/// Escapes text for the inside of a Typst string literal: the backslash, the quote
/// and control characters. A string knows no markup, so `#`, `$`, `*`, `[` and the
/// rest go in as written. Tabs become spaces, since a tab has no width in Typst text.
fn escape(text: &str, tab_width: usize) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\t' => out.extend(std::iter::repeat_n(' ', tab_width)),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                let _ = write!(out, "\\u{{{:x}}}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

/// A Typst length: digits with an optional fraction, then `pt`, `mm`, `cm`, `in` or
/// `em`. The value is written into code position, so anything else is refused.
fn is_length(value: &str) -> bool {
    let Some(unit_at) = value.find(|c: char| !c.is_ascii_digit() && c != '.') else {
        return false;
    };
    let (number, unit) = value.split_at(unit_at);
    let mut parts = number.splitn(2, '.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();
    !whole.is_empty()
        && fraction.is_none_or(|f| !f.is_empty() && !f.contains('.'))
        && matches!(unit, "pt" | "mm" | "cm" | "in" | "em")
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::{CodeToTypstOptions, Highlighter, HighlighterBuilder};

    fn highlighter() -> Highlighter {
        HighlighterBuilder::from_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))
            .build()
            .unwrap()
    }

    fn render(lang: &str, code: &str, options: TypstOptions) -> String {
        let mut opts = CodeToTypstOptions::new(lang, "github-dark");
        opts.typst = options;
        highlighter().code_to_typst(code, &opts).unwrap()
    }

    #[test]
    fn escapes_what_a_string_literal_needs() {
        assert_eq!(escape(r#"a\b "q""#, 4), r#"a\\b \"q\""#);
        assert_eq!(escape("a\tb", 2), "a  b");
        assert_eq!(escape("a\u{1}b\u{7f}\r\n", 4), r"a\u{1}b\u{7f}\r\n");
        let markup = "# $ * _ [ ] < > @ ~ ` = - + / // /*";
        assert_eq!(escape(markup, 4), markup);
        assert_eq!(escape("héllo 日本語 🎉", 4), "héllo 日本語 🎉");
    }

    #[test]
    fn accepts_only_plain_lengths() {
        for ok in ["9pt", "0.9em", "12.5pt", "3mm", "1cm", "1in"] {
            assert!(is_length(ok), "{ok}");
        }
        for bad in [
            "",
            "9",
            "pt",
            ".5pt",
            "9.pt",
            "9px",
            "9pt)",
            "1.2.3pt",
            "9 pt",
            "9pt + 1pt",
            "-1pt",
        ] {
            assert!(!is_length(bad), "{bad}");
        }
    }

    #[test]
    fn plain_text_is_a_block_of_strings() {
        let out = render("text", "a  b\n\n    c", TypstOptions::default());
        assert_eq!(
            out,
            concat!(
                "#block(fill: rgb(\"#24292e\"), inset: 8pt, radius: 4pt, width: 100%)[\n",
                "#set text(fill: rgb(\"#e1e4e8\"), font: \"DejaVu Sans Mono\", ligatures: false, hyphenate: false)\n",
                "#set par(justify: false)\n",
                "#\"a  b\"#linebreak()\n",
                "#linebreak()\n",
                "#\"    c\"]\n",
            )
        );
    }

    #[test]
    fn empty_input_is_an_empty_block() {
        let out = render("text", "", TypstOptions::default());
        assert!(out.ends_with("#set par(justify: false)\n]\n"), "{out}");
    }

    #[test]
    fn styled_runs_carry_only_what_differs_from_the_theme() {
        let out = render("rust", "fn a() {}", TypstOptions::default());
        assert!(
            out.contains("#text(fill: rgb(\"#f97583\"), \"fn\")"),
            "{out}"
        );
        // Text in the theme foreground needs no colour, and neighbours share a run.
        assert!(out.contains("#\"() {}\""), "{out}");
    }

    #[test]
    fn font_style_maps_to_text_arguments_and_wrappers() {
        let h = highlighter();
        let mut opts = CodeToTypstOptions::new("markdown", "github-dark");
        opts.typst = TypstOptions::default();
        let out = h.code_to_typst("**b** *i* ~~s~~", &opts).unwrap();
        assert!(out.contains("weight: \"bold\""), "{out}");
        assert!(out.contains("style: \"italic\""), "{out}");
    }

    #[test]
    fn options_set_font_size_and_background() {
        let out = render(
            "text",
            "\tx",
            TypstOptions {
                font: "Fira \"Code\"".to_owned(),
                size: Some("9pt".to_owned()),
                tab_width: 2,
                background: false,
            },
        );
        assert_eq!(
            out,
            concat!(
                "#[\n",
                "#set text(fill: rgb(\"#e1e4e8\"), font: \"Fira \\\"Code\\\"\", size: 9pt, ligatures: false, hyphenate: false)\n",
                "#set par(justify: false)\n",
                "#\"  x\"]\n",
            )
        );
        let bad = render(
            "text",
            "x",
            TypstOptions {
                size: Some("9pt) #evil(".to_owned()),
                ..TypstOptions::default()
            },
        );
        assert!(!bad.contains("evil"), "{bad}");
        let document_font = render(
            "text",
            "x",
            TypstOptions {
                font: String::new(),
                ..TypstOptions::default()
            },
        );
        assert!(!document_font.contains("font:"), "{document_font}");
    }
}
