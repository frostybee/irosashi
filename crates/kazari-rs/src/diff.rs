use std::sync::LazyLock;

use regex::Regex;

use crate::types::{LineMarker, LineRange, MarkerType};

/// Lines that git adds to a patch and that are not part of the code. The `---` and
/// `+++` lines need their neighbour to tell them apart from code, see `patch_headers`.
static PATCH_LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(@@ .*@@|diff --git |index [0-9a-f]+\.\.[0-9a-f]+|\\ No newline at end of file)")
        .unwrap()
});

pub fn process_diff_block(code: &str) -> (String, Vec<LineMarker>) {
    let lines: Vec<&str> = code.split('\n').collect();
    let spaces = prefix_spaces(&lines);
    let mut stripped = Vec::with_capacity(lines.len());
    let mut ins_lines = Vec::new();
    let mut del_lines = Vec::new();

    for (i, line) in lines.iter().enumerate() {
        let line_num = i + 1;
        if line.is_empty() {
            stripped.push(String::new());
            continue;
        }
        match line.as_bytes()[0] {
            b'+' => {
                stripped.push(strip_diff_prefix(line, spaces.after_sign));
                ins_lines.push(LineRange::single(line_num));
            }
            b'-' => {
                stripped.push(strip_diff_prefix(line, spaces.after_sign));
                del_lines.push(LineRange::single(line_num));
            }
            b' ' => {
                stripped.push(strip_diff_prefix(line, spaces.after_context));
            }
            _ => {
                stripped.push((*line).to_owned());
            }
        }
    }

    let mut markers = Vec::new();
    if !ins_lines.is_empty() {
        markers.push(LineMarker {
            marker_type: MarkerType::Ins,
            lines: ins_lines,
            label: String::new(),
        });
    }
    if !del_lines.is_empty() {
        markers.push(LineMarker {
            marker_type: MarkerType::Del,
            lines: del_lines,
            label: String::new(),
        });
    }

    (stripped.join("\n"), markers)
}

/// The code after the change: no removed lines and no patch headers. A diff that only
/// removes lines gives those lines. `stripped` is what `process_diff_block` returned
/// for the same code.
pub fn new_code(code: &str, stripped: &str) -> String {
    let lines: Vec<&str> = code.split('\n').collect();
    let headers = patch_headers(&lines);
    let mut kept = Vec::new();
    let mut removed = Vec::new();
    for ((line, stripped), header) in lines.iter().zip(stripped.split('\n')).zip(headers) {
        if header {
            continue;
        }
        if line.starts_with('-') {
            removed.push(stripped);
        } else {
            kept.push(stripped);
        }
    }
    kept_or_removed(&kept, &removed)
}

/// The code without the lines carrying a `Del` marker: what a reader wants on the
/// clipboard is the result of the change. When nothing else is left, the removed lines.
pub fn drop_deleted_lines(code: &str, markers: &[LineMarker]) -> String {
    let deleted: Vec<&LineRange> = markers
        .iter()
        .filter(|m| m.marker_type == MarkerType::Del)
        .flat_map(|m| &m.lines)
        .collect();
    if deleted.is_empty() {
        return code.to_owned();
    }
    let mut kept = Vec::new();
    let mut removed = Vec::new();
    for (i, line) in code.split('\n').enumerate() {
        if deleted.iter().any(|r| r.contains(i + 1)) {
            removed.push(line);
        } else {
            kept.push(line);
        }
    }
    kept_or_removed(&kept, &removed)
}

fn kept_or_removed(kept: &[&str], removed: &[&str]) -> String {
    if kept.iter().all(|line| line.trim().is_empty()) && !removed.is_empty() {
        removed.join("\n")
    } else {
        kept.join("\n")
    }
}

fn patch_headers(lines: &[&str]) -> Vec<bool> {
    let mut headers: Vec<bool> = lines.iter().map(|line| PATCH_LINE.is_match(line)).collect();
    for i in 1..lines.len() {
        if lines[i - 1].starts_with("--- ") && lines[i].starts_with("+++ ") {
            headers[i - 1] = true;
            headers[i] = true;
        }
    }
    headers
}

/// Whether a space after the first column belongs to the prefix.
struct PrefixSpaces {
    after_sign: bool,
    after_context: bool,
}

