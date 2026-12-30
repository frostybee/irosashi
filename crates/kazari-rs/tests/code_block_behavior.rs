//! Behavior that involves several steps of the engine at once: which line an option
//! means after lines were removed, what the copy button gives, and which theme colors a
//! token has. The highlighter here is a stand-in, so nothing depends on a grammar.

#![cfg(feature = "irosashi")]

use std::sync::{Arc, Mutex};

use kazari_rs::{
    BlockInfo, CollapsibleConfig, Error, FontStyle, Frame, Highlighted, Highlighter, Kazari,
    KazariBuilder, Line, Style, ThemeDefaults, ThemeInfo, Token,
};
use regex::Regex;

/// Knows three themes and splits lines into words. Records the languages it was asked for.
#[derive(Default)]
struct Words {
    light: FontStyle,
    dark: FontStyle,
    langs: Arc<Mutex<Vec<String>>>,
}

fn color(theme: &str) -> Result<&'static str, Error> {
    match theme {
        "light-theme" => Ok("#111111"),
        "dark-theme" => Ok("#eeeeee"),
        "other-theme" => Ok("#0000ff"),
        _ => Err(Error::ThemeNotFound(theme.to_owned())),
    }
}

impl Highlighter for Words {
    fn tokenize(
        &self,
        code: &str,
        lang: &str,
        light: &str,
        dark: Option<&str>,
    ) -> Result<Highlighted, Error> {
        self.langs.lock().unwrap().push(lang.to_owned());
        let style = |theme: &str, font_style| {
            Ok::<_, Error>(Style {
                color: Some(color(theme)?.to_owned()),
                bg: None,
                font_style,
            })
        };
        let light = style(light, self.light)?;
        let dark = dark.map(|d| style(d, self.dark)).transpose()?;
        let words = Regex::new(r"\w+|\W").unwrap();
        let defaults = ThemeDefaults {
            fg: "#24292f".to_owned(),
            bg: "#ffffff".to_owned(),
        };
        Ok(Highlighted {
            lines: code
                .strip_suffix('\n')
                .unwrap_or(code)
                .split('\n')
                .map(|text| Line {
                    text: text.to_owned(),
                    tokens: words
                        .find_iter(text)
                        .map(|m| Token {
                            start: m.start(),
                            end: m.end(),
                            light: light.clone(),
                            dark: dark.clone(),
                        })
                        .collect(),
                })
                .collect(),
            light: defaults.clone(),
            dark: dark.map(|_| defaults),
        })
    }

    fn theme_info(&self, theme: &str) -> Result<ThemeInfo, Error> {
        color(theme)?;
        Ok(ThemeInfo {
            fg: "#24292f".to_owned(),
            bg: "#ffffff".to_owned(),
            ..Default::default()
        })
    }
}

fn builder() -> KazariBuilder {
    Kazari::builder(Words::default())
        .minify(false)
        .themes("light-theme", Some("dark-theme"))
        .min_contrast(0.0)
        .warning_handler(|_| {})
}

fn engine() -> Kazari {
    builder().build().unwrap()
}

fn collapsible(line_threshold: usize, preview_lines: usize) -> KazariBuilder {
    builder().collapsible(CollapsibleConfig {
        line_threshold,
        preview_lines,
        default_collapsed: true,
        ..Default::default()
    })
}

fn render(kz: &Kazari, code: &str, meta: &str) -> String {
    kz.render_with_meta(code, meta)
        .unwrap_or_else(|e| panic!("{meta}: {e}"))
}

/// Renders a block and returns its HTML with the information post render hooks get.
fn render_info(b: KazariBuilder, code: &str, meta: &str) -> (String, BlockInfo) {
    let seen = Arc::new(Mutex::new(None));
    let sink = Arc::clone(&seen);
    let kz = b
        .post_render(move |html, info: &BlockInfo| {
            *sink.lock().unwrap() = Some(info.clone());
            html
        })
        .build()
        .unwrap();
    let html = render(&kz, code, meta);
    let info = seen.lock().unwrap().take().unwrap();
    (html, info)
}

fn tagless(html: &str) -> String {
    Regex::new("<[^>]*>")
        .unwrap()
        .replace_all(html, "")
        .into_owned()
}

