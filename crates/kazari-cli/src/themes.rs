use std::path::{Path, PathBuf};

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
                    let bytes = load_vscode_theme(value)?;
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

/// Registers the theme file at `path` under `name`, so the name works wherever a theme
/// name does: the page themes and a block's `theme="..."`. The name must not read as a
/// path or a pair, and must not be a theme the backend already has.
pub fn load_custom_theme(backend: &mut Backend, name: &str, path: &Path) -> Result<(), String> {
    let fail = |reason: &str| format!("custom theme {name:?}: {reason}");
    if name.is_empty() {
        return Err(fail("the name is empty"));
    }
    if name.contains(',') {
        return Err(fail(
            "the name contains a comma, which separates a light and a dark theme",
        ));
    }
    if is_theme_file(name) {
        return Err(fail("the name ends like a theme file path"));
    }
    if backend.knows_theme(name) {
        return Err(fail("the engine already has a theme of that name"));
    }
    let value = path.to_string_lossy();
    match backend {
        Backend::Irosashi(hl) => {
            if value.ends_with(".tmTheme") {
                return Err(fail(
                    "a TextMate .tmTheme; the irosashi engine reads VS Code JSON themes, or \
                     use the syntect engine",
                ));
            }
            let bytes = load_vscode_theme(&value).map_err(|e| fail(&e))?;
            hl.load_theme(name, bytes)
                .map_err(|e| fail(&format!("theme file {value:?}: {e}")))
        }
        Backend::Syntect(hl) => {
            if value.ends_with(".json") {
                return Err(fail(
                    "a VS Code JSON theme; use the irosashi engine, or a .tmTheme file with \
                     the syntect engine",
                ));
            }
            hl.add_theme_file(name, path)
                .map_err(|e| fail(&format!("theme file {value:?}: {e}")))
        }
    }
}

/// The deepest `include` chain accepted. Published themes use one or two levels.
const MAX_INCLUDE_DEPTH: usize = 8;

/// Reads a VS Code theme file and resolves its `include` chain the way VS Code does: the
/// included theme loads first, relative to the including file; the including file's
/// `colors` entries override it and its `tokenColors` are appended after it. A file without
/// `include` is returned as read.
fn load_vscode_theme(value: &str) -> Result<Vec<u8>, String> {
    let fail = |e: String| format!("theme file {value:?}: {e}");
    let path = Path::new(value);
    let bytes = read_file(path).map_err(&fail)?;
    let mut chain = vec![canonical(path).map_err(&fail)?];
    let mut labels = vec![value.to_owned()];
    let doc = parse_theme_doc(&bytes).map_err(&fail)?;
    let included = doc.contains_key("include");
    let doc = resolve_includes(doc, path, &mut chain, &mut labels).map_err(&fail)?;
    if !doc.contains_key("tokenColors") && !doc.contains_key("colors") {
        return Err(fail(
            "not a VS Code color theme: it has neither \"tokenColors\" nor \"colors\"".into(),
        ));
    }
    if !included {
        return Ok(bytes);
    }
    serde_json::to_vec(&serde_json::Value::Object(doc)).map_err(|e| fail(e.to_string()))
}

type Doc = serde_json::Map<String, serde_json::Value>;

/// Replaces the `include` of `doc`, read from `path`, with the merged chain below it.
/// Errors about an included file name that file; `chain` holds the canonical paths of the
/// files being resolved, `labels` the same files as the user would recognise them.
fn resolve_includes(
    mut doc: Doc,
    path: &Path,
    chain: &mut Vec<PathBuf>,
    labels: &mut Vec<String>,
) -> Result<Doc, String> {
    let Some(include) = doc.remove("include") else {
        return Ok(doc);
    };
    let include = include_target(&include)?;
    let base_path = path.parent().unwrap_or(Path::new("")).join(include);
    let label = base_path.to_string_lossy().into_owned();
    let in_file = |e: String| format!("included file {label:?}: {e}");
    let bytes = read_file(&base_path).map_err(in_file)?;
    let key = canonical(&base_path).map_err(in_file)?;
    if chain.contains(&key) {
        labels.push(label);
        return Err(format!(
            "include cycle: {}",
            labels
                .iter()
                .map(|l| format!("{l:?}"))
                .collect::<Vec<_>>()
                .join(" -> ")
        ));
    }
    if chain.len() > MAX_INCLUDE_DEPTH {
        return Err(format!(
            "include chain is deeper than {MAX_INCLUDE_DEPTH} levels at {label:?}"
        ));
    }
    let base = parse_theme_doc(&bytes).map_err(in_file)?;
    chain.push(key);
    labels.push(label);
    let mut base = resolve_includes(base, &base_path, chain, labels)?;
    chain.pop();
    labels.pop();
    merge_theme(&mut base, doc);
    Ok(base)
}

