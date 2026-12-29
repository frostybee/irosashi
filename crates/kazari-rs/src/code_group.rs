//! `:::code-group` containers, shared by the markdown adapters: the syntax markers, the
//! `sync` key and the tab bar HTML around the rendered fences.

use crate::engine::Kazari;
use crate::error::Error;
use crate::escape::{escape_attr, escape_text};
use crate::frame;
use crate::meta;

pub(crate) const GROUP_OPENER: &str = ":::code-group";
pub(crate) const GROUP_CLOSER: &str = ":::";

pub(crate) fn extract_sync_key(rest: &str) -> String {
    for prefix in ["sync=\"", "sync='"] {
        if let Some(after) = rest.strip_prefix(prefix) {
            let quote = prefix.chars().last().unwrap_or('"');
            if let Some(end) = after.find(quote) {
                return after[..end].to_owned();
            }
        }
    }
    String::new()
}

/// `blocks` are (info string, code) pairs in tab order.
pub(crate) fn render_group(
    engine: &Kazari,
    sync: &str,
    blocks: &[(String, String)],
) -> Result<String, Error> {
    let mut html = String::new();
    if sync.is_empty() {
        html.push_str("<div class=\"kazari-block kz-group not-content\">");
    } else {
        html.push_str(&format!(
            "<div class=\"kazari-block kz-group not-content\" data-sync=\"{}\">",
            escape_attr(sync)
        ));
    }

    html.push_str("<div class=\"kz-group-tabs\" role=\"tablist\" aria-label=\"Code variants\">");
    for (i, (info, code)) in blocks.iter().enumerate() {
        let (selected, tabindex) = if i == 0 {
            ("true", "0")
        } else {
            ("false", "-1")
        };
        html.push_str(&format!(
            "<button role=\"tab\" aria-selected=\"{selected}\" tabindex=\"{tabindex}\">{}</button>",
            escape_text(&tab_label(engine, info, code))
        ));
    }
    html.push_str("</div>");

    html.push_str("<div class=\"kz-group-panels\">");
    for (i, (info, code)) in blocks.iter().enumerate() {
        let rendered = engine.render_with_meta(code, info)?;
        if i == 0 {
            html.push_str(&format!("<div role=\"tabpanel\">{rendered}</div>"));
        } else {
            html.push_str(&format!("<div role=\"tabpanel\" hidden>{rendered}</div>"));
        }
    }
    html.push_str("</div>");

    html.push_str("</div>");
    Ok(html)
}

fn tab_label(engine: &Kazari, info: &str, code: &str) -> String {
    let parsed = meta::parse(info);
    if !parsed.block_options.title.is_empty() {
        return parsed.block_options.title;
    }
    let lang = parsed.block_options.lang;
    if let Some(frame::FileName { title, .. }) = frame::extract_file_name(code, &lang) {
        return title;
    }
    let mut chars = lang.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => engine.ui_strings().code_group_fallback.clone(),
    }
}
