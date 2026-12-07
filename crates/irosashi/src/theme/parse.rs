use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;

use crate::Error;
use crate::theme::normalize::default_color;
use crate::theme::{FontStyle, Theme, TokenColor, TokenSettings};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTheme {
    #[serde(default)]
    name: String,
    #[serde(default)]
    display_name: String,
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    colors: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    token_colors: Vec<RawTokenColor>,
}

/// One `tokenColors` entry. Fields are read leniently, as vscode-textmate reads them: a
/// value of the wrong type is ignored instead of failing the theme.
#[derive(Deserialize)]
struct RawTokenColor {
    #[serde(default)]
    scope: Option<serde_json::Value>,
    #[serde(default)]
    settings: Option<serde_json::Value>,
}

impl Theme {
    /// Parses a VS Code color theme. Comments and trailing commas are accepted, as in
    /// VS Code; see [`jsonc_to_json`](crate::jsonc_to_json).
    pub fn parse(json: &[u8]) -> Result<Theme, Error> {
        let json = crate::jsonc_to_json(json);
        let raw: RawTheme =
            serde_json::from_slice(&json).map_err(|err| Error::ThemeParse(err.to_string()))?;
        let colors: BTreeMap<String, String> = raw
            .colors
            .into_iter()
            .filter_map(|(key, value)| match value {
                serde_json::Value::String(color) => Some((key, color)),
                _ => None,
            })
            .collect();

        let mut theme = Theme {
            id: Theme::next_id(),
            name: raw.name,
            display_name: raw.display_name,
            kind: raw.kind,
            colors,
            token_colors: Vec::with_capacity(raw.token_colors.len()),
            rules: Default::default(),
            color_table: Vec::new(),
            color_ids: HashMap::new(),
            default_foreground: super::ColorId(0),
            default_background: super::ColorId(0),
        };

        for entry in raw.token_colors {
            let Some(serde_json::Value::Object(settings)) = entry.settings else {
                continue;
            };
            let color = |key: &str| {
                settings
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .filter(|c| is_hex_color(c))
            };
            let foreground = color("foreground").map(str::to_owned);
            let background = color("background").map(str::to_owned);
            let settings = TokenSettings {
                foreground: foreground.map(|c| theme.intern_color(&c)),
                background: background.map(|c| theme.intern_color(&c)),
                font_style: parse_font_style(
                    settings
                        .get("fontStyle")
                        .and_then(serde_json::Value::as_str),
                ),
            };
            theme.token_colors.push(TokenColor {
                scopes: parse_scopes(entry.scope),
                settings,
            });
        }

        let fg = default_color(theme.colors.get("editor.foreground").map(String::as_str));
        let bg = default_color(theme.colors.get("editor.background").map(String::as_str));
        theme.default_foreground = theme.intern_color(&fg);
        theme.default_background = theme.intern_color(&bg);
        theme.compile_rules()?;
        Ok(theme)
    }
}

/// vscode-textmate's selector list: a string loses its leading and trailing commas and
/// splits on commas, an array is taken element by element without splitting, and anything
/// else is one empty selector, a rule for every token.
fn parse_scopes(scope: Option<serde_json::Value>) -> Vec<String> {
    match scope {
        Some(serde_json::Value::String(s)) => s
            .trim_matches(',')
            .split(',')
            .map(|s| s.trim().to_owned())
            .collect(),
        Some(serde_json::Value::Array(list)) => list
            .iter()
            .filter_map(serde_json::Value::as_str)
            .map(|s| s.trim().to_owned())
            .collect(),
        _ => vec![String::new()],
    }
}

/// `None` when the key is absent; `Some(empty())` for `""` or only unknown words. Words
/// are split on single spaces and matched case-sensitively, as in vscode-textmate.
pub fn parse_font_style(value: Option<&str>) -> Option<FontStyle> {
    let value = value?;
    let mut style = FontStyle::empty();
    for word in value.split(' ') {
        match word {
            "italic" => style |= FontStyle::ITALIC,
            "bold" => style |= FontStyle::BOLD,
            "underline" => style |= FontStyle::UNDERLINE,
            "strikethrough" => style |= FontStyle::STRIKETHROUGH,
            _ => {}
        }
    }
    Some(style)
}

