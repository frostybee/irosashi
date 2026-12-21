use std::collections::BTreeMap;
use std::path::Path;

use irosashi::{
    CodeToHtmlOptions, DefaultColor, Highlighter, HighlighterBuilder, HtmlRenderer, StyleClassMap,
};

fn highlighter() -> Highlighter {
    HighlighterBuilder::from_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))
        .build()
        .unwrap()
}

fn dual() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("light".to_owned(), "github-light".to_owned()),
        ("dark".to_owned(), "github-dark".to_owned()),
    ])
}

fn code_of(html: &str) -> &str {
    let start = html.find("<code").unwrap();
    let end = html.rfind("</code>").unwrap();
    &html[start..end]
}

#[test]
fn single_theme_structure() {
    let h = highlighter();
    let html = h
        .code_to_html(
            "package main\n\nfunc main() {}",
            &CodeToHtmlOptions::new("go", "github-dark"),
        )
        .unwrap();
    assert!(html.starts_with(
        r#"<pre class="iro github-dark" style="background-color:#24292e;color:#e1e4e8" tabindex="0"><code><span class="line">"#
    ));
    assert!(html.ends_with("</span></code></pre>"));
    assert!(html.contains(r#"<span style="color:#f97583">package</span>"#));
    assert!(html.contains("</span>\n<span class=\"line\"></span>\n<span class=\"line\">"));
    assert!(!html.ends_with("\n</code></pre>"));
    assert!(!html.contains("iro-themes"));
    assert!(!html.contains("--iro-"));
}

#[test]
fn plaintext_full_string_and_empty_input() {
    let h = highlighter();
    let html = h
        .code_to_html("a b", &CodeToHtmlOptions::new("text", "github-dark"))
        .unwrap();
    assert_eq!(
        html,
        r#"<pre class="iro github-dark" style="background-color:#24292e;color:#e1e4e8" tabindex="0"><code><span class="line"><span style="color:#e1e4e8">a b</span></span></code></pre>"#
    );
    let empty = h
        .code_to_html("", &CodeToHtmlOptions::new("go", "github-dark"))
        .unwrap();
    assert!(empty.contains("<code></code>"));
    let unknown = h
        .code_to_html("x", &CodeToHtmlOptions::new("nope", "github-dark"))
        .unwrap();
    assert!(unknown.contains(r#"<span style="color:#e1e4e8">x</span>"#));
}

#[test]
fn shiki_plaintext_spans_have_no_style() {
    let h = highlighter();
    let html = h
        .code_to_html(
            "a  b\n\n<c>",
            &CodeToHtmlOptions::new("text", "github-dark").shiki(),
        )
        .unwrap();
    assert_eq!(
        code_of(&html),
        "<code><span class=\"line\"><span>a  b</span></span>\n<span class=\"line\"><span></span></span>\n<span class=\"line\"><span>&#x3C;c></span></span>"
    );
    let unknown = h
        .code_to_html(
            "x\n",
            &CodeToHtmlOptions::new("nope", "github-dark").shiki(),
        )
        .unwrap();
    assert_eq!(
        code_of(&unknown),
        "<code><span class=\"line\"><span>x</span></span>"
    );
    let tokens = h
        .code_to_tokens(
            "x",
            &irosashi::CodeToTokensOptions::new("nope", "github-dark"),
        )
        .unwrap();
    assert!(tokens.plain);
    assert_eq!(tokens.diagnostics.len(), 1);
    assert!(
        !h.code_to_tokens(
            "x",
            &irosashi::CodeToTokensOptions::new("go", "github-dark")
        )
        .unwrap()
        .plain
    );
}

#[test]
fn theme_order_sets_the_emission_order() {
    let h = highlighter();
    let pairs = [("light", "github-light"), ("dark", "github-dark")];

    let mut shiki = CodeToHtmlOptions::multi_ordered("go", pairs).shiki();
    assert_eq!(shiki.html.theme_order, ["light", "dark"]);
    shiki.html.default_color = DefaultColor::Off;
    let html = h.code_to_html("package main", &shiki).unwrap();
    assert!(html.starts_with(
        r#"<pre class="shiki shiki-themes github-light github-dark" style="--shiki-light:#24292e;--shiki-dark:#e1e4e8;--shiki-light-bg:#fff;--shiki-dark-bg:#24292e""#
    ));

    let sorted = h
        .code_to_html("package main", &CodeToHtmlOptions::multi("go", dual()))
        .unwrap();
    assert!(sorted.starts_with(
        r#"<pre class="iro iro-themes dark light" style="--iro-light:#24292e;--iro-light-bg:#fff;background-color:#24292e;color:#e1e4e8""#
    ));
    let iro = h
        .code_to_html(
            "package main",
            &CodeToHtmlOptions::multi_ordered("go", pairs),
        )
        .unwrap();
    assert!(iro.starts_with(
        r#"<pre class="iro iro-themes dark light" style="--iro-dark:#e1e4e8;--iro-dark-bg:#24292e;background-color:#fff;color:#24292e""#
    ));

    let three = BTreeMap::from([
        ("a".to_owned(), "github-dark".to_owned()),
        ("b".to_owned(), "github-light".to_owned()),
        ("c".to_owned(), "nord".to_owned()),
    ]);
    let mut partial = CodeToHtmlOptions::multi("go", three).shiki();
    partial.html.default_color = DefaultColor::First;
    partial.html.theme_order = vec!["missing".to_owned(), "c".to_owned(), "c".to_owned()];
    let html = h.code_to_html("package main", &partial).unwrap();
    assert!(html.starts_with(r#"<pre class="shiki shiki-themes nord github-dark github-light""#));
}

#[test]
fn theme_order_alone_keeps_the_html_defaults() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let mut defaults = CodeToHtmlOptions::new("go", "github-dark").shiki();
    defaults.html.default_color = DefaultColor::Off;
    let h = HighlighterBuilder::from_dir(&assets)
        .html_defaults(defaults)
        .build()
        .unwrap();
    let call = CodeToHtmlOptions::multi_ordered(
        "go",
        [("light", "github-light"), ("dark", "github-dark")],
    );
    let html = h.code_to_html("package main", &call).unwrap();
    assert!(html.starts_with(
        r#"<pre class="shiki shiki-themes github-light github-dark" style="--shiki-light:"#
    ));
}

#[test]
fn source_is_escaped() {
    let h = highlighter();
    let html = h
        .code_to_html(
            "<script>alert(\"&amp;\")</script>",
            &CodeToHtmlOptions::new("text", "github-dark"),
        )
        .unwrap();
    assert!(html.contains("&lt;script&gt;alert(\"&amp;amp;\")&lt;/script&gt;"));
    assert!(!code_of(&html).contains("<script>"));
}

#[test]
fn pre_and_code_classes_and_attributes() {
    let h = highlighter();
    let mut options = CodeToHtmlOptions::new("go", "github-dark");
    options.html.pre_class = Some("my-pre".to_owned());
    options.html.code_class = Some("my-code".to_owned());
    options.html.pre_attrs = BTreeMap::from([
        ("tabindex".to_owned(), "-1".to_owned()),
        ("data-lang".to_owned(), "go".to_owned()),
    ]);
    options.html.code_attrs = BTreeMap::from([("data-x".to_owned(), "1".to_owned())]);
    let html = h.code_to_html("x", &options).unwrap();
    assert!(html.starts_with(
        r#"<pre class="iro github-dark my-pre" style="background-color:#24292e;color:#e1e4e8" data-lang="go" tabindex="-1"><code class="my-code" data-x="1">"#
    ));
    options.html.tabindex = None;
    options.html.pre_attrs.clear();
    let html = h.code_to_html("x", &options).unwrap();
    assert!(html.contains(r#"color:#e1e4e8"><code"#));
}

#[test]
fn font_styles_are_emitted() {
    let h = highlighter();
    let html = h
        .code_to_html(
            "*italic* and **bold**",
            &CodeToHtmlOptions::new("markdown", "github-dark"),
        )
        .unwrap();
    assert!(html.contains("font-style:italic"));
    assert!(html.contains("font-weight:bold"));
}

#[test]
fn multi_theme_variables_and_classes() {
    let h = highlighter();
    let html = h
        .code_to_html("package main", &CodeToHtmlOptions::multi("go", dual()))
        .unwrap();
    assert!(html.starts_with(
        r#"<pre class="iro iro-themes dark light" style="--iro-light:#24292e;--iro-light-bg:#fff;background-color:#24292e;color:#e1e4e8" tabindex="0">"#
    ));
    assert!(html.contains(r#"<span style="--iro-light:#d73a49;color:#f97583">package</span>"#));
    assert!(!html.contains("--iro-dark"));
}

#[test]
fn multi_theme_default_color_key_and_off() {
    let h = highlighter();
    let mut options = CodeToHtmlOptions::multi("go", dual());
    options.html.default_color = DefaultColor::Key("light".to_owned());
    let html = h.code_to_html("package main", &options).unwrap();
    assert!(html.contains(
        r#"style="--iro-dark:#e1e4e8;--iro-dark-bg:#24292e;background-color:#fff;color:#24292e""#
    ));
    assert!(html.contains(r#"<span style="--iro-dark:#f97583;color:#d73a49">package</span>"#));

    options.html.default_color = DefaultColor::Off;
    let html = h.code_to_html("package main", &options).unwrap();
    assert!(html.contains(r#"style="--iro-light:#24292e;--iro-light-bg:#fff""#));
    assert!(!code_of(&html).contains("\"color:"));
    assert!(!code_of(&html).contains(";color:"));
    assert!(html.contains(r#"<span style="--iro-light:#d73a49">package</span>"#));

    options.html.default_color = DefaultColor::Key("nope".to_owned());
    assert!(matches!(
        h.code_to_html("x", &options),
        Err(irosashi::Error::ThemeNotFound(_))
    ));
}

#[test]
fn three_themes_and_font_style_variables() {
    let h = highlighter();
    let mut themes = dual();
    themes.insert("dim".to_owned(), "github-dark-dimmed".to_owned());
    let html = h
        .code_to_html("*italic*", &CodeToHtmlOptions::multi("markdown", themes))
        .unwrap();
    assert!(html.contains(r#"class="iro iro-themes dark dim light""#));
    assert!(html.contains("--iro-dim:"));
    assert!(html.contains("--iro-light-font-style:italic"));
    assert!(html.contains("font-style:italic"));
}

#[test]
fn multi_theme_light_dark() {
    let h = highlighter();
    let mut options = CodeToHtmlOptions::multi("go", dual());
    options.html.default_color = DefaultColor::LightDark;
    let html = h.code_to_html("package main", &options).unwrap();
    assert!(html.contains("background-color:light-dark(#fff, #24292e)"));
    assert!(html.contains("color:light-dark(#24292e, #e1e4e8)"));
    assert!(html.contains("color:light-dark(#d73a49, #f97583)"));
    assert!(!html.contains("--iro-light:"));
    assert!(!html.contains("--iro-dark:"));

    let html = h
        .code_to_html("*italic*", &{
            let mut o = CodeToHtmlOptions::multi("markdown", dual());
            o.html.default_color = DefaultColor::LightDark;
            o
        })
        .unwrap();
    assert!(html.contains("--iro-light-font-style:italic"));
    assert!(html.contains("--iro-dark-font-style:italic"));

    let bad = BTreeMap::from([("a".to_owned(), "github-dark".to_owned())]);
    let mut bad_opts = CodeToHtmlOptions::multi("go", bad);
    bad_opts.html.default_color = DefaultColor::LightDark;
    assert!(matches!(
        h.code_to_html("x", &bad_opts),
        Err(irosashi::Error::ThemeNotFound(_))
    ));
}

#[test]
fn multi_theme_light_dark_shiki() {
    let h = highlighter();
    let mut options = CodeToHtmlOptions::multi("go", dual()).shiki();
    options.html.default_color = DefaultColor::LightDark;
    let html = h.code_to_html("package main", &options).unwrap();
    assert!(html.contains("background-color:light-dark("));
    assert!(html.contains("color:light-dark("));
    assert!(html.contains("--shiki-light-bg:"));
    assert!(html.contains("--shiki-light:"));
}

#[test]
fn one_key_themes_map_uses_the_multi_form() {
    let h = highlighter();
    let themes = BTreeMap::from([("dark".to_owned(), "github-dark".to_owned())]);
    let html = h
        .code_to_html("x", &CodeToHtmlOptions::multi("go", themes))
        .unwrap();
    assert!(html.starts_with(
        r#"<pre class="iro iro-themes dark" style="background-color:#24292e;color:#e1e4e8""#
    ));
}

#[test]
fn style_to_class_mode_shares_a_map_across_blocks() {
    let h = highlighter();
    let mut map = StyleClassMap::new();
    let options = CodeToHtmlOptions::new("go", "github-dark");
    let first = h
        .code_to_html_with(
            "package main",
            &options,
            &mut HtmlRenderer::with_class_map(&mut map),
        )
        .unwrap();
    assert!(!first.contains("style=\""));
    assert!(first.contains(r#"<span class="_s_"#));
    assert!(first.starts_with(r#"<pre class="iro github-dark _s_"#));
    let before = map.len();
    let second = h
        .code_to_html_with(
            "package other",
            &options,
            &mut HtmlRenderer::with_class_map(&mut map),
        )
        .unwrap();
    assert!(second.contains(r#"<span class="_s_"#));
    assert!(map.len() >= before);
    let css = map.css();
    assert!(css.contains("color: #f97583"));
    assert!(css.contains("background-color: #24292e; color: #e1e4e8"));

    let multi = h
        .code_to_html_with(
            "package main",
            &CodeToHtmlOptions::multi("go", dual()),
            &mut HtmlRenderer::with_class_map(&mut map),
        )
        .unwrap();
    assert!(!multi.contains("style=\""));
    assert!(map.css().contains("--iro-light: #d73a49"));

    let plain = h.code_to_html("package main", &options).unwrap();
    assert!(plain.contains("style=\""));
}

#[test]
fn shiki_preset_shape_escaping_and_empty_source() {
    let h = highlighter();
    let html = h
        .code_to_html(
            "let s = \"<a>\"; // & 'q'",
            &CodeToHtmlOptions::new("javascript", "github-dark").shiki(),
        )
        .unwrap();
    assert_eq!(
        html,
        r#"<pre class="shiki github-dark" style="background-color:#24292e;color:#e1e4e8" tabindex="0"><code><span class="line"><span style="color:#F97583">let</span><span style="color:#E1E4E8"> s </span><span style="color:#F97583">=</span><span style="color:#9ECBFF"> "&#x3C;a>"</span><span style="color:#E1E4E8">; </span><span style="color:#6A737D">// &#x26; 'q'</span></span></code></pre>"#
    );
    let empty = h
        .code_to_html(
            "",
            &CodeToHtmlOptions::new("javascript", "github-dark").shiki(),
        )
        .unwrap();
    assert!(empty.contains(r#"<code><span class="line"></span></code>"#));
}

#[test]
fn output_is_deterministic_across_highlighters() {
    let code = "fn main() {\n    let x = \"<a & b>\";\n}\n";
    let mut outputs = Vec::new();
    for _ in 0..2 {
        let h = highlighter();
        let mut map = StyleClassMap::new();
        let single = h
            .code_to_html(code, &CodeToHtmlOptions::new("rust", "github-dark"))
            .unwrap();
        let multi = h
            .code_to_html(code, &CodeToHtmlOptions::multi("rust", dual()))
            .unwrap();
        let classed = h
            .code_to_html_with(
                code,
                &CodeToHtmlOptions::new("rust", "github-dark"),
                &mut HtmlRenderer::with_class_map(&mut map),
            )
            .unwrap();
        outputs.push((single, multi, classed, map.css()));
    }
    assert_eq!(outputs[0], outputs[1]);
}

/// Forces the node-tree path: the renderer streams only without transformers.
struct NoOp;

impl irosashi::Transformer for NoOp {
    fn name(&self) -> &str {
        "no-op"
    }
}

#[test]
fn streamed_html_matches_the_node_tree() {
    use irosashi::{CodeToTokensOptions, Dialect, HtmlOptions, LineRange, Renderer};

    let h = highlighter();
    let inputs = [
        (
            "go",
            "package main\n\nfunc main() {\n\tprintln(\"<a & 'b'>`\x00`\")\n}\n",
        ),
        ("html", "<a href=\"x?a=1&b=2\">t\u{0}é</a>\n<!-- c -->"),
        ("markdown", "# T\n\n*em* **b** ~~s~~ `c < d`\n"),
        (
            "typescript",
            "const s: string = `${a}` && b < c; // 日本語\n",
        ),
        ("rust", ""),
        ("text", "a  b\n\n <c>\n"),
        ("text", ""),
    ];
    let mut base = HtmlOptions {
        pre_class: Some("p\"q".to_owned()),
        code_class: Some("c&d".to_owned()),
        pre_attrs: BTreeMap::from([("data-x".to_owned(), "'\"`\u{0}&".to_owned())]),
        code_attrs: BTreeMap::from([("data-lang".to_owned(), "x".to_owned())]),
        highlight_lines: vec![LineRange::single(1)],
        inserted_lines: vec![LineRange::new(2, 3)],
        deleted_lines: vec![LineRange::new(3, 4)],
        ..HtmlOptions::default()
    };
    let mut variants = Vec::new();
    for dialect in [Dialect::Iro, Dialect::Shiki] {
        for default_color in [
            DefaultColor::First,
            DefaultColor::Key("dark".to_owned()),
            DefaultColor::Off,
            DefaultColor::LightDark,
        ] {
            for (merge_same_metadata, merge_whitespace) in [(false, false), (true, true)] {
                for focus in [false, true] {
                    base.dialect = dialect;
                    base.escape = match dialect {
                        Dialect::Iro => irosashi::Escape::Named,
                        _ => irosashi::Escape::Hex,
                    };
                    base.default_color = default_color.clone();
                    base.merge_same_metadata = merge_same_metadata;
                    base.merge_whitespace = merge_whitespace;
                    base.focus_lines = if focus {
                        vec![LineRange::single(2)]
                    } else {
                        Vec::new()
                    };
                    variants.push(base.clone());
                }
            }
        }
    }
    let mut checked = 0;
    for (lang, code) in inputs {
        let mut tokens = CodeToTokensOptions::new(lang, "github-dark");
        tokens.include_scopes = true;
        let single = h.code_to_tokens(code, &tokens).unwrap();
        let multi = h.code_to_tokens_multi(code, &dual(), &tokens).unwrap();
        for options in &variants {
            for result in [&single, &multi] {
                if result.themes.len() == 1 && options.default_color != DefaultColor::First {
                    continue;
                }
                for multi_theme in [None, Some(true)] {
                    let options = HtmlOptions {
                        multi_theme,
                        ..options.clone()
                    };
                    let streamed = HtmlRenderer::new().render(result, &options);
                    let tree = HtmlRenderer::new()
                        .with_transformers(vec![Box::new(NoOp)])
                        .render(result, &options);
                    assert_eq!(streamed, tree, "{lang} {options:?}");

                    let (mut a, mut b) = (StyleClassMap::new(), StyleClassMap::new());
                    let streamed = HtmlRenderer::with_class_map(&mut a).render(result, &options);
                    let tree = HtmlRenderer::with_class_map(&mut b)
                        .with_transformers(vec![Box::new(NoOp)])
                        .render(result, &options);
                    assert_eq!(streamed, tree, "{lang} classes {options:?}");
                    assert_eq!(a.css(), b.css());
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 300, "{checked}");
}
