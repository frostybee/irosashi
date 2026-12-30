//! comrak adapter: fenced code blocks in a comrak document tree are rendered through
//! [`Kazari`] and replaced by one raw node each. With `Config::code_groups` on,
//! `:::code-group [sync="key"]` ... `:::` containers around fences render as a tab bar
//! with one panel per fence.
//!
//! The replacement is a [`NodeValue::Raw`] node, which comrak writes verbatim. The
//! highlighted blocks therefore appear whether or not `options.render.unsafe` allows the
//! document's own raw HTML.

use std::collections::HashSet;

use ::comrak::nodes::{AstNode, NodeValue};
use ::comrak::{Arena, Node, Options, format_html, parse_document};

use crate::code_group::{GROUP_CLOSER, GROUP_OPENER, extract_sync_key, render_group};
use crate::engine::Kazari;
use crate::error::Error;

/// Parses `markdown` with `options`, highlights every fence, and returns the HTML.
pub fn render_markdown(
    engine: &Kazari,
    markdown: &str,
    options: &Options,
) -> Result<String, Error> {
    let arena = Arena::new();
    let root = parse_document(&arena, markdown, options);
    highlight_ast(engine, root)?;
    let mut html = String::with_capacity(markdown.len() * 2);
    format_html(root, options, &mut html).map_err(|e| Error::Highlight(e.to_string()))?;
    Ok(html)
}

/// Replaces every fenced code block (and, when enabled, every code group) under `root`
/// with a [`NodeValue::Raw`] node holding the rendered HTML; every other node is left
/// alone. Indented code blocks are left to comrak.
///
/// A code group is looked for among the siblings of its opening paragraph: it ends at
/// the closing `:::` paragraph or at the last sibling. Everything in it that is not a
/// fence is dropped, and a group without fences is removed.
///
/// On an error the tree is left partly rewritten.
pub fn highlight_ast<'a>(engine: &Kazari, root: Node<'a>) -> Result<(), Error> {
    let code_groups = engine.config().code_groups;
    let nodes: Vec<Node<'a>> = root.descendants().collect();
    let mut removed: HashSet<*const AstNode<'a>> = HashSet::new();

    for node in nodes {
        if removed.contains(&std::ptr::from_ref(node)) {
            continue;
        }
        if let Some((info, code)) = fence(node) {
            set_raw(node, engine.render_with_meta(&code, &info)?);
            continue;
        }
        if !code_groups {
            continue;
        }
        let Some(sync) = group_opener(node) else {
            continue;
        };

        let mut blocks = Vec::new();
        let mut consumed = Vec::new();
        let mut next = node.next_sibling();
        while let Some(sibling) = next {
            next = sibling.next_sibling();
            consumed.push(sibling);
            if paragraph_text(sibling).is_some_and(|text| text.trim() == GROUP_CLOSER) {
                break;
            }
            blocks.extend(sibling.descendants().filter_map(fence));
        }
        let html = if blocks.is_empty() {
            None
        } else {
            Some(render_group(engine, &sync, &blocks)?)
        };

        for gone in consumed.iter().flat_map(|n| n.descendants()) {
            removed.insert(std::ptr::from_ref(gone));
        }
        for sibling in consumed {
            sibling.detach();
        }
        for child in node.children().collect::<Vec<_>>() {
            removed.insert(std::ptr::from_ref(child));
            child.detach();
        }
        match html {
            Some(html) => set_raw(node, html),
            None => node.detach(),
        }
    }
    Ok(())
}

/// The info string and the code of a fenced code block, without trailing newlines.
fn fence(node: Node<'_>) -> Option<(String, String)> {
    match &node.data().value {
        NodeValue::CodeBlock(block) if block.fenced => Some((
            block.info.clone(),
            block.literal.trim_end_matches('\n').to_owned(),
        )),
        _ => None,
    }
}

/// The text of a paragraph made of exactly one text node.
fn paragraph_text(node: Node<'_>) -> Option<String> {
    if !matches!(node.data().value, NodeValue::Paragraph) {
        return None;
    }
    let mut children = node.children();
    let (Some(only), None) = (children.next(), children.next()) else {
        return None;
    };
    match &only.data().value {
        NodeValue::Text(text) => Some(text.to_string()),
        _ => None,
    }
}

