use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::ops::Range;

use crate::config::{ResolvedBlock, TypstConfig};
use crate::escape::escape_typst_string;
use crate::highlighter::{FontStyle, Style, Token};
use crate::marker::{self, ResolvedLine, Segment};
use crate::render::digit_count;
use crate::tokenize::Tokens;
use crate::types::{LinkAnnotation, MarkerType, TypstTokens};

const CODE_BLOCK_TYP: &str = include_str!("../assets/typst/code-block.typ");

/// Advance width of one monospace character, used for gutter and indent widths.
const CHAR_WIDTH: &str = "0.6em";
const DIGIT_WIDTH: &str = "0.65em";
const DIM: &str = ".transparentize(60%)";

pub fn preamble() -> &'static str {
    CODE_BLOCK_TYP
}

/// A rendered Typst code block and where each token's text sits in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypstBlock {
    /// The `#code-block(...)` call.
    pub typst: String,
    /// The code that was highlighted, after tab expansion, file-name extraction,
    /// diff prefix and notation comment removal. Token lines and columns index
    /// into it.
    pub code: String,
    /// One entry per token or inline-marker segment, in output order.
    pub tokens: Vec<TypstToken>,
}

/// One token's text in [`TypstBlock::typst`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypstToken {
    /// Byte range of the token text in the Typst output: the body of the raw
    /// literal or of the string.
    pub output: Range<usize>,
    /// 0-based line in [`TypstBlock::code`].
    pub line: usize,
    /// Byte range within that line.
    pub column: Range<usize>,
    /// `true` for a raw literal, whose bytes equal the code bytes one to one.
    /// `false` for a string, whose body is escaped.
    pub exact: bool,
}

struct LineCtx<'a> {
    resolved: &'a ResolvedBlock,
    typst: &'a TypstConfig,
    fg: &'a str,
    markers: Option<HashMap<usize, ResolvedLine>>,
    focus_set: Option<HashSet<usize>>,
    has_focus: bool,
    raw_lang: Option<&'a str>,
}

struct Out {
    sb: String,
    table: Vec<TypstToken>,
}

/// Where a piece of token text comes from: line index and byte column.
#[derive(Clone, Copy)]
struct Origin {
    line: usize,
    column: usize,
}

/// `raw_lang` names a language the highlighter does not know; each token's text is
/// then written as `#raw(lang: ...)` so Typst can highlight it.
pub fn render_block(
    tokens: &Tokens,
    resolved: &ResolvedBlock,
    typst: &TypstConfig,
    raw_lang: Option<&str>,
) -> TypstBlock {
    let mut out = Out {
        sb: String::with_capacity(4096),
        table: Vec::new(),
    };
    let sb = &mut out.sb;
    let line_count = tokens.line_count();

    sb.push_str("#code-block(");
    if !resolved.lang.is_empty() {
        write!(sb, "lang: \"{}\", ", escape_typst_string(&resolved.lang)).unwrap();
    }
    if !resolved.title.is_empty() {
        write!(sb, "title: \"{}\", ", escape_typst_string(&resolved.title)).unwrap();
    }
    let mode = if crate::color::is_light(tokens.light_bg()) {
        "light"
    } else {
        "dark"
    };
    write!(
        sb,
        "fg: rgb(\"{}\"), bg: rgb(\"{}\"), mode: \"{mode}\"",
        tokens.light_fg(),
        tokens.light_bg()
    )
    .unwrap();
    if resolved.line_numbers {
        let end_num = resolved.start_line_number + line_count.saturating_sub(1);
        let digits = digit_count(resolved.start_line_number).max(digit_count(end_num));
        write!(
            sb,
            ", numbers: true, gutter-width: {} * {}",
            digits, DIGIT_WIDTH
        )
        .unwrap();
    }
    write!(sb, ", lines: {line_count}").unwrap();
    if let Some(font) = typst.font() {
        write!(sb, ", font: \"{}\"", escape_typst_string(font)).unwrap();
    }
    if let Some(size) = typst.size() {
        write!(sb, ", size: {size}").unwrap();
    }
    sb.push_str(")[\n");

    let lctx = LineCtx {
        resolved,
        typst,
        fg: tokens.light_fg(),
        markers: marker::resolve_line_markers(&resolved.line_markers),
        focus_set: marker::resolve_focus_set(&resolved.focus_lines),
        has_focus: !resolved.focus_lines.is_empty(),
        raw_lang,
    };

    for i in 0..line_count {
        render_line(&mut out, tokens, i, resolved.start_line_number + i, &lctx);
    }

    out.sb.push(']');
    let code = (0..line_count)
        .map(|i| tokens.line_text(i))
        .collect::<Vec<_>>()
        .join("\n");
    TypstBlock {
        typst: out.sb,
        code,
        tokens: out.table,
    }
}