fn copied(html: &str) -> String {
    let payload = Regex::new(r#"data-code="([^"]*)""#).unwrap();
    payload.captures(html).expect("a copy button")[1]
        .replace('\u{7f}', "\n")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// The text of the lines with the given highlight class, joined by commas.
fn marked_text(html: &str, class: &str) -> String {
    let line = Regex::new(&format!(
        r#"(?s)<div class="kz-line highlight {class}[^"]*"[^>]*>.*?<div class="kz-code"[^>]*>(.*?)</div>"#
    ))
    .unwrap();
    line.captures_iter(html)
        .map(|c| tagless(&c[1]))
        .collect::<Vec<_>>()
        .join(",")
}

fn numbers(html: &str, hidden: bool) -> String {
    let line = Regex::new(r#"class="kz-line( kz-hidden)?[^"]*"[^>]*><div class="kz-gutter"><div class="kz-ln" aria-hidden="true">(\d+)<"#).unwrap();
    line.captures_iter(html)
        .filter(|c| c.get(1).is_some() == hidden)
        .map(|c| c[2].to_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

fn numbered(n: usize) -> String {
    vec!["line"; n].join("\n")
}

#[test]
fn file_name_comment_keeps_the_line_numbers_of_the_source() {
    for (code, meta, want) in [
        ("// main.go\nb\nc\nd", "go {3}", "c"),
        ("// main.go\n\nc\nd", "go {3}", "c"),
        ("a\n// main.go\nc\nd", "go {1,4}", "a,d"),
        ("a\n// main.go\nc\nd", "go {1-3}", "a,c"),
        ("// main.go\nb\nc", "go {1}", ""),
        ("---\n# a.md\n---\n\ne\nf", "md {5}", "e"),
        ("// main.go\nb\nc", "go title=\"x\" {2}", "b"),
        ("// main.go\nb\nc\nd", "go startLineNumber=10 {11}", "c"),
    ] {
        let html = render(&engine(), code, meta);
        assert_eq!(marked_text(&html, "mark"), want, "{meta}: {code:?}");
    }
}

#[test]
fn file_name_comment_keeps_the_collapse_range_of_the_source() {
    let html = render(
        &engine(),
        "// main.go\nb\nc\nd\ne",
        "go collapse={3-4} showLineNumbers",
    );
    let section = html
        .split("<details")
        .nth(1)
        .and_then(|s| s.split("</details>").next())
        .unwrap_or_else(|| panic!("no section: {html}"));
    assert!(section.contains("2 collapsed lines"), "{section}");
    assert_eq!(numbers(section, false), "2 3");
}

#[test]
fn focus_after_a_file_name_comment() {
    let html = render(&engine(), "// main.go\nb\nc\nd", "go focus={3}");
    let focused = Regex::new(
        r#"<div class="kz-line[^"]*focused[^"]*">.*?<div class="kz-code"[^>]*>(.*?)</div>"#,
    )
    .unwrap();
    let got: Vec<String> = focused
        .captures_iter(&html)
        .map(|c| tagless(&c[1]))
        .collect();
    assert_eq!(got, ["c"], "{html}");
}

#[test]
fn markdown_headings_are_not_file_names() {
    for (code, meta, title) in [
        ("# README.md\n\ntext", "markdown", ""),
        ("# README.md\n\ntext", "md", ""),
        ("# README.md\n\ntext", "MDX", ""),
        (" # README.md\n+text", "diff lang=\"md\"", ""),
        ("<!-- README.md -->\ntext", "markdown", "README.md"),
        (
            "---\n# README.md\ntitle: a\n---\ntext",
            "markdown",
            "README.md",
        ),
        ("---\n---\n# README.md\ntext", "markdown", ""),
        ("# config.yaml\na: 1", "yaml", "config.yaml"),
    ] {
        let (_, info) = render_info(builder(), code, meta);
        assert_eq!(info.title, title, "{meta}: {code:?}");
        if title.is_empty() {
            assert!(info.raw_code.contains("README.md"), "{:?}", info.raw_code);
        }
    }
}

#[test]
fn elided_code_comments_stay() {
    for code in ["// ...\nfoo()", "# ...\nfoo()", "/* ... */\nfoo()"] {
        let (_, info) = render_info(builder(), code, "go");
        assert_eq!(
            (info.title.as_str(), info.raw_code.as_str()),
            ("", code),
            "{code:?}"
        );
    }
}

#[test]
fn notation_and_diff_marks_follow_start_line_number() {
    let kz = builder().notation_comments(true).build().unwrap();
    for start in [1, 2, 10] {
        let meta = format!("go showLineNumbers startLineNumber={start}");
        let html = render(&kz, "a\nb // [!code ++]\nc // [!code highlight]", &meta);
        assert_eq!(marked_text(&html, "ins").trim(), "b", "{meta}");
        assert_eq!(marked_text(&html, "mark").trim(), "c", "{meta}");

        let meta = format!("diff lang=\"go\" showLineNumbers startLineNumber={start}");
        let html = render(&engine(), "  a\n+ b\n- c\n  d", &meta);
        assert_eq!(marked_text(&html, "ins"), "b", "{meta}");
        assert_eq!(marked_text(&html, "del"), "c", "{meta}");
    }
    let meta = "diff lang=\"go\" startLineNumber=10 {13}";
    let html = render(&engine(), "  a\n+ b\n- c\n  d", meta);
    assert_eq!(marked_text(&html, "mark"), "d");
}

#[test]
fn collapsed_preview_follows_start_line_number() {
    let kz = collapsible(10, 4).build().unwrap();
    for (start, want) in [(1, "1 2 3 4"), (3, "3 4 5 6"), (10, "10 11 12 13")] {
        let html = render(
            &kz,
            &numbered(20),
            &format!("go showLineNumbers startLineNumber={start}"),
        );
        assert_eq!(numbers(&html, false), want);
        assert_eq!(numbers(&html, true).split(' ').count(), 16);
    }
    let html = render(
        &kz,
        &numbered(20),
        "go showLineNumbers startLineNumber=10 {16}",
    );
    assert_eq!(numbers(&html, false), "10 11 12 13 15 16 17");
}

/// The class, the other attributes and the number of every line.
fn numbered_lines(html: &str) -> Vec<(String, String, String)> {
    let line = Regex::new(r#"<div class="(kz-line[^"]*)"([^>]*)><div class="kz-gutter"><div class="kz-ln" aria-hidden="true">(\d+)<"#).unwrap();
    line.captures_iter(html)
        .map(|c| (c[1].to_owned(), c[2].to_owned(), c[3].to_owned()))
        .collect()
}

/// Lines 4 to 10 are one run. Its word is spoken again after a collapsed range, also when
/// the range hides the first lines of the run.
#[test]
fn collapsed_range_repeats_the_word_of_a_run() {
    for style in [
        "github",
        "collapsible-start",
        "collapsible-end",
        "collapsible-auto",
    ] {
        for (meta, want) in [
            ("ins={4-10} collapse={3-6}", "4 7"),
            ("ins={4-10} collapse={6-7}", "4 6 8"),
            ("ins={4-10} collapse={8-10}", "4 8"),
            ("startLineNumber=21 ins={24-30} collapse={23-26}", "24 27"),
            ("ins={4-10}", "4"),
        ] {
            let meta = format!("go showLineNumbers {meta} collapseStyle=\"{style}\"");
            let words: Vec<String> = numbered_lines(&render(&engine(), &numbered(12), &meta))
                .into_iter()
                .filter(|(_, attrs, _)| attrs.contains("data-kz-mark=\"Added\""))
                .map(|(_, _, number)| number)
                .collect();
            assert_eq!(words.join(" "), want, "{meta}");
        }
    }
}

/// In a "Show more" preview, a marked line that follows a hidden line must have the word,
/// whatever part of the run the preview shows.
#[test]
fn collapsed_preview_names_every_visible_run() {
    let kz = collapsible(10, 5).build().unwrap();
    // The second value is the number of visible marked lines.
    for (meta, want) in [
        ("ins={8-9}", 2),
        ("ins={7} ins={9-10}", 3),
        ("ins={4-20}", 8),
        ("startLineNumber=21 ins={27-40}", 5),
    ] {
        let html = render(&kz, &numbered(24), &format!("go showLineNumbers {meta}"));
        let mut visible = 0;
        // Whether a visible line has said the word of this run.
        let mut spoken = false;
        for (class, attrs, number) in numbered_lines(&html) {
            if class.contains("kz-hidden") || !class.contains(" ins") {
                spoken = false;
                continue;
            }
            visible += 1;
            spoken |= attrs.contains("data-kz-mark");
            assert!(
                spoken,
                "{meta}: line {number} follows a hidden line without the word"
            );
        }
        assert_eq!(visible, want, "{meta}");
    }
}

#[test]
fn collapse_range_follows_start_line_number() {
    let html = render(
        &engine(),
        &numbered(20),
        "go showLineNumbers startLineNumber=30 collapse={32-34}",
    );
    let section = html
        .split("<details")
        .nth(1)
        .and_then(|s| s.split("</details>").next())
        .unwrap_or_else(|| panic!("no section: {html}"));
    assert!(section.contains("3 collapsed lines"), "{section}");
    assert_eq!(numbers(section, false), "32 33 34");
}

#[test]
fn show_more_needs_hidden_lines() {
    let kz = collapsible(4, 8).build().unwrap();
    for (lines, meta, want) in [
        (6, "go", false),
        (3, "go collapse", false),
        (9, "go {9}", false),
        (10, "go collapse={9-10}", false),
        (20, "go", true),
    ] {
        let html = render(&kz, &numbered(lines), meta);
        assert_eq!(
            html.contains("kz-collapse-btn"),
            want,
            "{lines} lines, {meta}"
        );
    }
}

#[test]
fn final_newline_does_not_count_for_the_threshold() {
    let kz = collapsible(10, 4).build().unwrap();
    let html = render(&kz, &"a\n".repeat(10), "go");
    assert!(!html.contains("kz-hidden"), "{html}");
}

#[test]
fn only_existing_highlighted_lines_are_counted() {
    let kz = collapsible(10, 4).build().unwrap();
    for meta in [
        "go {15-200}",
        "go focus={15-200}",
        "go {24-200} startLineNumber=10",
    ] {
        let html = render(&kz, &numbered(20), meta);
        assert!(html.contains("(6 highlighted)"), "{meta}: {html}");
    }
}

#[test]
fn show_more_text_matches_the_first_state() {
    let config = |default_collapsed| CollapsibleConfig {
        line_threshold: 10,
        preview_lines: 4,
        default_collapsed,
        expand_button_text: "Open it".to_owned(),
        collapse_button_text: "Close it".to_owned(),
        ..Default::default()
    };
    for (collapsed, text) in [(true, "Open it"), (false, "Close it")] {
        let kz = builder().collapsible(config(collapsed)).build().unwrap();
        let html = render(&kz, &numbered(20), "go");
        let bar = &html[html.find("kz-collapse-bar").unwrap()..];
        assert!(tagless(&format!("<{bar}")).contains(text), "{bar}");
        assert!(
            bar.contains(&format!("aria-expanded=\"{}\"", !collapsed)),
            "{bar}"
        );
    }
}

#[test]
fn hidden_lines_keep_links_marks_labels_and_indentation() {
    let code = "a\n".repeat(6) + "    see @[docs](https://example.com) for TODO";
    let kz = collapsible(3, 2).inline_links(true).build().unwrap();
    let html = render(
        &kz,
        &code,
        "go wrap showLineNumbers collapse \"TODO\" {\"Note\": 7}",
    );
    let hidden = html
        .lines()
        .flat_map(|l| l.split("<div class=\"kz-line ").skip(1))
        .find(|l| l.contains("TODO"))
        .unwrap_or_else(|| panic!("no line with TODO: {html}"));
    assert!(hidden.starts_with("kz-hidden"), "{hidden}");
    for want in [
        "href=\"https://example.com\"",
        "<mark>TODO</mark>",
        "data-label=\"Note\"",
        "--kz-indent:4ch",
    ] {
        assert!(hidden.contains(want), "{want} is missing: {hidden}");
    }
}

#[test]
fn huge_ranges_and_line_numbers_finish() {
    let max = usize::MAX;
    let kz = collapsible(3, 1).build().unwrap();
    let html = render(
        &engine(),
        "a\nb\nc",
        &format!("go {{2-{max}}} focus={{2-{max}}}"),
    );
    assert_eq!(marked_text(&html, "mark"), "b,c");

    let gutter = Regex::new(r#"<div class="kz-ln" aria-hidden="true">(\d+)</div>"#).unwrap();
    let code = "+a\n-b\n+c\n d\n+e\n f";
    for start in [max, max - 5, 1_000_000_000, 0] {
        for meta in [
            "go".to_owned(),
            format!("go {{1-{max}}}"),
            format!("go focus={{1-{max}}}"),
            format!("go collapse={{1-{max}}}"),
            format!("go collapse {{1-{max}}} focus={{1-{max}}} collapse={{1-{max}}}"),
            format!("diff lang=go {{1-{max}}}"),
        ] {
            let html = render(
                &kz,
                code,
                &format!("{meta} showLineNumbers startLineNumber={start}"),
            );
            let shown: Vec<usize> = gutter
                .captures_iter(&html)
                .map(|c| c[1].parse().unwrap())
                .collect();
            let first = shown[0];
            let expected: Vec<usize> = (first..first + 6).collect();
            assert_eq!(shown, expected, "{meta} from {start}");
            assert!(first == start || start > max - 100, "{meta} from {start}");
        }
    }
}

#[test]
fn collapse_range_to_the_end_closes_the_section() {
    let kz = builder().output_panel(true).build().unwrap();
    for (code, meta) in [
        ("a\nb\nc\nd\n", "go collapse={2-10}"),
        ("a\nb\nc\nd\n\n", "go collapse={2-10}"),
        (
            "a\nb\nc\nd\n\n---output---\nok",
            "go withOutput collapse={2-10}",
        ),
        ("+ a\n+ b\n+", "diff lang=\"go\" collapse={2-10}"),
        ("a\nb\nc\nd\n", "text collapse={2-10}"),
    ] {
        let html = render(&kz, code, meta);
        assert_eq!(html.matches("<details").count(), 1, "{meta}: {html}");
        assert_eq!(html.matches("</details>").count(), 1, "{meta}: {html}");
    }
}

#[test]
fn changed_diff_lines_extend_the_preview() {
    let code = " same\n".repeat(5) + "+added\n" + &" same\n".repeat(13) + "+late";
    let kz = collapsible(10, 4).build().unwrap();
    let html = render(&kz, &code, "diff lang=\"go\" showLineNumbers");
    assert!(html.contains("(1 highlighted)"), "{html}");
    assert_eq!(numbers(&html, false), "1 2 3 4 5 6 7");
}

#[test]
fn links_in_ansi_blocks() {
    let kz = builder().inline_links(true).build().unwrap();
    let kz_ansi = Kazari::builder(irosashi::Highlighter::new().unwrap())
        .minify(false)
        .themes("github-light", Some("github-dark"))
        .inline_links(true)
        .copy_button(false)
        .build()
        .unwrap();
    let html = render(&kz, "f(@[Go](https://a.b/Go_(lang)))", "go");
    assert!(html.contains("href=\"https://a.b/Go_(lang)\""), "{html}");
    for (code, text, linked) in [
        (
            "\x1b[31mred\x1b[0m see @[docs](https://a.b) \x1b[1mnow\x1b[0m",
            "red see docs now",
            "docs",
        ),
        ("\x1b[3@[1mab](http://x)cd", "abcd", "ab"),
        ("ab@[cd\x1b[3](http://x)1mef", "abcdef", "cd"),
        ("ab\x1b[@[3](http://x)1mcd", "abcd", ""),
        ("\x1b[3@[1mab\x1b[](http://x)0mcd", "abcd", "ab"),
        ("@[a\x1b[31mb](http://x)c", "abc", "ab"),
    ] {
        for meta in ["ansi", "ansi \"b\"", "ansi wrap", "diff lang=ansi"] {
            let html = render(&kz_ansi, code, meta);
            let start = html.find("<code").unwrap();
            let body = &html[start..html.find("</code>").unwrap()];
            assert_eq!(tagless(body), text, "{meta}: {code:?}");
            let got: String = body
                .split("<a ")
                .skip(1)
                .map(|a| tagless(&format!("<a {}", &a[..a.find("</a>").unwrap()])))
                .collect();
            assert_eq!(got, linked, "{meta}: {code:?}");
        }
    }
}

#[test]
fn pieces_of_links_and_marks_join_up() {
    let kz = builder().inline_links(true).build().unwrap();
    let mark = Regex::new(r#"<mark(?: class="([^"]*)")?>(.*?)</mark>"#).unwrap();
    for (code, meta, icons, want) in [
        ("fm@[t.Prin](https://a.b)tln(x)", "go", 1, ""),
        (
            "fmt.Println(x)",
            "go \"t.Prin\"",
            0,
            "t[open-end] .[open-start open-end] Prin[open-start]",
        ),
        ("fmt.Println(x)", "go \"rint\"", 0, "rint[]"),
        (
            "@[fmt.Println](https://a.b)(x)",
            "go \"t.Prin\"",
            1,
            "t[open-end] .[open-start open-end] Prin[open-start]",
        ),
        (
            "fmt.P@[rint](https://a.b)ln(x)",
            "go \"Println\"",
            1,
            "P[open-end] rint[open-start open-end] ln[open-start]",
        ),
        ("fmt.Println(x)", "go /x*/", 0, "x[]"),
        ("fmt.Println(x)", "go /P(z*)/", 0, ""),
    ] {
        let html = render(&kz, code, meta);
        assert_eq!(
            html.matches("class=\"kz-link-icon\"").count(),
            icons,
            "{code}"
        );
        let got: Vec<String> = mark
            .captures_iter(&html)
            .map(|c| {
                format!(
                    "{}[{}]",
                    tagless(&c[2]),
                    c.get(1).map_or("", |m| m.as_str())
                )
            })
            .collect();
        assert_eq!(got.join(" "), want, "{code} {meta}");
    }
}

#[test]
fn copying_a_diff_gives_the_new_code() {
    let patch = "diff --git a/m.go b/m.go\nindex 1a2b3c4..5d6e7f8 100644\n--- a/m.go\n+++ b/m.go\n@@ -1,2 +1,2 @@ func main() {\n a := 1\n-b := 2\n+b := 3\n\\ No newline at end of file";
    for (code, meta, want) in [
        (
            " a := 1\n-b := 2\n+b := 3",
            "diff lang=\"go\"",
            "a := 1\nb := 3",
        ),
        (" a\n\n-b\n+\n c", "diff lang=\"go\"", "a\n\n\nc"),
        ("-a\n-b", "diff lang=\"go\"", "a\nb"),
        (patch, "diff lang=\"go\"", "a := 1\nb := 3"),
        (" a;\n--- old\n+b;", "diff lang=\"sql\"", "a;\nb;"),
        (
            " # note\n-ls\n+ls -a",
            "diff lang=\"bash\" frame=terminal",
            "ls -a",
        ),
        (" a\n-b\n+c", "diff", " a\n-b\n+c"),
    ] {
        let (html, info) = render_info(builder(), code, meta);
        assert_eq!(copied(&html), want, "{meta}: {code:?}");
        assert_eq!(info.raw_code, want, "{meta}: {code:?}");
    }
}

#[test]
fn copying_a_terminal_leaves_out_comments_unless_there_is_nothing_else() {
    for (code, want) in [
        ("# note\nls", "ls"),
        ("# id\n# whoami", "# id\n# whoami"),
        ("# id\n\n  \n# whoami", "# id\n\n  \n# whoami"),
    ] {
        assert_eq!(copied(&render(&engine(), code, "bash")), want, "{code:?}");
    }
}

#[test]
fn shell_block_with_a_file_name_gets_the_editor_frame() {
    let code = "# deploy.sh\n# build first\nmake build";
    for (code, meta, frame, want) in [
        (code, "bash", Frame::Code, "# build first\nmake build"),
        (code, "powershell", Frame::Code, "# build first\nmake build"),
        ("make build", "bash", Frame::Terminal, "make build"),
        (code, "bash frame=terminal", Frame::Terminal, "make build"),
    ] {
        let (html, info) = render_info(builder(), code, meta);
        assert_eq!(info.frame, frame, "{meta}: {code:?}");
        assert_eq!(copied(&html), want, "{meta}: {code:?}");
    }
}

#[test]
fn crlf_renders_like_lf() {
    let lf = "// main.go\na := 1\nb := 2\n---output---\nok";
    let kz = builder().output_panel(true).build().unwrap();
    for meta in ["go withOutput", "ansi", "", "diff lang=\"go\""] {
        assert_eq!(
            render(&kz, &lf.replace('\n', "\r\n"), meta),
            render(&kz, lf, meta),
            "{meta}"
        );
    }
}

#[test]
fn language_aliases_apply_to_fences() {
    let words = Words::default();
    let langs = Arc::clone(&words.langs);
    let kz = Kazari::builder(words)
        .themes("light-theme", None)
        .config_file(
            "themes:\n  light: light-theme\n  dark: dark-theme\nlanguageAliases:\n  MyGo: go\n",
        )
        .unwrap()
        .build()
        .unwrap();
    for meta in ["mygo", "MyGo", "diff lang=\"Go\"", "diff lang=\"mygo\""] {
        langs.lock().unwrap().clear();
        render(&kz, "a := 1", meta);
        assert_eq!(*langs.lock().unwrap(), ["go"], "{meta}");
    }
}

#[test]
fn unknown_theme_override_keeps_the_page_theme() {
    for (theme, light, dark) in [
        ("nope", "--sl:#111111", "--sd:#eeeeee"),
        ("nope,other-theme", "--sl:#111111", "--sd:#eeeeee"),
        ("other-theme,nope", "--sl:#0000ff", "--sd:#eeeeee"),
    ] {
        let html = render(&engine(), "a := 1", &format!("go theme=\"{theme}\""));
        assert!(
            html.contains(light) && html.contains(dark),
            "{theme}: {html}"
        );
    }
}

#[test]
fn dark_theme_keeps_its_own_font_style() {
    let (italic, bold, underline) = (FontStyle::ITALIC, FontStyle::BOLD, FontStyle::UNDERLINE);
    let none = FontStyle::empty();
    for (light, dark, want, reject) in [
        (
            none,
            italic | bold,
            &["--sdfs:italic", "--sdfw:bold"][..],
            &["--sfs:", "--sfw:"][..],
        ),
        (
            italic | underline,
            none,
            &[
                "--sfs:italic",
                "--sdfs:normal",
                "--std:underline",
                "--sdtd:none",
            ],
            &[],
        ),
        (italic, italic, &["--sfs:italic"], &["--sdfs:"]),
    ] {
        let kz = Kazari::builder(Words {
            light,
            dark,
            ..Default::default()
        })
        .minify(false)
        .themes("light-theme", Some("dark-theme"))
        .build()
        .unwrap();
        let html = render(&kz, "a", "go");
        for s in want {
            assert!(html.contains(s), "{s} is missing: {html}");
        }
        for s in reject {
            assert!(!html.contains(s), "unexpected {s}: {html}");
        }
        assert!(
            kz.css()
                .contains("font-style: var(--sdfs, var(--sfs, inherit))")
        );
    }
}

#[test]
fn wrap_button_carries_the_indent_options() {
    let button = Regex::new(r#"<button class="kz-wrap-btn"[^>]*>"#).unwrap();
    for (meta, want, reject) in [
        ("go", "", "data-kz-"),
        (
            "go hangingIndent=3",
            " data-kz-hanging=\"3\"",
            "data-kz-preserve",
        ),
        (
            "go preserveIndent=false",
            " data-kz-preserve=\"false\"",
            "data-kz-hanging",
        ),
        ("go wrap hangingIndent=3", "", "data-kz-"),
    ] {
        let html = render(&engine(), "    a", meta);
        let got = button.find(&html).unwrap().as_str();
        assert!(got.contains(want) && !got.contains(reject), "{meta}: {got}");
    }
    assert!(engine().js().contains("--kz-indent"));
}