/// The `sync` key of a paragraph that opens a code group.
fn group_opener(node: Node<'_>) -> Option<String> {
    let text = paragraph_text(node)?;
    let rest = text.trim().strip_prefix(GROUP_OPENER)?;
    Some(extract_sync_key(rest.trim()))
}

fn set_raw(node: Node<'_>, mut html: String) {
    if !html.ends_with('\n') {
        html.push('\n');
    }
    node.data_mut().value = NodeValue::Raw(html);
}

#[cfg(all(test, feature = "irosashi"))]
mod tests {
    use ::comrak::format_commonmark;

    use super::*;

    fn engine() -> Kazari {
        Kazari::builder(irosashi::Highlighter::new().unwrap())
            .themes("github-light", Some("github-dark"))
            .build()
            .unwrap()
    }

    fn group_engine() -> Kazari {
        Kazari::builder(irosashi::Highlighter::new().unwrap())
            .themes("github-light", Some("github-dark"))
            .code_groups(true)
            .build()
            .unwrap()
    }

    fn render(kz: &Kazari, md: &str) -> String {
        render_markdown(kz, md, &Options::default()).unwrap()
    }

    #[test]
    fn fence_becomes_kazari_block() {
        let html = render(&engine(), "# Title\n\n```go\npackage main\n```\n\nAfter.\n");
        assert!(html.contains("<h1>Title</h1>"));
        assert!(html.contains("class=\"kazari-block kz-hover-buttons not-content"));
        assert!(html.contains("data-lang=\"go\""));
        assert!(html.contains("package"));
        assert!(html.contains("<p>After.</p>"));
        assert!(!html.contains("<pre><code"));
    }

    #[test]
    fn prose_only_is_untouched() {
        let md = "# Hello\n\nJust *text*.\n";
        let html = render(&engine(), md);
        assert_eq!(html, "<h1>Hello</h1>\n<p>Just <em>text</em>.</p>\n");
        assert_eq!(html, ::comrak::markdown_to_html(md, &Options::default()));
    }

    #[test]
    fn meta_reaches_the_engine() {
        let html = render(
            &engine(),
            "```go title=\"main.go\" showLineNumbers\npackage main\n```\n",
        );
        assert!(html.contains("main.go"));
        assert!(html.contains("has-title"));
        assert!(html.contains("kz-ln"));
    }

    #[test]
    fn bare_and_empty_fences_are_wrapped() {
        let bare = render(&engine(), "```\nplain text\n```\n");
        assert!(bare.contains("kazari-block"));
        assert!(bare.contains("plain text"));
        let empty = render(&engine(), "```\n```\n");
        assert!(empty.contains("kazari-block"));
    }

    #[test]
    fn several_fences_and_tilde_fences() {
        let html = render(&engine(), "```js\na\n```\n\ntext\n\n~~~py\nb\n~~~\n");
        assert_eq!(html.matches("class=\"kazari-block").count(), 2);
        assert!(html.contains("data-lang=\"js\""));
        assert!(html.contains("data-lang=\"py\""));
    }

    #[test]
    fn nested_fences_are_highlighted() {
        let html = render(
            &engine(),
            "- item\n\n  ```js\n  a\n  ```\n\n> ```py\n> b\n> ```\n",
        );
        assert_eq!(html.matches("class=\"kazari-block").count(), 2);
        assert!(html.contains("<li>"));
        assert!(html.contains("<blockquote>"));
    }

    #[test]
    fn trailing_newlines_are_trimmed() {
        let html = render(&engine(), "```text\na\n\n\n```\n");
        assert!(html.contains("data-lines=\"1\""), "{html}");
    }

    #[test]
    fn indented_block_passes_through() {
        let html = render(&engine(), "para\n\n    indented\n");
        assert!(html.contains("<pre><code>indented\n</code></pre>"));
        assert!(!html.contains("kazari-block"));
    }

    #[test]
    fn unknown_language_renders_without_error() {
        let html = render(&engine(), "```plantuml\n@startuml\n```\n");
        assert!(html.contains("kazari-block"));
        assert!(html.contains("@startuml"));
    }

    struct FailingHighlighter;