fn render_line(
    out: &mut Out,
    tokens: &Tokens,
    line_idx: usize,
    line_num: usize,
    lctx: &LineCtx<'_>,
) {
    let line_text = tokens.line_text(line_idx);
    let line_tokens = tokens.tokens(line_idx);

    let mut args: Vec<String> = Vec::new();
    if lctx.resolved.line_numbers {
        args.push(format!("num: {line_num}"));
    }
    if let Some(entry) = lctx.markers.as_ref().and_then(|m| m.get(&line_num))
        && entry.has_mark
    {
        args.push(format!("mark: \"{}\"", marker_name(entry.marker_type)));
        if let Some(color) = lctx.typst.marker_color(entry.marker_type) {
            args.push(format!("fill: rgb(\"{color}\")"));
        }
        if !entry.label.is_empty() {
            args.push(format!("label: \"{}\"", escape_typst_string(&entry.label)));
        }
    }
    let blank = line_text.trim().is_empty();
    let indent = if blank {
        0
    } else {
        indent_chars(line_text, lctx.resolved)
    };
    if indent > 0 {
        args.push(format!("indent: {indent} * {CHAR_WIDTH}"));
    }

    out.sb.push_str("#code-line");
    if !args.is_empty() {
        write!(out.sb, "({})", args.join(", ")).unwrap();
    }
    out.sb.push('[');

    let dimmed = lctx.has_focus
        && !lctx
            .focus_set
            .as_ref()
            .is_some_and(|f| f.contains(&line_num));

    let line_links = lctx
        .resolved
        .links
        .get(line_idx)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    if blank {
        out.sb.push_str("#text(\" \")");
    } else if lctx.resolved.inline_markers.is_empty() && line_links.is_empty() {
        for token in line_tokens {
            let text = token.text(line_text);
            if !text.is_empty() {
                let origin = Origin {
                    line: line_idx,
                    column: token.start,
                };
                write_token(out, text, &token.light, lctx, dimmed, origin);
            }
        }
    } else {
        render_with_inline_markers(
            out,
            line_idx,
            line_text,
            line_tokens,
            line_links,
            lctx,
            dimmed,
        );
    }

    out.sb.push_str("]\n");
}

fn render_with_inline_markers(
    out: &mut Out,
    line_idx: usize,
    line_text: &str,
    line_tokens: &[Token],
    line_links: &[LinkAnnotation],
    lctx: &LineCtx<'_>,
    dimmed: bool,
) {
    let mut plain_text = String::new();
    let mut token_ranges: Vec<(usize, usize)> = Vec::new();
    let mut renderable: Vec<&Token> = Vec::new();
    for token in line_tokens {
        let text = token.text(line_text);
        if text.is_empty() {
            continue;
        }
        let start = plain_text.len();
        plain_text.push_str(text);
        token_ranges.push((start, plain_text.len()));
        renderable.push(token);
    }

    let Some(annotated) = marker::process_inline_markers_and_links(
        &plain_text,
        &token_ranges,
        &lctx.resolved.inline_markers,
        line_links,
    ) else {
        for token in renderable {
            let origin = Origin {
                line: line_idx,
                column: token.start,
            };
            write_token(
                out,
                token.text(line_text),
                &token.light,
                lctx,
                dimmed,
                origin,
            );
        }
        return;
    };

    for at in &annotated {
        let token = renderable[at.token_idx];
        let token_plain_start = token_ranges[at.token_idx].0;
        for seg in &at.segments {
            // Segment offsets index the concatenated line; map them back to the
            // token's own position in the line.
            let origin = Origin {
                line: line_idx,
                column: token.start + (seg.start - token_plain_start),
            };
            debug_assert!(line_text.is_char_boundary(origin.column));
            write_segment(out, &plain_text, seg, &token.light, lctx, dimmed, origin);
        }
    }
}