fn include_target(include: &serde_json::Value) -> Result<&str, String> {
    let target = include
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "\"include\" must be the path of a VS Code JSON theme file".to_owned())?;
    if target.ends_with(".json") {
        Ok(target)
    } else if target.to_ascii_lowercase().ends_with(".tmtheme") {
        Err(format!(
            "\"include\" names the TextMate theme {target:?}, which kazari does not read;              include a VS Code JSON theme"
        ))
    } else {
        Err(format!(
            "\"include\" must name a .json theme file, not {target:?}"
        ))
    }
}

/// Applies `over` on top of `base` as VS Code does: string `colors` entries override (other
/// values are ignored, so a `null` does not erase a base colour), `tokenColors` rules are
/// appended so they win ties, and any other key replaces the base's.
fn merge_theme(base: &mut Doc, over: Doc) {
    use serde_json::Value;
    for (key, value) in over {
        match (key.as_str(), value) {
            ("colors", Value::Object(colors)) => {
                let entry = base
                    .entry("colors")
                    .or_insert_with(|| Value::Object(Doc::new()));
                if !entry.is_object() {
                    *entry = Value::Object(Doc::new());
                }
                let target = entry.as_object_mut().expect("colors is an object");
                for (name, color) in colors {
                    if color.is_string() {
                        target.insert(name, color);
                    }
                }
            }
            ("colors", _) => {}
            ("tokenColors", Value::Array(rules)) => match base.get_mut("tokenColors") {
                Some(Value::Array(existing)) => existing.extend(rules),
                _ => {
                    base.insert(key, Value::Array(rules));
                }
            },
            ("tokenColors", _) => {}
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "file not found".to_owned(),
        _ => e.to_string(),
    })
}

fn canonical(path: &Path) -> Result<PathBuf, String> {
    std::fs::canonicalize(path).map_err(|e| e.to_string())
}

