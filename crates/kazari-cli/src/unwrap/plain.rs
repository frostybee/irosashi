use super::linehighlight::{build_meta, collapse_ranges};
use super::textloss::{squeeze, visible_text};
use super::{
    Region, any_attrs, attr_value, class_with_prefix, find_element, has_class, is_void,
    recover_text, strip_prefix, subtree, trim_code,
};
use crate::html::{Token, TokenKind};

/// The generic pre > code shape emitted by mdBook, markdown-it, Hugo with codeFences
/// disabled, and hand written pages. Runs last in the bare pre chain and matches even
/// without a language class; the unlabeled block policy belongs to the processor. A pre
/// without any code element falls through unclaimed. Lines mdBook hides behind its toggle
/// (span.boring) become a collapse range. Expressive Code output is declined:
/// its div.ec-line structure carries no newline text nodes, so generic recovery would glue
/// every line together.
pub fn fallback(tokens: &[Token]) -> Option<Region> {
    let root = tokens.first()?;
    if !root.is_start("pre") {
        return None;
    }
    let ci = find_element(tokens, 1, "code", any_attrs)?;
    let (code_inner, _) = subtree(tokens, ci);
    if find_element(code_inner, 0, "div", |a| has_class(a, "ec-line")).is_some() {
        return None;
    }
    let lang = if let Some(c) = class_with_prefix(&tokens[ci].attrs, "language-") {
        strip_prefix(c, "language-")
    } else if let Some(v) = attr_value(&tokens[ci].attrs, "data-lang") {
        v
    } else if let Some(c) = class_with_prefix(&root.attrs, "language-") {
        strip_prefix(c, "language-")
    } else {
        ""
    };
    let mut code = trim_code(recover_text(code_inner));
    let mut hidden = collect_boring_lines(code_inner);

    // Some pages wrap every line in a code element of its own. Other text in the pre means
    // it is not a code block, and must stay as it is.
    let (inner, _) = subtree(tokens, 0);
    let whole = visible_text(inner, &[]);
    if squeeze(&whole).len() > squeeze(&code).len() {
        if !squeeze(&visible_text(inner, &["code"])).is_empty() {
            return None;
        }
        code = trim_code(whole.strip_prefix('\n').unwrap_or(&whole).to_owned());
        hidden.clear();
    }
    let line_count = code.split('\n').count();
    hidden.retain(|&n| n <= line_count);
    let mut meta = build_meta(lang, &[]);
    if !hidden.is_empty() {
        if !meta.is_empty() {
            meta.push(' ');
        }
        meta.push_str("collapse={");
        meta.push_str(&collapse_ranges(&hidden));
        meta.push('}');
    }
    Some(Region {
        lang: lang.to_owned(),
        meta,
        code,
    })
}

/// The 1-based numbers of the lines inside mdBook's span.boring wrappers. mdBook emits one
/// span per hidden line with the newline inside it; a span over a run of lines is read the
/// same way, and a span that ends in a newline does not claim the line after it.
fn collect_boring_lines(tokens: &[Token]) -> Vec<usize> {
    let mut lines = Vec::new();
    let mut line = 1;
    let mut at_line_start = true;
    let mut depth: usize = 0;
    let mut boring_above: Option<usize> = None;
    for tok in tokens {
        match tok.kind {
            TokenKind::Start => {
                if is_void(&tok.name) {
                    continue;
                }
                depth += 1;
                if boring_above.is_none() && tok.name == "span" && has_class(&tok.attrs, "boring") {
                    boring_above = Some(depth - 1);
                }
            }
            TokenKind::End => {
                if is_void(&tok.name) {
                    continue;
                }
                depth = depth.saturating_sub(1);
                if boring_above.is_some_and(|b| depth <= b) {
                    boring_above = None;
                }
            }
            TokenKind::Text => {
                for ch in tok.data.chars() {
                    if ch == '\n' {
                        // An empty hidden line is still a hidden line.
                        if boring_above.is_some() && at_line_start {
                            push_line(&mut lines, line);
                        }
                        line += 1;
                        at_line_start = true;
                    } else {
                        if boring_above.is_some() {
                            push_line(&mut lines, line);
                        }
                        at_line_start = false;
                    }
                }
            }
            _ => {}
        }
    }
    lines
}

fn push_line(lines: &mut Vec<usize>, line: usize) {
    if lines.last() != Some(&line) {
        lines.push(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::html::tokenize;

    fn region(src: &str) -> Region {
        fallback(&tokenize(src.as_bytes())).unwrap()
    }

    #[test]
    fn boring_span_per_line_becomes_collapse_ranges() {
        let r = region(
            "<pre><code class=\"language-rust\"><span class=\"boring\">use a;\n</span>fn main() {\n<span class=\"boring\">    let x = 1;\n</span><span class=\"boring\">    let y = 2;\n</span>}\n</code></pre>",
        );
        assert_eq!(r.meta, "rust collapse={1,3-4}");
        assert_eq!(
            r.code,
            "use a;\nfn main() {\n    let x = 1;\n    let y = 2;\n}"
        );
    }

    #[test]
    fn boring_span_over_a_run_of_lines() {
        let r = region(
            "<pre><code class=\"language-rust\">a\n<span class=\"boring\">b\nc\n</span>d</code></pre>",
        );
        assert_eq!(r.meta, "rust collapse={2-3}");
    }

    #[test]
    fn boring_last_line_without_newline_and_empty_hidden_line() {
        let r = region(
            "<pre><code>a\n<span class=\"boring\">\n</span><span class=\"boring\">c</span></code></pre>",
        );
        assert_eq!(r.meta, "collapse={2-3}");
        assert_eq!(r.code, "a\n\nc");
    }

    #[test]
    fn hidden_lines_trimmed_off_the_end_are_dropped() {
        let r = region(
            "<pre><code class=\"language-rust\">a\n<span class=\"boring\">\n</span></code></pre>",
        );
        assert_eq!(r.meta, "rust");
        assert_eq!(r.code, "a");
    }

    #[test]
    fn no_boring_spans_leaves_meta_alone() {
        let r = region(
            "<pre><code class=\"language-rust\"><span class=\"hljs-keyword\">fn</span> main() {}\n</code></pre>",
        );
        assert_eq!(r.meta, "rust");
    }
}