/// vscode-textmate's `isValidHexColor`: `#` and 3, 4, 6 or 8 hex digits, nothing around.
fn is_hex_color(value: &str) -> bool {
    value.strip_prefix('#').is_some_and(|hex| {
        matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme(json: &str) -> Theme {
        Theme::parse(json.as_bytes()).expect("theme parses")
    }

    #[test]
    fn comments_and_trailing_commas_are_accepted() {
        let t = theme(
            "\u{feff}{
                // Generated by a theme editor
                \"name\": \"Mine\",
                \"colors\": { \"editor.foreground\": \"#111111\", /* fg */ },
                \"tokenColors\": [
                    { \"scope\": \"comment\", \"settings\": { \"foreground\": \"#888888\", }, },
                ],
            }",
        );
        assert_eq!(t.name, "Mine");
        assert_eq!(t.colors["editor.foreground"], "#111111");
        assert_eq!(t.token_colors.len(), 1);
    }

    #[test]
    fn font_style_words() {
        assert_eq!(parse_font_style(None), None);
        assert_eq!(parse_font_style(Some("")), Some(FontStyle::empty()));
        assert_eq!(parse_font_style(Some("normal")), Some(FontStyle::empty()));
        assert_eq!(
            parse_font_style(Some("bold italic")),
            Some(FontStyle::BOLD | FontStyle::ITALIC)
        );
        assert_eq!(
            parse_font_style(Some("Bold  italic")),
            Some(FontStyle::ITALIC)
        );
        assert_eq!(
            parse_font_style(Some("underline strikethrough")),
            Some(FontStyle::UNDERLINE | FontStyle::STRIKETHROUGH)
        );
    }

    #[test]
    fn comma_string_splits_but_array_elements_do_not() {
        let t = theme(
            r##"{"tokenColors": [
                {"scope": "keyword, storage.type ", "settings": {"foreground": "#f00"}},
                {"scope": ["comment, string", " entity"], "settings": {"foreground": "#0f0"}}
            ]}"##,
        );
        assert_eq!(t.token_colors[0].scopes, ["keyword", "storage.type"]);
        assert_eq!(t.token_colors[1].scopes, ["comment, string", "entity"]);
    }

    #[test]
    fn scopeless_entries_are_rules_and_defaults_come_from_colors() {
        let t = theme(
            r##"{"colors": {"editor.foreground": "#abcdef", "editor.background": 12},
                "tokenColors": [
                    {"settings": {"foreground": "#111111"}},
                    {"scope": "", "settings": {}},
                    {"scope": "a"},
                    {"scope": 7, "settings": {"foreground": "red", "fontStyle": 1}}
                ]}"##,
        );
        let scopes: Vec<_> = t.token_colors.iter().map(|c| c.scopes.clone()).collect();
        assert_eq!(scopes, [[""], [""], [""]]);
        assert_eq!(t.token_colors[2].settings, TokenSettings::default());
        assert_eq!(t.default_foreground(), "#abcdef");
        assert_eq!(t.default_background(), "#000000");
    }

    #[test]
    fn invalid_default_color_falls_back_to_black() {
        let t = theme(r##"{"colors": {"editor.foreground": "red"}}"##);
        assert_eq!(t.default_foreground(), "#000000");
    }

    #[test]
    fn colors_are_interned_once() {
        let t = theme(
            r##"{"tokenColors": [
                {"scope": "a", "settings": {"foreground": "#111111"}},
                {"scope": "b", "settings": {"foreground": "#111111", "background": "#222222"}}
            ]}"##,
        );
        assert_eq!(
            t.token_colors[0].settings.foreground,
            t.token_colors[1].settings.foreground
        );
        assert_eq!(
            t.color(t.token_colors[1].settings.background.unwrap()),
            "#222222"
        );
    }
}