fn write_segment(
    out: &mut Out,
    plain_text: &str,
    seg: &Segment,
    style: &Style,
    lctx: &LineCtx<'_>,
    dimmed: bool,
    origin: Origin,
) {
    let text = &plain_text[seg.start..seg.end];
    if text.is_empty() {
        return;
    }
    match &seg.marker {
        Some(ann) => {
            if let Some(url) = &ann.link {
                write!(out.sb, "#link(\"{}\")[", escape_typst_string(url)).unwrap();
            }
            match ann.kind {
                Some(kind) => {
                    match lctx.typst.marker_color(kind) {
                        Some(color) => {
                            write!(out.sb, "#highlight(fill: rgb(\"{color}\"))[").unwrap()
                        }
                        None => {
                            write!(out.sb, "#kz-inline-mark(\"{}\")[", marker_name(kind)).unwrap()
                        }
                    }
                    write_token(out, text, style, lctx, dimmed, origin);
                    out.sb.push(']');
                }
                None => write_token(out, text, style, lctx, dimmed, origin),
            }
            if ann.link.is_some() {
                out.sb.push(']');
            }
        }
        None => write_token(out, text, style, lctx, dimmed, origin),
    }
}

/// A raw literal holds its text verbatim: it cannot contain the backtick that
/// closes it, and control characters have no escape inside it.
fn fits_raw(text: &str) -> bool {
    !text.contains('`') && !text.chars().any(char::is_control)
}

fn write_token(
    out: &mut Out,
    text: &str,
    style: &Style,
    lctx: &LineCtx<'_>,
    dimmed: bool,
    origin: Origin,
) {
    let fg = lctx.fg;
    let mut args: Vec<String> = Vec::new();
    let color = style
        .color
        .as_deref()
        .filter(|c| !c.eq_ignore_ascii_case(fg));
    match (color, dimmed) {
        (Some(c), true) => args.push(format!("fill: rgb(\"{c}\"){DIM}")),
        (Some(c), false) => args.push(format!("fill: rgb(\"{c}\")")),
        (None, true) => args.push(format!("fill: rgb(\"{fg}\"){DIM}")),
        (None, false) => {}
    }
    let fs = style.font_style;
    if fs.contains(FontStyle::BOLD) {
        args.push("weight: \"bold\"".to_owned());
    }
    if fs.contains(FontStyle::ITALIC) {
        args.push("style: \"italic\"".to_owned());
    }

    let sb = &mut out.sb;
    let mut wrappers = 0;
    if let Some(bg) = style.bg.as_deref().filter(|bg| !bg.is_empty()) {
        write!(sb, "#highlight(fill: rgb(\"{bg}\"))[").unwrap();
        wrappers += 1;
    }
    if fs.contains(FontStyle::UNDERLINE) {
        sb.push_str("#underline[");
        wrappers += 1;
    }
    if fs.contains(FontStyle::STRIKETHROUGH) {
        sb.push_str("#strike[");
        wrappers += 1;
    }

    let exact =
        lctx.raw_lang.is_none() && lctx.typst.tokens() == TypstTokens::Raw && fits_raw(text);
    let body = if let Some(lang) = lctx.raw_lang {
        if !args.is_empty() {
            write!(sb, "#text({})[", args.join(", ")).unwrap();
        }
        write!(sb, "#raw(lang: \"{}\", \"", escape_typst_string(lang)).unwrap();
        let start = sb.len();
        sb.push_str(&escape_typst_string(text));
        let body = start..sb.len();
        sb.push_str("\")");
        if !args.is_empty() {
            sb.push(']');
        }
        body
    } else if exact {
        if !args.is_empty() {
            write!(sb, "#text({})[", args.join(", ")).unwrap();
        }
        sb.push('`');
        let start = sb.len();
        sb.push_str(text);
        let body = start..sb.len();
        sb.push('`');
        if !args.is_empty() {
            sb.push(']');
        }
        body
    } else {
        sb.push_str("#text(");
        for arg in &args {
            sb.push_str(arg);
            sb.push_str(", ");
        }
        sb.push('"');
        let start = sb.len();
        sb.push_str(&escape_typst_string(text));
        let body = start..sb.len();
        sb.push_str("\")");
        body
    };

    for _ in 0..wrappers {
        sb.push(']');
    }

    out.table.push(TypstToken {
        output: body,
        line: origin.line,
        column: origin.column..origin.column + text.len(),
        exact,
    });
}

