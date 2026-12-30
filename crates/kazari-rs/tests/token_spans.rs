//! Which text gets a span: neighbors of one style share a span, and text in the block's
//! most common color has none.

use kazari_rs::{
    Error, FontStyle, Highlighted, Highlighter, Kazari, KazariBuilder, Line, Style, ThemeDefaults,
    ThemeInfo, Token,
};
use regex::Regex;

const KEY: &str = r#"<span style="--sl:#c03441;--sd:#ff7b72">"#;
const PLAIN: &str = r#"<span style="--sl:#24292e;--sd:#e6edf3">"#;
const DEFAULT: &str = "--kz-fg-light:#24292e;--kz-fg-dark:#e6edf3";

/// Splits lines into words and styles some of them by name.
struct ByName;

fn style(word: &str, dark: bool) -> Style {
    let color = match (word, dark) {
        ("func" | "error", false) => "#c03441",
        ("func" | "error", true) => "#ff7b72",
        ("nocolor", _) | ("lightonly", true) | ("darkonly", false) => "",
        (_, false) => "#24292e",
        (_, true) => "#e6edf3",
    };
    Style {
        color: (!color.is_empty()).then(|| color.to_owned()),
        bg: (word == "filled").then(|| "#ffff00".to_owned()),
        font_style: if word == "bold" {
            FontStyle::BOLD
        } else {
            FontStyle::empty()
        },
    }
}

impl Highlighter for ByName {
    fn tokenize(
        &self,
        code: &str,
        _lang: &str,
        _light: &str,
        dark: Option<&str>,
    ) -> Result<Highlighted, Error> {
        let words = Regex::new(r"\w+|\W").unwrap();
        let line = |text: &str| Line {
            text: text.to_owned(),
            tokens: words
                .find_iter(text)
                .map(|m| Token {
                    start: m.start(),
                    end: m.end(),
                    light: style(m.as_str(), false),
                    dark: dark.map(|_| style(m.as_str(), true)),
                })
                .collect(),
        };
        let defaults = ThemeDefaults {
            fg: "#24292e".to_owned(),
            bg: "#ffffff".to_owned(),
        };
        Ok(Highlighted {
            lines: code.split('\n').map(line).collect(),
            light: defaults.clone(),
            dark: dark.map(|_| defaults),
        })
    }

    fn theme_info(&self, _theme: &str) -> Result<ThemeInfo, Error> {
        Ok(ThemeInfo {
            fg: "#24292e".to_owned(),
            bg: "#ffffff".to_owned(),
            ..Default::default()
        })
    }
}

fn builder() -> KazariBuilder {
    Kazari::builder(ByName).minify(false).min_contrast(0.0)
}

/// The `<code>` element without its end tag.
fn code_html(builder: KazariBuilder, code: &str, meta: &str) -> String {
    let html = builder
        .build()
        .unwrap()
        .render_with_meta(code, meta)
        .unwrap();
    let start = html.find("<code").unwrap();
    html[start..html.find("</code>").unwrap()].to_owned()
}

fn text(html: &str) -> String {
    Regex::new("<[^>]*>")
        .unwrap()
        .replace_all(html, "")
        .into_owned()
}

#[test]
fn default_color_has_no_span() {
    let html = code_html(builder(), "func run() error {\n}", "go");
    assert!(
        html.contains(&format!("<code style=\"{DEFAULT}\">")),
        "{html}"
    );
    let line = format!("<div class=\"kz-code\">{KEY}func</span> run() {KEY}error</span> {{</div>");
    assert!(html.contains(&line), "{html}");
}

#[test]
fn single_theme() {
    let html = code_html(builder().themes("l", None), "a func b", "go");
    assert!(
        html.contains("<code style=\"--kz-fg-light:#24292e\">"),
        "{html}"
    );
    assert!(
        html.contains("a <span style=\"--sl:#c03441\">func</span> b"),
        "{html}"
    );
}

/// A token without a color of its own shows the inherited one, so the block must not set
/// a default.
#[test]
fn no_default_when_a_color_is_missing() {
    for word in ["nocolor", "lightonly", "darkonly"] {
        let html = code_html(builder(), &format!("a func b {word}"), "go");
        assert!(!html.contains("--kz-fg-"), "{word}: {html}");
        assert!(html.contains(&format!("{PLAIN}a </span>")), "{html}");
    }
}

#[test]
fn styled_text_is_never_the_default() {
    let html = code_html(builder(), "bold\nbold\nx\nbold\nfilled\ny\nfilled", "go");
    assert_eq!(html.matches("--sfw:bold").count(), 3, "{html}");
    assert_eq!(html.matches("--slbg:#ffff00").count(), 2, "{html}");
    assert!(html.contains("<div class=\"kz-code\">x</div>"), "{html}");
}

/// Text inside markers keeps its span, because `<mark>` has a color of its own in some
/// browsers.
#[test]
fn markers_keep_their_spans() {
    let html = code_html(builder(), "a b c d\ne func", "go \"b c\"");
    assert_eq!(html.matches(PLAIN).count(), 3, "{html}");
    assert!(html.contains("<div class=\"kz-code\">a <mark"), "{html}");
    assert!(html.contains("</mark> d</div>"), "{html}");
    assert_eq!(text(&html), "a b c de func");
}

/// The contrast adjustment gives a marked line other colors than the rest of the block.
#[test]
fn adjusted_color_on_a_marked_line_keeps_its_span() {
    let b = builder().themes("l", None).min_contrast(14.3);
    let html = code_html(b, "one\ntwo\nthree", "go {3}");
    assert!(html.contains("<div class=\"kz-code\">one</div>"), "{html}");
    assert!(!html.contains("--sl:#24292e"), "{html}");
    let adjusted = Regex::new(r#"<span style="--sl:#[0-9a-f]{6}">three</span>"#).unwrap();
    assert!(adjusted.is_match(&html), "{html}");
}

#[test]
fn line_number_width_and_default_share_the_attribute() {
    let html = code_html(builder(), "a\nb", "go showLineNumbers startLineNumber=1000");
    assert!(
        html.contains(&format!("<code style=\"--kz-ln-width:4ch;{DEFAULT}\">")),
        "{html}"
    );
    let html = code_html(builder(), "a\nb", "go focus={1}");
    assert!(
        html.contains(&format!("<code class=\"has-focus\" style=\"{DEFAULT}\">")),
        "{html}"
    );
}

#[test]
fn visible_whitespace_stays_inside_the_run() {
    let html = code_html(builder().visible_whitespace(true), "a func b", "go");
    let space = "<span class=\"ws-space\">\u{b7}</span>";
    assert!(
        html.contains(&format!("a{space}{KEY}func</span>{space}b")),
        "{html}"
    );
}

#[test]
fn text_is_unchanged_in_every_mode() {
    let code = "func a() {\n    b <c> \"d\" & func\n}";
    for meta in [
        "go",
        "go wrap",
        "go wrap hangingIndent=2",
        "go {1-2} \"func\"",
        "go showLineNumbers=false /b.*d/",
        "go wrap preserveIndent=false ins=\"<c>\"",
    ] {
        let shown = text(&code_html(builder(), code, meta))
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&amp;", "&");
        assert_eq!(shown, code.replace('\n', ""), "{meta}");
    }
}
