use std::path::Path;

use crate::backend::Backend;

/// A theme value that names a file rather than a bundled theme: a VS Code JSON theme for
/// Irosashi or a TextMate `.tmTheme` for syntect.
pub fn is_theme_file(value: &str) -> bool {
    value.ends_with(".json") || value.ends_with(".tmTheme")
}

/// Joins a relative theme file path onto `base`, the config file's directory for values
/// that come from the config file. Theme names, absolute paths, and values given on the
/// command line (`base` is `None`) are returned unchanged, so those paths stay relative
/// to the working directory.
pub fn resolve_theme_value(value: &str, base: Option<&Path>) -> String {
    let path = Path::new(value);
    match base {
        Some(dir) if is_theme_file(value) && path.is_relative() => {
            dir.join(path).to_string_lossy().into_owned()
        }
        _ => value.to_owned(),
    }
}

/// Loads the theme files among `light` and `dark` into the backend, registered under the
/// path itself so they cannot replace a bundled theme. A file the backend cannot read is
/// an error here, before any rendering.
pub fn load_theme_files(backend: &Backend, light: &str, dark: &str) -> Result<(), String> {
    let values: &[&str] = if light == dark {
        &[light]
    } else {
        &[light, dark]
    };
    for &value in values {
        match backend {
            Backend::Irosashi(hl) => {
                if value.ends_with(".tmTheme") {
                    return Err(format!(
                        "theme file {value:?} is a TextMate .tmTheme; the irosashi engine \
                         reads VS Code JSON themes, or use --engine syntect"
                    ));
                }
                if value.ends_with(".json") {
                    let bytes = read_theme_file(value)?;
                    check_vscode_theme(value, &bytes)?;
                    hl.load_theme(value, bytes)
                        .map_err(|e| format!("theme file {value:?}: {e}"))?;
                }
            }
            Backend::Syntect(_) => {
                if value.ends_with(".json") {
                    return Err(format!(
                        "theme file {value:?} is a VS Code JSON theme; use the irosashi \
                         engine, or a .tmTheme file with --engine syntect"
                    ));
                }
                if value.ends_with(".tmTheme") && !Path::new(value).is_file() {
                    return Err(format!("theme file {value:?}: file not found"));
                }
            }
        }
    }
    Ok(())
}

fn read_theme_file(value: &str) -> Result<Vec<u8>, String> {
    std::fs::read(value).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("theme file {value:?}: file not found"),
        _ => format!("theme file {value:?}: {e}"),
    })
}

/// Rejects files Irosashi would parse without error but colour wrongly: VS Code's
/// `include` and a `tokenColors` that points at another file are not resolved.
fn check_vscode_theme(value: &str, bytes: &[u8]) -> Result<(), String> {
    let doc: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| {
        format!(
            "theme file {value:?}: invalid JSON ({e}); theme files with comments or trailing \
             commas must be converted to plain JSON"
        )
    })?;
    let Some(obj) = doc.as_object() else {
        return Err(format!("theme file {value:?} is not a VS Code color theme"));
    };
    if obj.contains_key("include") {
        return Err(format!(
            "theme file {value:?} uses \"include\", which kazari does not resolve; merge the \
             included theme into one file"
        ));
    }
    if obj
        .get("tokenColors")
        .is_some_and(serde_json::Value::is_string)
    {
        return Err(format!(
            "theme file {value:?} points \"tokenColors\" at another file, which kazari does \
             not resolve; put the token colours in the theme file"
        ));
    }
    if !obj.contains_key("tokenColors") && !obj.contains_key("colors") {
        return Err(format!(
            "theme file {value:?} is not a VS Code color theme: it has neither \
             \"tokenColors\" nor \"colors\""
        ));
    }
    Ok(())
}

/// Checks the resolved theme pair against the bundled set before any engine work happens,
/// so a typo produces a clear message instead of a silently degraded page.
pub fn validate_theme_names(names: &[String], light: &str, dark: &str) -> Result<(), String> {
    for name in [light, dark] {
        if names.iter().any(|n| n == name) {
            continue;
        }
        let mut msg = format!("unknown theme {name:?}");
        if let Some(s) = nearest_name(name, names) {
            msg.push_str(&format!(", did you mean {s:?}?"));
        }
        return Err(format!(
            "{msg} Run \"kazari themes\" to list all bundled themes."
        ));
    }
    Ok(())
}