fn indent_chars(line_text: &str, resolved: &ResolvedBlock) -> usize {
    let mut indent = resolved.hanging_indent;
    if resolved.preserve_indent {
        indent += line_text.len() - line_text.trim_start_matches([' ', '\t']).len();
    }
    indent
}

fn marker_name(mt: MarkerType) -> &'static str {
    match mt {
        MarkerType::Mark => "mark",
        MarkerType::Warning => "warning",
        MarkerType::Error => "error",
        MarkerType::Del => "del",
        MarkerType::Ins => "ins",
    }
}

#[cfg(all(test, feature = "irosashi"))]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::tokenize;
    use crate::types::{InlineMarker, LineMarker, LineRange, Themes};

    fn highlighter() -> irosashi::Highlighter {
        irosashi::Highlighter::new().unwrap()
    }

    fn render(code: &str, lang: &str, resolved: ResolvedBlock) -> String {
        let hl = highlighter();
        let tokens = tokenize::tokenize(&hl, code, lang, &Themes::single("github-light")).unwrap();
        render_block(&tokens, &resolved, &TypstConfig::default(), None).typst
    }

    fn render_with(code: &str, resolved: ResolvedBlock, typst: &TypstConfig) -> String {
        let hl = highlighter();
        let tokens =
            tokenize::tokenize(&hl, code, "text", &Themes::single("github-light")).unwrap();
        render_block(&tokens, &resolved, typst, None).typst
    }

    #[test]
    fn font_and_size_are_header_args_only_when_set() {
        let out = render("x", "text", resolved("text"));
        assert!(!out.contains("font:") && !out.contains("size:"), "{out}");

        let mut typst = TypstConfig::default();
        typst.set_font("Fira \"Code\"").unwrap();
        typst.set_size("10.5pt").unwrap();
        let out = render_with("x", resolved("text"), &typst);
        assert!(
            out.contains("lines: 1, font: \"Fira \\\"Code\\\"\", size: 10.5pt)[\n"),
            "{out}"
        );
    }

    #[test]
    fn marker_color_overrides_replace_the_palette_lookup() {
        let mut typst = TypstConfig::default();
        typst.set_marker_color("mark", "#abcdef").unwrap();
        let mut r = resolved("text");
        r.line_markers = vec![
            LineMarker {
                marker_type: MarkerType::Mark,
                lines: vec![LineRange::single(1)],
                label: String::new(),
            },
            LineMarker {
                marker_type: MarkerType::Ins,
                lines: vec![LineRange::single(2)],
                label: String::new(),
            },
        ];
        let out = render_with("a\nb", r, &typst);
        assert!(
            out.contains("#code-line(mark: \"mark\", fill: rgb(\"#abcdef\"))["),
            "{out}"
        );
        assert!(out.contains("#code-line(mark: \"ins\")["), "{out}");

        let mut r = resolved("text");
        r.inline_markers = vec![InlineMarker {
            marker_type: MarkerType::Mark,
            text: "b".into(),
            is_regex: false,
        }];
        let out = render_with("a b", r, &typst);
        assert!(
            out.contains("#highlight(fill: rgb(\"#abcdef\"))[`b`]"),
            "{out}"
        );
    }

    fn resolved(lang: &str) -> ResolvedBlock {
        let mut r = Config::default().resolve(lang, None);
        r.lang = lang.to_owned();
        r
    }

    #[test]
    fn preamble_defines_functions() {
        assert!(preamble().contains("#let code-block("));
        assert!(preamble().contains("#let code-line("));
        assert!(preamble().contains("#let kz-marker-colors"));
        assert!(preamble().contains("#let kz-inline-mark(kind, body)"));
    }

    #[test]
    fn empty_line_emits_placeholder() {
        let out = render("a\n\n   \nb", "text", resolved("text"));
        assert_eq!(out.matches("#code-line[#text(\" \")]").count(), 2);
    }

    #[test]
    fn no_whitespace_between_text_calls() {
        let out = render("let x = 1;", "javascript", resolved("javascript"));
        let line = out.lines().nth(1).unwrap();
        assert!(line.starts_with("#code-line["), "{line}");
        assert!(
            !line.contains(")#text(\" ") || !line.contains(") #text("),
            "{line}"
        );
        assert!(!line.contains("] #"), "{line}");
    }

    #[test]
    fn indentation_preserved_in_raw_literal() {
        let mut r = resolved("text");
        r.preserve_indent = false;
        let out = render("    four  spaces", "text", r);
        assert!(out.contains("[`    four  spaces`]"), "{out}");
    }

    #[test]
    fn preserve_indent_and_hanging_indent_become_indent_arg() {
        let mut r = resolved("text");
        r.hanging_indent = 2;
        let out = render("    x\ny", "text", r);
        assert!(
            out.contains("#code-line(indent: 6 * 0.6em)[`    x`]"),
            "{out}"
        );
        assert!(out.contains("#code-line(indent: 2 * 0.6em)[`y`]"), "{out}");
    }

    #[test]
    fn unfocused_line_uses_transparentize() {
        let mut r = resolved("javascript");
        r.focus_lines = vec![LineRange::single(1)];
        let out = render("let a = 1;\nlet b = 2;", "javascript", r);
        let lines: Vec<&str> = out.lines().collect();
        assert!(!lines[1].contains("transparentize"), "{}", lines[1]);
        assert!(
            lines[2].contains("rgb(\"#d73a49\").transparentize(60%)"),
            "{}",
            lines[2]
        );
        assert!(!lines[2].contains("#text(\" "), "{}", lines[2]);
    }

    #[test]
    fn font_styles_are_text_args() {
        let out = render("**bold** *it*", "markdown", resolved("markdown"));
        assert!(out.contains("weight: \"bold\")[`bold`]"), "{out}");
        assert!(out.contains("style: \"italic\")[`it`]"), "{out}");
    }

    #[test]
    fn gutter_width_from_digit_count() {
        let mut r = resolved("text");
        r.line_numbers = true;
        r.start_line_number = 98;
        let out = render("a\nb\nc", "text", r);
        assert!(
            out.contains("numbers: true, gutter-width: 3 * 0.65em, lines: 3)[\n"),
            "{out}"
        );
        assert!(out.contains("#code-line(num: 100)[`c`]"), "{out}");
    }

    #[test]
    fn line_markers_and_labels() {
        let mut r = resolved("text");
        r.line_markers = vec![
            LineMarker {
                marker_type: MarkerType::Ins,
                lines: vec![LineRange::new(1, 2)],
                label: "new".into(),
            },
            LineMarker {
                marker_type: MarkerType::Error,
                lines: vec![LineRange::single(3)],
                label: String::new(),
            },
        ];
        let out = render("a\nb\nc", "text", r);
        assert!(
            out.contains("#code-line(mark: \"ins\", label: \"new\")[`a`]"),
            "{out}"
        );
        assert!(out.contains("#code-line(mark: \"ins\")[`b`]"), "{out}");
        assert!(out.contains("#code-line(mark: \"error\")[`c`]"), "{out}");
    }

    #[test]
    fn inline_markers_wrap_segments() {
        let mut r = resolved("text");
        r.inline_markers = vec![InlineMarker {
            marker_type: MarkerType::Mark,
            text: "b c".into(),
            is_regex: false,
        }];
        let out = render("a b c d", "text", r);
        assert!(
            out.contains("`a `#kz-inline-mark(\"mark\")[`b c`]` d`"),
            "{out}"
        );
    }

    #[test]
    fn header_escapes_title_and_lang() {
        let mut r = resolved("rust");
        r.title = "say \"hi\"\\now".into();
        let out = render("x", "rust", r);
        assert!(
            out.starts_with(
                "#code-block(lang: \"rust\", title: \"say \\\"hi\\\"\\\\now\", fg: rgb(\"#"
            ),
            "{out}"
        );
    }

    #[test]
    fn string_content_is_escaped() {
        let mut typst = TypstConfig::default();
        typst.set_tokens("string").unwrap();
        let out = render_with("s = \"a\\b\"", resolved("text"), &typst);
        assert!(out.contains("#text(\"s = \\\"a\\\\b\\\"\")"), "{out}");
    }

    #[test]
    fn raw_content_is_verbatim() {
        let out = render("s = \"a\\b\" // #x $y [z]", "text", resolved("text"));
        assert!(out.contains("[`s = \"a\\b\" // #x $y [z]`]"), "{out}");
    }

    #[test]
    fn backtick_and_control_tokens_fall_back_to_strings() {
        let hl = highlighter();
        let tokens =
            tokenize::tokenize(&hl, "a `b` c", "text", &Themes::single("github-light")).unwrap();
        let block = render_block(&tokens, &resolved("text"), &TypstConfig::default(), None);
        assert!(
            block.typst.contains("#text(\"a `b` c\")"),
            "{}",
            block.typst
        );
        assert!(!block.tokens[0].exact);
        assert!(fits_raw("  x  "));
        assert!(!fits_raw("a\u{7}b"));
    }

    fn render_raw_lang(code: &str, r: ResolvedBlock) -> TypstBlock {
        let hl = highlighter();
        let tokens =
            tokenize::tokenize(&hl, code, "kzdemo", &Themes::single("github-light")).unwrap();
        render_block(&tokens, &r, &TypstConfig::default(), Some("kz\"demo"))
    }

    #[test]
    fn raw_lang_writes_each_line_as_a_raw_call() {
        let mut r = resolved("kzdemo");
        r.line_numbers = true;
        r.line_markers = vec![LineMarker {
            marker_type: MarkerType::Mark,
            lines: vec![LineRange::single(2)],
            label: String::new(),
        }];
        let code = "let a = 1;\ns = \"a\\b\" `x`\n\nend";
        let block = render_raw_lang(code, r);
        let out = &block.typst;
        assert!(
            out.contains("#code-line(num: 1)[#raw(lang: \"kz\\\"demo\", \"let a = 1;\")]"),
            "{out}"
        );
        assert!(
            out.contains(
                "#code-line(num: 2, mark: \"mark\")[#raw(lang: \"kz\\\"demo\", \"s = \\\"a\\\\b\\\" `x`\")]"
            ),
            "{out}"
        );
        assert!(out.contains("#code-line(num: 3)[#text(\" \")]"), "{out}");
        assert_eq!(block.tokens.len(), 3);
        for token in &block.tokens {
            assert!(!token.exact);
            let line = code.lines().nth(token.line).unwrap();
            assert_eq!(
                &out[token.output.clone()],
                escape_typst_string(&line[token.column.clone()])
            );
        }
    }

    #[test]
    fn raw_lang_keeps_focus_and_inline_markers() {
        let mut r = resolved("kzdemo");
        r.focus_lines = vec![LineRange::single(1)];
        r.inline_markers = vec![InlineMarker {
            marker_type: MarkerType::Ins,
            text: "b".into(),
            is_regex: false,
        }];
        let out = render_raw_lang("a b\nc", r).typst;
        assert!(
            out.contains(
                "#raw(lang: \"kz\\\"demo\", \"a \")#kz-inline-mark(\"ins\")[#raw(lang: \"kz\\\"demo\", \"b\")]"
            ),
            "{out}"
        );
        assert!(
            out.contains(".transparentize(60%))[#raw(lang: \"kz\\\"demo\", \"c\")]"),
            "{out}"
        );
    }

    #[test]
    fn mode_follows_the_theme_background() {
        let hl = highlighter();
        for (theme, mode) in [("github-light", "light"), ("github-dark", "dark")] {
            let tokens = tokenize::tokenize(&hl, "x", "text", &Themes::single(theme)).unwrap();
            let out = render_block(&tokens, &resolved("text"), &TypstConfig::default(), None).typst;
            assert!(out.contains(&format!("mode: \"{mode}\"")), "{out}");
        }
    }
}