/// Parses one theme file, comments and trailing commas allowed, and rejects what Irosashi
/// would read without error but colour wrongly: a `tokenColors` that points at another
/// file is not resolved.
fn parse_theme_doc(bytes: &[u8]) -> Result<Doc, String> {
    let json = irosashi::jsonc_to_json(bytes);
    let doc: serde_json::Value =
        serde_json::from_slice(&json).map_err(|e| format!("invalid JSON ({e})"))?;
    let serde_json::Value::Object(doc) = doc else {
        return Err("not a VS Code color theme".to_owned());
    };
    if doc
        .get("tokenColors")
        .is_some_and(serde_json::Value::is_string)
    {
        return Err(
            "\"tokenColors\" points at another file, which kazari does not resolve; put the              token colours in the theme file"
                .to_owned(),
        );
    }
    Ok(doc)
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
        return Err(format!("{msg} Run \"kazari themes\" to list the themes."));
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

    fn theme_dir(files: &[(&str, &str)]) -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        for (rel, content) in files {
            let path = tmp.path().join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
        tmp
    }

    fn load(dir: &tempfile::TempDir, name: &str) -> Result<serde_json::Value, String> {
        let path = dir.path().join(name);
        let bytes = load_vscode_theme(path.to_str().unwrap())?;
        Ok(serde_json::from_slice(&irosashi::jsonc_to_json(&bytes)).unwrap())
    }

    fn load_err(dir: &tempfile::TempDir, name: &str) -> String {
        let err = load(dir, name).unwrap_err();
        assert!(err.starts_with("theme file "), "{err}");
        assert_eq!(err.lines().count(), 1, "{err}");
        err
    }

    #[test]
    fn single_files_are_checked_and_returned_as_read() {
        let commented = "{ // mine\n \"tokenColors\": [], }";
        let dir = theme_dir(&[
            ("ok.json", commented),
            ("colors.json", r#"{"colors": {}}"#),
            ("broken.json", "{ \"tokenColors\": [ }"),
            ("array.json", "[]"),
            ("empty.json", "{}"),
            ("pointer.json", r#"{"tokenColors": "./colors.tmTheme"}"#),
        ]);
        let path = dir.path().join("ok.json");
        assert_eq!(
            load_vscode_theme(path.to_str().unwrap()).unwrap(),
            commented.as_bytes()
        );
        assert!(load(&dir, "colors.json").is_ok());
        assert!(load_err(&dir, "broken.json").contains("invalid JSON"));
        assert!(load_err(&dir, "array.json").contains("not a VS Code color theme"));
        assert!(load_err(&dir, "empty.json").contains("neither"));
        assert!(load_err(&dir, "pointer.json").contains("\"tokenColors\" points"));
        assert!(load_err(&dir, "missing.json").contains("file not found"));
    }

    #[test]
    fn include_merges_like_vscode() {
        let dir = theme_dir(&[
            (
                "base/base.json",
                r##"{
                    "name": "Base", "type": "dark",
                    "colors": {"editor.background": "#000000", "editor.foreground": "#eeeeee"},
                    "tokenColors": [{"scope": "keyword", "settings": {"foreground": "#111111"}}],
                }"##,
            ),
            (
                "mine.json",
                r##"{
                    // Built on the base theme.
                    "include": "./base/base.json",
                    "name": "Mine",
                    "colors": {"editor.background": "#ffffff", "editor.foreground": null},
                    "tokenColors": [{"scope": "string", "settings": {"foreground": "#222222"}}]
                }"##,
            ),
        ]);
        let theme = load(&dir, "mine.json").unwrap();
        assert_eq!(theme["name"], "Mine");
        assert_eq!(theme["type"], "dark");
        assert_eq!(theme["colors"]["editor.background"], "#ffffff");
        assert_eq!(theme["colors"]["editor.foreground"], "#eeeeee");
        let scopes: Vec<_> = theme["tokenColors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["scope"].as_str().unwrap())
            .collect();
        assert_eq!(scopes, ["keyword", "string"]);
        assert!(theme.get("include").is_none());
    }

    #[test]
    fn nested_includes_resolve_against_each_including_file() {
        let dir = theme_dir(&[
            ("a.json", r#"{"include": "sub/b.json"}"#),
            (
                "sub/b.json",
                r#"{"include": "../c/c.json", "tokenColors": [{"scope": "b"}]}"#,
            ),
            ("c/c.json", r#"{"tokenColors": [{"scope": "c"}]}"#),
        ]);
        let theme = load(&dir, "a.json").unwrap();
        assert_eq!(theme["tokenColors"].as_array().unwrap().len(), 2);
        assert_eq!(theme["tokenColors"][0]["scope"], "c");
    }

    #[test]
    fn include_errors_name_the_included_file() {
        let dir = theme_dir(&[
            ("missing.json", r#"{"include": "nope.json"}"#),
            ("number.json", r#"{"include": 3, "colors": {}}"#),
            ("blank.json", r#"{"include": "", "colors": {}}"#),
            ("tm.json", r#"{"include": "base.tmTheme"}"#),
            ("yaml.json", r#"{"include": "base.yaml"}"#),
            ("to-broken.json", r#"{"include": "broken.json"}"#),
            ("broken.json", "{"),
            ("to-pointer.json", r#"{"include": "pointer.json"}"#),
            ("pointer.json", r#"{"tokenColors": "x.tmTheme"}"#),
            ("to-empty.json", r#"{"include": "empty.json"}"#),
            ("empty.json", r#"{"name": "x"}"#),
        ]);
        let err = load_err(&dir, "missing.json");
        assert!(
            err.contains("included file") && err.contains("nope.json"),
            "{err}"
        );
        assert!(err.ends_with("file not found"), "{err}");
        assert!(load_err(&dir, "number.json").contains("must be the path"));
        assert!(load_err(&dir, "blank.json").contains("must be the path"));
        assert!(load_err(&dir, "tm.json").contains("TextMate theme"));
        assert!(load_err(&dir, "yaml.json").contains("must name a .json"));
        let err = load_err(&dir, "to-broken.json");
        assert!(err.contains("broken.json\": invalid JSON"), "{err}");
        assert!(load_err(&dir, "to-pointer.json").contains("\"tokenColors\" points"));
        assert!(load_err(&dir, "to-empty.json").contains("neither"));
    }

    #[test]
    fn include_cycles_and_depth_are_rejected() {
        let dir = theme_dir(&[
            ("self.json", r#"{"include": "self.json"}"#),
            ("a.json", r#"{"include": "b.json"}"#),
            ("b.json", r#"{"include": "./a.json"}"#),
        ]);
        assert!(load_err(&dir, "self.json").contains("include cycle"));
        let err = load_err(&dir, "a.json");
        assert!(
            err.contains("include cycle") && err.matches("->").count() == 2,
            "{err}"
        );

        let chain = |len: usize| {
            let mut files: Vec<(String, String)> = (0..len)
                .map(|i| {
                    (
                        format!("t{i}.json"),
                        format!(r#"{{"include": "t{}.json"}}"#, i + 1),
                    )
                })
                .collect();
            files.push((format!("t{len}.json"), r#"{"colors": {}}"#.to_owned()));
            let refs: Vec<(&str, &str)> = files
                .iter()
                .map(|(a, b)| (a.as_str(), b.as_str()))
                .collect();
            theme_dir(&refs)
        };
        assert!(load(&chain(MAX_INCLUDE_DEPTH), "t0.json").is_ok());
        let err = load_err(&chain(MAX_INCLUDE_DEPTH + 1), "t0.json");
        assert!(err.contains("deeper than 8"), "{err}");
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
        assert!(err.ends_with("Run \"kazari themes\" to list the themes."));
        let err = validate_theme_names(&names(), "zzz", "github-dark").unwrap_err();
        assert_eq!(
            err,
            "unknown theme \"zzz\" Run \"kazari themes\" to list the themes."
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
