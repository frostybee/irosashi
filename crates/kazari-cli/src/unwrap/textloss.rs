use std::ops::Range;

use super::textwalk::{is_gutter_element, recover_text_except};
use super::{Region, any_attrs, find_element, has_class, subtree};
use crate::html::Token;

/// Controls and resources. Their text is not page content, so losing it with the block is
/// fine.
const CHROME_ELEMENTS: [&str; 6] = ["button", "script", "style", "svg", "noscript", "template"];

const BLOCK_CONTAINERS: [&str; 4] = ["div", "figure", "table", "pre"];

/// The bytes of the page that the rendered block replaces. When the region holds page text
/// that is not part of the recovered code, such as a caption, the range shrinks to the
/// element that holds only the code. `None` when no such element exists or when the region
/// holds another block, because replacing the region would delete text of the page.
pub fn limit_to_code(tokens: &[Token], region: &Region) -> Option<Range<usize>> {
    let (first, last) = (tokens.first()?, tokens.last()?);
    let whole = first.raw.start..last.end();

    let code = squeeze(&region.code);
    if squeeze(&visible_text(&tokens[1..], &[])).len() <= code.len() {
        return Some(whole);
    }
    if code.is_empty() {
        return None;
    }
    for (i, tok) in tokens.iter().enumerate().skip(1) {
        if !BLOCK_CONTAINERS.iter().any(|tag| tok.is_start(tag)) {
            continue;
        }
        let (inner, next) = subtree(tokens, i);
        if squeeze(&visible_text(inner, &[])) != code {
            continue;
        }
        if find_element(&tokens[..i], 1, "pre", any_attrs).is_some()
            || find_element(tokens, next, "pre", any_attrs).is_some()
        {
            return None;
        }
        return Some(tok.raw.start..tokens[next - 1].end());
    }
    None
}

/// Removes all white space, which markup between blocks adds freely.
pub fn squeeze(s: &str) -> String {
    s.split_whitespace().collect()
}

/// Recovers text without the text of controls and of the elements in `skip`.
pub fn visible_text(tokens: &[Token], skip: &[&str]) -> String {
    recover_text_except(tokens, |tok| {
        // Chroma puts lntd on the code cell of its line number table too. The numbers
        // themselves are in lnt elements.
        CHROME_ELEMENTS.contains(&tok.name.as_str())
            || skip.contains(&tok.name.as_str())
            || (is_gutter_element(&tok.attrs) && !has_class(&tok.attrs, "lntd"))
    })
}