    impl crate::highlighter::Highlighter for FailingHighlighter {
        fn tokenize(
            &self,
            _: &str,
            _: &str,
            _: &str,
            _: Option<&str>,
        ) -> Result<crate::highlighter::Highlighted, crate::Error> {
            Err(crate::Error::Highlight("broken".to_owned()))
        }

        fn theme_info(&self, _: &str) -> Result<crate::ThemeInfo, crate::Error> {
            Ok(crate::ThemeInfo::default())
        }
    }

    #[test]
    fn engine_error_aborts_conversion() {
        let kz = Kazari::builder(FailingHighlighter).build().unwrap();
        let err = render_markdown(&kz, "```js\nx\n```\n", &Options::default());
        assert!(err.is_err());
    }

    #[test]
    fn mermaid_passes_through_by_default() {
        let html = render(&engine(), "```mermaid\ngraph TD; A-->B\n```\n");
        assert_eq!(html, "<pre class=\"mermaid\">graph TD; A--&gt;B</pre>\n");

        let kz = Kazari::builder(irosashi::Highlighter::new().unwrap())
            .themes("github-light", None)
            .mermaid_pass_through(false)
            .build()
            .unwrap();
        let html = render(&kz, "```mermaid\ngraph TD; A-->B\n```\n");
        assert!(html.contains("kazari-block"));
        assert!(!html.contains("class=\"mermaid\""));
    }

    #[test]
    fn blocks_survive_without_unsafe_html() {
        let md = "<script>alert(1)</script>\n\n```js\nlet x;\n```\n";
        let safe = render(&engine(), md);
        assert!(safe.contains("kazari-block"));
        assert!(!safe.contains("<script>"));
        assert!(safe.contains("<!-- raw HTML omitted -->"));

        let mut options = Options::default();
        options.render.r#unsafe = true;
        let raw = render_markdown(&engine(), md, &options).unwrap();
        assert!(raw.contains("kazari-block"));
        assert!(raw.contains("<script>alert(1)</script>"));
    }

    const GROUP: &str =
        ":::code-group\n\n```go\nfmt.Println()\n```\n\n```python\nprint()\n```\n\n:::\n";

    #[test]
    fn code_group_renders_tabs_and_panels() {
        let html = render(&group_engine(), GROUP);
        assert!(html.contains("class=\"kazari-block kz-group not-content\">"));
        assert!(html.contains("role=\"tablist\""));
        assert_eq!(html.matches("role=\"tab\"").count(), 2);
        assert_eq!(html.matches("aria-selected=\"true\"").count(), 1);
        assert_eq!(html.matches("tabindex=\"0\"").count(), 1);
        assert_eq!(html.matches("role=\"tabpanel\"").count(), 2);
        assert_eq!(html.matches("role=\"tabpanel\" hidden>").count(), 1);
        assert!(html.contains(">Go</button>"));
        assert!(html.contains(">Python</button>"));
        assert!(!html.contains(":::"));
        assert!(!html.contains("data-sync"));
    }

    #[test]
    fn code_group_labels() {
        let md = ":::code-group\n```go title=\"Server\"\nx\n```\n```js\n// app.js\nx\n```\n```\nx\n```\n:::\n";
        let html = render(&group_engine(), md);
        assert!(html.contains(">Server</button>"));
        assert!(html.contains(">app.js</button>"));
        assert!(html.contains(">Code</button>"));
    }

    #[test]
    fn code_group_sync_keys() {
        let kz = group_engine();
        let double = render(
            &kz,
            &GROUP.replacen(":::code-group", ":::code-group sync=\"lang\"", 1),
        );
        assert!(double.contains("data-sync=\"lang\""));
        let single = render(
            &kz,
            &GROUP.replacen(":::code-group", ":::code-group sync='lang'", 1),
        );
        assert!(single.contains("data-sync=\"lang\""));
        let escaped = render(
            &kz,
            &GROUP.replacen(":::code-group", ":::code-group sync=\"a&b\"", 1),
        );
        assert!(escaped.contains("data-sync=\"a&amp;b\""));
    }

