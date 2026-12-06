use std::borrow::Cow;
use std::ops::Range;

/// Turns JSON with comments (JSONC, the format VS Code reads theme files in) into plain JSON.
///
/// Removes a leading UTF-8 byte order mark, `//` line comments, `/* */` block comments, and
/// a trailing comma before `}` or `]`. Comments and commas are overwritten with spaces and
/// line breaks are kept, so a `serde_json` error still reports the line and column of the
/// original text. Text inside strings is never changed.
///
/// Anything else is left for the JSON parser to reject: an unterminated block comment, a
/// lone `/`, or a comma with nothing before it (`[,]`, `[1,,]`). Plain JSON is returned
/// borrowed, without a copy.
///
/// ```
/// let json = irosashi::jsonc_to_json(b"{ \"a\": 1, // note\n}");
/// let value: serde_json::Value = serde_json::from_slice(&json).unwrap();
/// assert_eq!(value["a"], 1);
/// ```
pub fn jsonc_to_json(input: &[u8]) -> Cow<'_, [u8]> {
    let input = input.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(input);
    let blanks = blank_ranges(input);
    if blanks.is_empty() {
        return Cow::Borrowed(input);
    }
    let mut out = input.to_vec();
    for range in blanks {
        for byte in &mut out[range] {
            if *byte != b'\n' && *byte != b'\r' {
                *byte = b' ';
            }
        }
    }
    Cow::Owned(out)
}

enum State {
    Normal,
    String,
    StringEscape,
    LineComment(usize),
    BlockComment(usize),
}

fn blank_ranges(input: &[u8]) -> Vec<Range<usize>> {
    let mut blanks = Vec::new();
    let mut state = State::Normal;
    let mut last_significant: Option<u8> = None;
    // A comma whose fate depends on the next significant byte, with the byte before it.
    let mut pending_comma: Option<(usize, Option<u8>)> = None;
    let mut i = 0;
    while i < input.len() {
        let byte = input[i];
        match state {
            State::String => match byte {
                b'\\' => state = State::StringEscape,
                b'"' => state = State::Normal,
                _ => {}
            },
            State::StringEscape => state = State::String,
            State::LineComment(start) => {
                if byte == b'\n' || byte == b'\r' {
                    blanks.push(start..i);
                    state = State::Normal;
                }
            }
            State::BlockComment(start) => {
                if byte == b'*' && input.get(i + 1) == Some(&b'/') {
                    blanks.push(start..i + 2);
                    state = State::Normal;
                    i += 1;
                }
            }
            State::Normal => match byte {
                b' ' | b'\t' | b'\n' | b'\r' => {}
                b'/' if input.get(i + 1) == Some(&b'/') => {
                    state = State::LineComment(i);
                    i += 1;
                }
                b'/' if input.get(i + 1) == Some(&b'*') => {
                    state = State::BlockComment(i);
                    i += 1;
                }
                _ => {
                    if let Some((comma, before)) = pending_comma.take()
                        && matches!(byte, b'}' | b']')
                        && !matches!(before, None | Some(b'{' | b'[' | b','))
                    {
                        blanks.push(comma..comma + 1);
                    }
                    if byte == b',' {
                        pending_comma = Some((i, last_significant));
                    }
                    if byte == b'"' {
                        state = State::String;
                    }
                    last_significant = Some(byte);
                }
            },
        }
        i += 1;
    }
    if let State::LineComment(start) = state {
        blanks.push(start..input.len());
    }
    blanks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert(input: &str) -> String {
        String::from_utf8(jsonc_to_json(input.as_bytes()).into_owned()).unwrap()
    }

    fn parse(input: &str) -> Result<serde_json::Value, serde_json::Error> {
        serde_json::from_slice(&jsonc_to_json(input.as_bytes()))
    }

    #[test]
    fn plain_json_is_borrowed() {
        let input = br#"{"a": [1, 2], "b": "x, ]"}"#;
        assert!(matches!(jsonc_to_json(input), Cow::Borrowed(_)));
    }

    #[test]
    fn line_comments_become_spaces() {
        assert_eq!(convert("{ // note\n}"), "{        \n}");
        let eof = "{}// no newline";
        assert_eq!(convert(eof), format!("{{}}{}", " ".repeat(eof.len() - 2)));
        assert_eq!(convert("{ // crlf\r\n}"), "{        \r\n}");
    }

    #[test]
    fn block_comments_become_spaces_and_keep_line_breaks() {
        assert_eq!(convert("{ /* a\nb */ }"), "{     \n     }");
        assert_eq!(convert("[1 /* /* */, 2]"), "[1         , 2]");
        assert_eq!(convert("{/**/}"), "{    }");
        assert_eq!(convert("{/* é */}"), "{        }");
    }

    #[test]
    fn strings_are_never_touched() {
        let input = r#"{"url": "http://x/*y*/", "q": "a\"//b", "s": "\\", "t": "[1,]"}"#;
        assert!(matches!(jsonc_to_json(input.as_bytes()), Cow::Borrowed(_)));
        let value = parse(&format!("{input} // after a backslash string")).unwrap();
        assert_eq!(value["url"], "http://x/*y*/");
        assert_eq!(value["q"], "a\"//b");
        assert_eq!(value["s"], "\\");
        assert_eq!(value["t"], "[1,]");
    }

    #[test]
    fn trailing_commas_are_removed() {
        assert_eq!(convert("[1,]"), "[1 ]");
        assert_eq!(convert(r#"{"a":1,}"#), r#"{"a":1 }"#);
        assert_eq!(
            parse("[[1,],{\"a\":[],},]").unwrap(),
            serde_json::json!([[1], {"a": []}])
        );
        assert_eq!(
            parse("{\"a\": 1, // last\n /* c */ }").unwrap(),
            serde_json::json!({"a": 1})
        );
    }

    #[test]
    fn misplaced_commas_stay_errors() {
        for input in ["[,]", "{,}", "[1,,]", "[1,,2]", ","] {
            assert!(parse(input).is_err(), "{input}");
        }
    }

    #[test]
    fn byte_order_mark_is_dropped() {
        let input = b"\xEF\xBB\xBF{\"a\": 1}";
        let out = jsonc_to_json(input);
        assert!(matches!(out, Cow::Borrowed(_)));
        assert_eq!(&*out, b"{\"a\": 1}");
        assert!(parse("\u{feff}{\"a\": 1, }").is_ok());
    }

    #[test]
    fn broken_input_is_left_for_the_parser() {
        assert_eq!(convert("{ /* open"), "{ /* open");
        assert!(parse("{ /* open").is_err());
        assert!(parse("{ / }").is_err());
        assert!(parse("{\"a\": \"open").is_err());
    }

    #[test]
    fn errors_report_the_original_position() {
        let err = parse("{\n  // one\n  /* two\n  three */\n  \"a\": nope\n}").unwrap_err();
        let plain = serde_json::from_str::<serde_json::Value>(
            "{



  \"a\": nope
}",
        )
        .unwrap_err();
        assert_eq!((err.line(), err.column()), (plain.line(), plain.column()));
        assert_eq!(err.line(), 5);
    }
}