/// Git writes one column in front of the code, but people also write `+ code`. The
/// whole block decides, so changed lines keep their position next to unchanged ones.
fn prefix_spaces(lines: &[&str]) -> PrefixSpaces {
    let decide = |after_sign, after_context| PrefixSpaces {
        after_sign,
        after_context,
    };
    let headers = patch_headers(lines);
    let mut signs = 0;
    let mut context = 0;
    let mut least = usize::MAX;
    let mut signs_odd = true;
    let mut context_even = true;

    for (line, header) in lines.iter().zip(headers) {
        if header || line.trim().is_empty() {
            continue;
        }
        let is_sign = line.starts_with(['+', '-']);
        if !is_sign && !line.starts_with(' ') {
            // Unchanged lines without a prefix do not tell where the code starts.
            return decide(true, false);
        }
        let rest = &line[1..];
        if rest.trim().is_empty() {
            continue;
        }
        let spaces = rest.len() - rest.trim_start_matches(' ').len();
        least = least.min(spaces);
        if is_sign {
            signs += 1;
            signs_odd &= spaces % 2 == 1;
        } else {
            context += 1;
            context_even &= spaces % 2 == 0;
        }
    }

    if signs == 0 {
        decide(true, false)
    } else if least == 1 {
        decide(true, true)
    } else {
        decide(context > 0 && signs_odd && context_even, false)
    }
}

fn strip_diff_prefix(line: &str, with_space: bool) -> String {
    let rest = &line[1..];
    let rest = if with_space {
        rest.strip_prefix(' ').unwrap_or(rest)
    } else {
        rest
    };
    rest.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_prefixes_and_generates_markers() {
        let code = "+ added\n- removed\n context\n more context";
        let (stripped, markers) = process_diff_block(code);
        assert_eq!(stripped, "added\nremoved\ncontext\nmore context");
        assert_eq!(markers.len(), 2);
        assert_eq!(markers[0].marker_type, MarkerType::Ins);
        assert_eq!(markers[0].lines, [LineRange::single(1)]);
        assert_eq!(markers[1].marker_type, MarkerType::Del);
        assert_eq!(markers[1].lines, [LineRange::single(2)]);
    }

    #[test]
    fn empty_lines_preserved() {
        let code = "+ a\n\n- b";
        let (stripped, markers) = process_diff_block(code);
        assert_eq!(stripped, "a\n\nb");
        assert_eq!(markers.len(), 2);
    }

    #[test]
    fn no_prefix_lines_kept_as_is() {
        let code = "header\n+ added";
        let (stripped, markers) = process_diff_block(code);
        assert_eq!(stripped, "header\nadded");
        assert_eq!(markers.len(), 1);
        assert_eq!(markers[0].lines, [LineRange::single(2)]);
    }

    #[test]
    fn prefix_without_space_strips_only_prefix_char() {
        let code = "+compact\n-also";
        let (stripped, _) = process_diff_block(code);
        assert_eq!(stripped, "compact\nalso");
    }

    #[test]
    fn single_char_prefix_produces_empty_string() {
        let code = "+";
        let (stripped, markers) = process_diff_block(code);
        assert_eq!(stripped, "");
        assert_eq!(markers[0].marker_type, MarkerType::Ins);
    }

    #[test]
    fn drop_deleted_lines_keeps_everything_else() {
        let (stripped, markers) = process_diff_block("+ a\n- b\n c\n- d");
        assert_eq!(drop_deleted_lines(&stripped, &markers), "a\nc");
        assert_eq!(drop_deleted_lines("x\ny", &[]), "x\ny");
    }

    #[test]
    fn no_diff_markers_returns_empty_markers() {
        let code = " plain\n text";
        let (stripped, markers) = process_diff_block(code);
        assert_eq!(stripped, "plain\ntext");
        assert!(markers.is_empty());
    }

    #[test]
    fn changed_and_unchanged_lines_align() {
        for (code, want) in [
            (
                " func a() {\n-    x := 1\n+    x := 2\n     y := 3\n }",
                "func a() {\n    x := 1\n    x := 2\n    y := 3\n}",
            ),
            (
                " const c = {\n-  port: 3000,\n+  port: 8080,\n   host: 1,\n };",
                "const c = {\n  port: 3000,\n  port: 8080,\n  host: 1,\n};",
            ),
            (
                "  a {\n-   x: 1\n+   x: 2\n    y: 1\n  }",
                "a {\n  x: 1\n  x: 2\n  y: 1\n}",
            ),
            (" f() {\n+   x\n   y\n }", "f() {\n  x\n  y\n}"),
            (
                " /**\n- * a\n+ * b\n  * c\n  */",
                "/**\n * a\n * b\n * c\n */",
            ),
            (" f {\n+\tx\n \ty\n }", "f {\n\tx\n\ty\n}"),
            ("+a\n+  b", "a\n  b"),
            ("+ a\n+   b\n+", "a\n  b\n"),
            (" a {\n+\n+  b\n }", "a {\n\n  b\n}"),
            (
                "{\n+ \"a\": 1,\n  \"b\": 2\n}",
                "{\n\"a\": 1,\n \"b\": 2\n}",
            ),
            (
                "--- a/x\n+++ b/x\n@@ -1 +1 @@\n f {\n-  a\n+  b\n }",
                "-- a/x\n++ b/x\n@@ -1 +1 @@\nf {\n  a\n  b\n}",
            ),
        ] {
            assert_eq!(process_diff_block(code).0, want, "{code:?}");
        }
    }
}