    #[test]
    fn code_group_edge_cases() {
        let kz = group_engine();
        let single = render(&kz, ":::code-group\n```go\nx\n```\n:::\n");
        assert_eq!(single.matches("role=\"tab\"").count(), 1);

        let empty = render(&kz, "before\n\n:::code-group\n\nprose\n\n:::\n\nafter\n");
        assert!(!empty.contains("kz-group"));
        assert_eq!(empty, "<p>before</p>\n<p>after</p>\n");

        let unterminated = render(&kz, ":::code-group\n```go\nx\n```\n");
        assert_eq!(unterminated.matches("role=\"tab\"").count(), 1);

        let outside = render(
            &kz,
            "```rust\nx\n```\n\n:::code-group\n```go\nx\n```\n:::\n\n```js\ny\n```\n",
        );
        assert_eq!(outside.matches("role=\"tab\"").count(), 1);
        assert_eq!(
            outside
                .matches("class=\"kazari-block kz-hover-buttons not-content")
                .count(),
            3
        );
        assert_eq!(outside.matches("kz-group not-content").count(), 1);
    }

    /// An unclosed group ends with its container: the fence after the quote is not a tab.
    #[test]
    fn unclosed_group_ends_at_its_last_sibling() {
        let html = render(
            &group_engine(),
            "> :::code-group\n>\n> ```go\n> x\n> ```\n\n```js\ny\n```\n",
        );
        assert_eq!(html.matches("role=\"tab\"").count(), 1);
        assert!(html.contains("<blockquote>"));
        assert!(html.contains("data-lang=\"js\""));
    }

    #[test]
    fn code_group_syntax_is_plain_text_when_disabled() {
        let html = render(&engine(), GROUP);
        assert!(!html.contains("kz-group"));
        assert!(html.contains("<p>:::code-group</p>"));
        assert!(html.contains("<p>:::</p>"));
        assert_eq!(html.matches("class=\"kazari-block").count(), 2);
    }

    #[test]
    fn other_paragraphs_are_left_alone() {
        let html = render(&group_engine(), "a *b* c\n\nd\ne\n\n::: note\n");
        assert_eq!(
            html,
            "<p>a <em>b</em> c</p>\n<p>d\ne</p>\n<p>::: note</p>\n"
        );
    }

    #[test]
    fn highlight_ast_works_with_any_formatter() {
        let kz = engine();
        let options = Options::default();
        let arena = Arena::new();
        let root = parse_document(&arena, "text\n\n```js\nlet x;\n```\n", &options);
        highlight_ast(&kz, root).unwrap();
        assert!(
            root.children()
                .any(|node| matches!(node.data().value, NodeValue::Raw(_)))
        );
        let mut commonmark = String::new();
        format_commonmark(root, &options, &mut commonmark).unwrap();
        assert!(commonmark.starts_with("text\n\n"));
        assert!(commonmark.contains("kazari-block"));
        assert!(!commonmark.contains("```"));
    }

    #[cfg(feature = "markdown")]
    #[test]
    fn blocks_match_the_pulldown_adapter() {
        fn blocks(html: &str) -> Vec<&str> {
            let mut out = Vec::new();
            let mut rest = html;
            while let Some(start) = rest.find("<div class=\"kazari-block") {
                let from = &rest[start..];
                let end = from[1..]
                    .find("<div class=\"kazari-block")
                    .map_or(from.len(), |next| next + 1);
                out.push(from[..end].trim_end());
                rest = &from[end..];
            }
            out
        }

        let md = "# T\n\n```rust title=\"a.rs\" showLineNumbers {2}\nfn main() {\n    let x = 1;\n}\n```\n\nprose\n\n```bash\ncargo build\n```\n\n```\nplain <b> & text\n```\n";
        let kz = engine();
        let ours = render(&kz, md);
        let theirs =
            crate::markdown::render_markdown(&kz, md, pulldown_cmark::Options::empty()).unwrap();
        let (ours, theirs) = (blocks(&ours), blocks(&theirs));
        assert_eq!(ours.len(), 3);
        assert_eq!(ours, theirs);

        let kz = group_engine();
        let grouped = GROUP.replacen(":::code-group", ":::code-group sync=\"lang\"", 1);
        assert_eq!(
            render(&kz, &grouped).trim_end(),
            crate::markdown::render_markdown(&kz, &grouped, pulldown_cmark::Options::empty())
                .unwrap()
                .trim_end()
        );
    }
}