/// The closest bundled name within an edit distance of two: the typo cases worth
/// suggesting without ever proposing something wild.
pub fn nearest_name<'a>(name: &str, names: &'a [String]) -> Option<&'a str> {
    let mut best = None;
    let mut best_dist = 3;
    for n in names {
        let d = edit_distance(name, n, best_dist);
        if d < best_dist {
            best = Some(n.as_str());
            best_dist = d;
        }
    }
    best
}

fn edit_distance(a: &str, b: &str, bound: usize) -> usize {
    let a = a.as_bytes();
    let b = b.as_bytes();
    if a.len().abs_diff(b.len()) >= bound {
        return bound;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        let mut row_min = cur[0];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            row_min = row_min.min(cur[j]);
        }
        if row_min >= bound {
            return bound;
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_file_values_resolve_against_the_config_directory() {
        let dir = Path::new("site");
        let joined = Path::new("site").join("themes/mine.json");
        assert_eq!(
            resolve_theme_value("themes/mine.json", Some(dir)),
            joined.to_string_lossy()
        );
        let joined = Path::new("site").join("mine.tmTheme");
        assert_eq!(
            resolve_theme_value("mine.tmTheme", Some(dir)),
            joined.to_string_lossy()
        );
        assert_eq!(
            resolve_theme_value("themes/mine.json", None),
            "themes/mine.json"
        );
        assert_eq!(resolve_theme_value("github-dark", Some(dir)), "github-dark");
        let absolute = std::env::temp_dir().join("mine.json");
        let absolute = absolute.to_string_lossy();
        assert_eq!(resolve_theme_value(&absolute, Some(dir)), absolute);
    }

    #[test]
    fn vscode_theme_checks() {
        let check = |json: &str| check_vscode_theme("t.json", json.as_bytes());
        assert!(check(r#"{"tokenColors": []}"#).is_ok());
        assert!(check(r#"{"colors": {}}"#).is_ok());
        assert!(check("{").unwrap_err().contains("invalid JSON"));
        assert!(
            check("[]")
                .unwrap_err()
                .contains("not a VS Code color theme")
        );
        assert!(check("{}").unwrap_err().contains("neither"));
        assert!(
            check(r#"{"include": "./base.json", "tokenColors": []}"#)
                .unwrap_err()
                .contains("include")
        );
        assert!(
            check(r#"{"tokenColors": "./colors.tmTheme"}"#)
                .unwrap_err()
                .contains("points \"tokenColors\"")
        );
    }

    fn names() -> Vec<String> {
        ["github-dark", "github-light", "dracula", "nord"]
            .into_iter()
            .map(String::from)
            .collect()
    }

    #[test]
    fn suggests_close_names_only() {
        assert_eq!(nearest_name("github-drak", &names()), Some("github-dark"));
        assert_eq!(nearest_name("nrod", &names()), Some("nord"));
        assert_eq!(nearest_name("solarized", &names()), None);
        assert_eq!(nearest_name("github-dark", &names()), Some("github-dark"));
    }

    #[test]
    fn validate_reports_first_bad_name() {
        assert!(validate_theme_names(&names(), "github-light", "github-dark").is_ok());
        let err = validate_theme_names(&names(), "github-light", "github-drak").unwrap_err();
        assert!(err.contains("did you mean \"github-dark\"?"), "{err}");
        assert!(err.ends_with("Run \"kazari themes\" to list all bundled themes."));
        let err = validate_theme_names(&names(), "zzz", "github-dark").unwrap_err();
        assert_eq!(
            err,
            "unknown theme \"zzz\" Run \"kazari themes\" to list all bundled themes."
        );
    }

    #[test]
    fn edit_distance_respects_bound() {
        assert_eq!(edit_distance("kitten", "sitting", 10), 3);
        assert_eq!(edit_distance("kitten", "sitting", 3), 3);
        assert_eq!(edit_distance("a", "a", 3), 0);
        assert_eq!(edit_distance("abc", "abcdef", 3), 3);
    }
}
