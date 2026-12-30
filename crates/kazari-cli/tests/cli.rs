use std::io::Write;
use std::process::{Command, Stdio};

struct Output {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str], stdin: Option<&str>) -> Output {
    run_in(None, args, stdin)
}

/// `run` from the working directory `dir`, for what the binary discovers there.
fn run_in(dir: Option<&std::path::Path>, args: &[&str], stdin: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kazari"));
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let mut child = command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let sent = child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.unwrap_or("").as_bytes());
    // A command that rejects its flags exits without reading stdin.
    if let Err(e) = sent {
        assert_eq!(e.kind(), std::io::ErrorKind::BrokenPipe, "{e}");
    }
    let out = child.wait_with_output().unwrap();
    Output {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

const PLAIN_PAGE: &str = "<html><head><title>x</title></head><body>\n<pre><code class=\"language-go\">package main</code></pre>\n</body></html>";

fn site(pages: &[(&str, &str)]) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    for (rel, content) in pages {
        let path = tmp.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    tmp
}

#[test]
fn version_and_lists() {
    let v = run(&["version"], None);
    assert_eq!(v.code, 0);
    assert_eq!(
        v.stdout.trim(),
        format!("kazari {}", env!("CARGO_PKG_VERSION"))
    );

    let t = run(&["themes"], None);
    assert_eq!(t.code, 0);
    let themes: Vec<&str> = t.stdout.lines().collect();
    assert!(themes.contains(&"github-dark") && themes.contains(&"github-light"));
    assert!(themes.windows(2).all(|w| w[0] < w[1]), "themes are sorted");

    let l = run(&["languages"], None);
    assert_eq!(l.code, 0);
    assert!(l.stdout.lines().any(|x| x == "rust"));
}

#[test]
fn engine_flag_selects_syntect() {
    let t = run(&["themes", "--engine", "syntect"], None);
    assert_eq!(t.code, 0, "{}", t.stderr);
    let themes: Vec<&str> = t.stdout.lines().collect();
    assert!(themes.contains(&"InspiredGitHub"), "{}", t.stdout);
    assert!(!themes.contains(&"github-dark"));

    let l = run(&["languages", "--engine", "syntect"], None);
    assert_eq!(l.code, 0);
    assert!(l.stdout.lines().any(|x| x == "Rust"), "{}", l.stdout);

    let o = run(
        &["render", "-", "--lang", "rust", "--engine", "syntect"],
        Some("fn main() {}\n"),
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.starts_with("<div class=\"kazari-block"));
    assert!(o.stdout.contains("data-lang=\"rust\""));

    let tmp = site(&[("main.rs", "fn main() {}\n")]);
    let file = tmp.path().join("main.rs");
    let o = run(
        &["render", file.to_str().unwrap(), "--engine", "syntect"],
        None,
    );
    assert!(
        o.stdout.contains("data-lang=\"rs\""),
        "language detected from the file name: {}",
        o.stdout
    );

    let o = run(&["render", "-", "--engine", "chroma"], Some("x"));
    assert_eq!(o.code, 2);
    assert!(
        o.stderr.contains("irosashi") && o.stderr.contains("syntect"),
        "{}",
        o.stderr
    );
}

#[test]
fn engine_from_config_file_and_flag_precedence() {
    let tmp = site(&[
        ("index.html", PLAIN_PAGE),
        (
            "kazari.config.yaml",
            "engine: syntect\nthemes:\n  light: not-a-theme\n",
        ),
    ]);
    let o = run(&["process", tmp.path().to_str().unwrap(), "--check"], None);
    assert_eq!(o.code, 1, "syntect accepts any theme name: {}", o.stderr);

    let o = run(
        &[
            "process",
            tmp.path().to_str().unwrap(),
            "--check",
            "--engine",
            "irosashi",
        ],
        None,
    );
    assert_eq!(o.code, 2, "the flag wins and Irosashi rejects the name");
    assert!(o.stderr.contains("not-a-theme"), "{}", o.stderr);
}

#[test]
fn usage_errors_exit_2() {
    let o = run(&[], None);
    assert_eq!(o.code, 2);
    assert!(o.stderr.contains("Usage"), "{}", o.stderr);
    let o = run(&["frobnicate"], None);
    assert_eq!(o.code, 2);
    let o = run(&["process", "a", "b"], None);
    assert_eq!(o.code, 2);
    assert!(o.stderr.contains("unexpected argument"), "{}", o.stderr);
}

#[test]
fn process_unknown_theme_suggests_a_name() {
    let tmp = site(&[("index.html", PLAIN_PAGE)]);
    let o = run(
        &[
            "process",
            tmp.path().to_str().unwrap(),
            "--theme-dark",
            "github-drak",
        ],
        None,
    );
    assert_eq!(o.code, 2);
    assert!(
        o.stderr.contains("did you mean \"github-dark\"?"),
        "{}",
        o.stderr
    );
    assert_eq!(
        std::fs::read_to_string(tmp.path().join("index.html")).unwrap(),
        PLAIN_PAGE
    );
}

#[test]
fn process_missing_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let o = run(
        &["process", tmp.path().join("nope").to_str().unwrap()],
        None,
    );
    assert_eq!(o.code, 2);
    assert!(o.stderr.contains("is not a directory"), "{}", o.stderr);
}

#[test]
fn process_check_then_run_then_check() {
    let tmp = site(&[("index.html", PLAIN_PAGE), ("docs/page.html", PLAIN_PAGE)]);
    let dir = tmp.path().to_str().unwrap();

    let o = run(&["process", "--check", dir], None);
    assert_eq!(o.code, 1, "{}", o.stderr);
    assert!(o.stdout.contains("kazari.css"));
    assert!(o.stdout.contains("index.html"));
    assert!(
        o.stdout
            .trim_end()
            .ends_with("2 files, 2 blocks upgraded, 0 skipped, 0 suppressed, 4 changed"),
        "{}",
        o.stdout
    );
    assert_eq!(
        std::fs::read_to_string(tmp.path().join("index.html")).unwrap(),
        PLAIN_PAGE
    );
    assert!(!tmp.path().join("kazari.css").exists());

    let o = run(&["process", dir, "--verbose"], None);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(
        o.stdout
            .trim_end()
            .ends_with("2 files, 2 blocks upgraded, 0 skipped, 0 suppressed, 4 changed"),
        "{}",
        o.stdout
    );
    let page = std::fs::read_to_string(tmp.path().join("docs/page.html")).unwrap();
    assert!(page.contains("kazari-block"));
    assert!(page.contains("href=\"../kazari.css?v="), "{page}");
    assert!(tmp.path().join("kazari.js").is_file());

    let o = run(&["--check", "process", dir], None);
    assert_eq!(o.code, 2, "flags before the subcommand are a usage error");
    let o = run(&["process", "--check", dir], None);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(
        o.stdout
            .trim_end()
            .ends_with("2 files, 0 blocks upgraded, 0 skipped, 2 suppressed, 0 changed"),
        "{}",
        o.stdout
    );
}

#[test]
fn process_reads_config_from_the_target_dir() {
    let tmp = site(&[
        (
            "index.html",
            "<body><pre><code>no language</code></pre></body>",
        ),
        (
            "kazari.config.yaml",
            "themes:\n  light: nord\nprocess:\n  skipUnlabeled: true\n  hashedAssets: true\n",
        ),
    ]);
    let o = run(&["process", tmp.path().to_str().unwrap()], None);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(
        o.stdout.contains("1 files, 0 blocks upgraded, 1 skipped"),
        "{}",
        o.stdout
    );
    let hashed = std::fs::read_dir(tmp.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with("kazari-"))
        .count();
    assert_eq!(hashed, 2, "hashed asset files");

    let bad = tmp.path().join("broken.yaml");
    std::fs::write(&bad, "themes: [").unwrap();
    let o = run(
        &[
            "process",
            tmp.path().to_str().unwrap(),
            "--config",
            bad.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(o.code, 2);
    assert!(o.stderr.starts_with("kazari: config "), "{}", o.stderr);
}

#[test]
fn a_reader_that_stops_early_is_not_an_error() {
    let tmp = site(&[("index.html", PLAIN_PAGE), ("main.rs", "fn main() {}\n")]);
    let source = tmp.path().join("main.rs");
    let (dir, source) = (tmp.path().to_str().unwrap(), source.to_str().unwrap());
    for (args, code) in [
        (vec!["version"], 0),
        (vec!["css"], 0),
        (vec!["js"], 0),
        (vec!["themes"], 0),
        (vec!["languages"], 0),
        (vec!["render", source], 0),
        (vec!["render", source, "--page"], 0),
        (vec!["markdown", source], 0),
        (vec!["typst", source], 0),
        (vec!["process", "--check", dir], 1),
        (vec!["process", dir], 0),
    ] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_kazari"))
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stdout.take());
        let out = child.wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(code), "{args:?}: {stderr}");
        assert!(stderr.is_empty(), "{args:?}: {stderr}");
    }
}

#[test]
fn render_from_stdin_and_file() {
    let o = run(&["render", "-", "--lang", "rust"], Some("fn main() {}\n"));
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(
        o.stdout.starts_with("<div class=\"kazari-block"),
        "{}",
        o.stdout
    );
    assert!(o.stdout.contains("data-lang=\"rust\""));
    assert!(!o.stdout.contains("<!DOCTYPE"));

    let tmp = site(&[("main.rs", "fn main() {}\n")]);
    let file = tmp.path().join("main.rs");
    let o = run(
        &[
            "render",
            file.to_str().unwrap(),
            "--page",
            "--meta",
            "rust showLineNumbers {1}",
        ],
        None,
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.starts_with("<!DOCTYPE html>"));
    assert!(o.stdout.contains("<title>main.rs</title>"));
    assert!(o.stdout.contains("kz-mark"), "{}", o.stdout);
    assert!(o.stdout.contains("<style>") && o.stdout.contains("<script>"));

    let o = run(&["render", file.to_str().unwrap()], None);
    assert!(
        o.stdout.contains("data-lang=\"rust\""),
        "language detected from the file name"
    );
}

#[test]
fn min_contrast_flag() {
    let code = "// a comment\nlet x = 1;\n";
    let base = ["render", "-", "--lang", "javascript"];
    let plain = run(&base, Some(code));
    assert_eq!(plain.code, 0, "{}", plain.stderr);

    let mut args = base.to_vec();
    args.extend(["--min-contrast", "12"]);
    let corrected = run(&args, Some(code));
    assert_eq!(corrected.code, 0, "{}", corrected.stderr);
    assert_ne!(plain.stdout, corrected.stdout, "token colours are adjusted");

    let mut args = base.to_vec();
    args.extend(["--min-contrast", "5.5"]);
    assert_eq!(run(&args, Some(code)).stdout, plain.stdout, "the default");

    let mut args = base.to_vec();
    args.extend(["--min-contrast", "0"]);
    let off = run(&args, Some(code)).stdout;
    assert_ne!(off, plain.stdout);
    assert!(
        off.contains("--sl:#6a737d"),
        "the theme's own comment colour"
    );

    let mut args = base.to_vec();
    args.extend(["--min-contrast", "22"]);
    let o = run(&args, Some(code));
    assert_eq!(o.code, 2, "{}", o.stderr);
    assert!(o.stderr.contains("between 0 and 21"), "{}", o.stderr);

    let mut args = base.to_vec();
    args.extend(["--min-contrast", "abc"]);
    assert_eq!(run(&args, Some(code)).code, 2);
}

#[test]
fn markdown_disable_flag() {
    let md = "~~gone~~\n\n| a | b |\n|---|---|\n| 1 | 2 |\n";
    let o = run(&["markdown", "-"], Some(md));
    assert!(o.stdout.contains("<del>gone</del>"), "{}", o.stdout);
    assert!(o.stdout.contains("<table>"), "{}", o.stdout);

    let o = run(&["markdown", "-", "--disable", "strikethrough"], Some(md));
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.contains("~~gone~~"), "{}", o.stdout);
    assert!(o.stdout.contains("<table>"), "{}", o.stdout);

    let o = run(&["markdown", "-", "--disable", "gfm"], Some(md));
    assert!(!o.stdout.contains("<del>"), "{}", o.stdout);
    assert!(!o.stdout.contains("<table>"), "{}", o.stdout);

    let group = ":::code-group\n\n```rust\nfn a() {}\n```\n\n:::\n";
    let o = run(&["markdown", "-"], Some(group));
    assert!(o.stdout.contains("role=\"tablist\""), "{}", o.stdout);
    let o = run(&["markdown", "-", "--disable", "code-groups"], Some(group));
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(!o.stdout.contains("role=\"tablist\""), "{}", o.stdout);
    assert!(o.stdout.contains("kazari-block"), "{}", o.stdout);

    let o = run(
        &[
            "markdown",
            "-",
            "--disable",
            "tables,footnotes",
            "--disable",
            "task-lists",
        ],
        Some(md),
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(!o.stdout.contains("<table>"), "{}", o.stdout);
    assert!(o.stdout.contains("<del>"), "{}", o.stdout);

    let o = run(&["markdown", "-", "--disable", "nope"], Some(md));
    assert_eq!(o.code, 2, "{}", o.stderr);
    assert!(o.stderr.contains("heading-attributes"), "{}", o.stderr);
}

#[test]
fn markdown_typst_css_js() {
    let o = run(&["markdown", "-"], Some("# T\n\n```rust\nfn x() {}\n```\n"));
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.starts_with("<h1>T</h1>"), "{}", o.stdout);
    assert!(o.stdout.contains("kazari-block"));

    let o = run(&["typst", "-", "--lang", "rust"], Some("fn x() {}\n"));
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.contains("#let code-block"), "{}", o.stdout);
    assert!(o.stdout.contains("#code-block("));
    let o = run(
        &["typst", "-", "--lang", "rust", "--no-preamble"],
        Some("fn x() {}\n"),
    );
    assert!(
        o.stdout.trim_start().starts_with("#code-block("),
        "{}",
        o.stdout
    );

    let o = run(
        &[
            "typst",
            "-",
            "--no-preamble",
            "--font",
            "Fira Code",
            "--font-size",
            "10pt",
        ],
        Some("x\n"),
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(
        o.stdout.contains("font: \"Fira Code\", size: 10pt)["),
        "{}",
        o.stdout
    );
    let o = run(&["typst", "-", "--font-size", "big"], Some("x\n"));
    assert_ne!(o.code, 0);
    assert!(o.stderr.contains("typst.size"), "{}", o.stderr);

    let o = run(&["typst", "-", "--no-preamble"], Some("x\n"));
    assert!(o.stdout.contains("#code-line[`x`]"), "{}", o.stdout);
    let o = run(
        &["typst", "-", "--no-preamble", "--tokens", "string"],
        Some("x\n"),
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(
        o.stdout.contains("#code-line[#text(\"x\")]"),
        "{}",
        o.stdout
    );
    let o = run(&["typst", "-", "--tokens", "markup"], Some("x\n"));
    assert_ne!(o.code, 0);
    assert!(o.stderr.contains("typst.tokens"), "{}", o.stderr);

    let unknown = ["typst", "-", "--no-preamble", "--lang", "kzdemo"];
    let o = run(&unknown, Some("a \"b\"\n"));
    assert!(o.stdout.contains("#code-line[`a \"b\"`]"), "{}", o.stdout);
    let o = run(
        &[&unknown[..], &["--unknown-languages", "raw"]].concat(),
        Some("a \"b\"\n"),
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(
        o.stdout
            .contains("#code-line[#raw(lang: \"kzdemo\", \"a \\\"b\\\"\")]"),
        "{}",
        o.stdout
    );
    let o = run(
        &["typst", "-", "--lang", "rust", "--unknown-languages", "raw"],
        Some("fn x() {}\n"),
    );
    assert!(!o.stdout.contains("#raw(lang:"), "{}", o.stdout);
    let o = run(&["typst", "-", "--unknown-languages", "yes"], Some("x\n"));
    assert_ne!(o.code, 0);
    assert!(o.stderr.contains("typst.unknownLanguages"), "{}", o.stderr);

    let css = run(&["css"], None);
    assert_eq!(css.code, 0);
    assert!(css.stdout.contains("--kz-"));
    let js = run(&["js"], None);
    assert_eq!(js.code, 0);
    assert!(js.stdout.contains("kz-"));
}

/// A minimal VS Code color theme whose keyword colour appears in no bundled theme.
const JSON_THEME: &str = r##"{
  "name": "Test",
  "type": "light",
  "colors": { "editor.background": "#ffffff", "editor.foreground": "#000000" },
  "tokenColors": [
    { "scope": ["keyword", "storage"], "settings": { "foreground": "#123456" } }
  ]
}"##;

/// The same colours as a TextMate theme, for the syntect backend.
const TM_THEME: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>name</key><string>Test</string>
<key>settings</key><array>
<dict><key>settings</key><dict>
<key>foreground</key><string>#000000</string><key>background</key><string>#FFFFFF</string>
</dict></dict>
<dict><key>scope</key><string>keyword, storage</string><key>settings</key><dict>
<key>foreground</key><string>#123456</string>
</dict></dict>
</array></dict></plist>
"##;

#[test]
fn render_with_a_json_theme_file() {
    let tmp = site(&[("mine.json", JSON_THEME)]);
    let theme = tmp.path().join("mine.json");
    let o = run(
        &[
            "render",
            "-",
            "--lang",
            "javascript",
            "--theme-light",
            theme.to_str().unwrap(),
        ],
        Some("const x = 1;\n"),
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.to_lowercase().contains("#123456"), "{}", o.stdout);
}

#[test]
fn process_resolves_a_config_theme_path_against_the_config_file() {
    let tmp = site(&[
        ("index.html", PLAIN_PAGE),
        ("themes/mine.json", JSON_THEME),
        ("kazari.config.yaml", "themes:\n  light: themes/mine.json\n"),
    ]);
    let o = run(&["process", tmp.path().to_str().unwrap()], None);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let page = std::fs::read_to_string(tmp.path().join("index.html")).unwrap();
    assert!(page.to_lowercase().contains("#123456"), "{page}");
}

#[test]
fn syntect_resolves_a_config_tmtheme_path_against_the_config_file() {
    let tmp = site(&[
        ("index.html", PLAIN_PAGE),
        ("mine.tmTheme", TM_THEME),
        (
            "kazari.config.yaml",
            "engine: syntect\nthemes:\n  light: mine.tmTheme\n",
        ),
    ]);
    let o = run(&["process", tmp.path().to_str().unwrap()], None);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let page = std::fs::read_to_string(tmp.path().join("index.html")).unwrap();
    assert!(page.to_lowercase().contains("#123456"), "{page}");
}

#[test]
fn syntect_highlights_a_language_from_a_config_syntaxes_folder() {
    let syntax = "%YAML 1.2\n---\nname: Kazari Demo\nfile_extensions: [kzdemo]\nscope: source.kzdemo\ncontexts:\n  main:\n    - match: '\\b(fn|say)\\b'\n      scope: keyword.control.kzdemo\n";
    let page = "<html><head><title>x</title></head><body>\n<pre><code class=\"language-kzdemo\">fn main say hi</code></pre>\n</body></html>";
    let spans = |html: &str| html.matches("<span style=").count();

    let without = site(&[
        ("index.html", page),
        ("kazari.config.yaml", "engine: syntect\n"),
    ]);
    let o = run(&["process", without.path().to_str().unwrap()], None);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let plain = std::fs::read_to_string(without.path().join("index.html")).unwrap();

    let with = site(&[
        ("index.html", page),
        ("syn/kzdemo.sublime-syntax", syntax),
        (
            "kazari.config.yaml",
            "engine: syntect\nsyntaxes:\n  - syn\n",
        ),
    ]);
    let o = run(&["process", with.path().to_str().unwrap()], None);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let highlighted = std::fs::read_to_string(with.path().join("index.html")).unwrap();
    assert!(
        spans(&highlighted) > spans(&plain),
        "{highlighted}\n---\n{plain}"
    );

    let wrong_engine = site(&[
        ("index.html", page),
        ("syn/kzdemo.sublime-syntax", syntax),
        ("kazari.config.yaml", "syntaxes:\n  - syn\n"),
    ]);
    let o = run(&["process", wrong_engine.path().to_str().unwrap()], None);
    assert_ne!(o.code, 0);
    assert!(o.stderr.contains("syntect"), "{}", o.stderr);
}

const RUST_PAGE: &str = "<html><head><title>x</title></head><body>\n<pre><code class=\"language-rust\">fn main() {}</code></pre>\n</body></html>";

#[test]
fn custom_theme_names_work_as_page_theme_and_per_block() {
    let config = "customThemes:\n  mine: themes/mine.json\n";

    // The page theme, by name.
    let tmp = site(&[
        ("index.html", RUST_PAGE),
        ("themes/mine.json", JSON_THEME),
        (
            "kazari.config.yaml",
            &format!("{config}themes:\n  light: mine\n"),
        ),
    ]);
    let o = run(&["process", tmp.path().to_str().unwrap()], None);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let page = std::fs::read_to_string(tmp.path().join("index.html")).unwrap();
    assert!(page.to_lowercase().contains("#123456"), "{page}");

    // One block, by name, alone and as the light half of a pair.
    let tmp = site(&[
        ("main.rs", "fn main() {}\n"),
        ("themes/mine.json", JSON_THEME),
        ("kazari.config.yaml", config),
    ]);
    let file = tmp.path().join("main.rs");
    let cfg = tmp.path().join("kazari.config.yaml");
    let render = |meta: &str| {
        run(
            &[
                "render",
                file.to_str().unwrap(),
                "--config",
                cfg.to_str().unwrap(),
                "--meta",
                meta,
            ],
            None,
        )
    };
    let plain = render("rust");
    assert_eq!(plain.code, 0, "{}", plain.stderr);
    assert!(!plain.stdout.to_lowercase().contains("#123456"));
    for meta in ["rust theme=\"mine\"", "rust theme=\"mine,github-dark\""] {
        let o = render(meta);
        assert_eq!(o.code, 0, "{meta}: {}", o.stderr);
        assert!(
            o.stdout.to_lowercase().contains("#123456"),
            "{meta}: {}",
            o.stdout
        );
        assert!(!o.stderr.contains("unknown theme"), "{meta}: {}", o.stderr);
    }
}

#[test]
fn custom_theme_with_the_syntect_engine() {
    let tmp = site(&[
        ("index.html", RUST_PAGE),
        ("mine.tmTheme", TM_THEME),
        (
            "kazari.config.yaml",
            "engine: syntect\ncustomThemes:\n  mine: mine.tmTheme\nthemes:\n  light: mine\n",
        ),
    ]);
    let o = run(&["process", tmp.path().to_str().unwrap()], None);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let page = std::fs::read_to_string(tmp.path().join("index.html")).unwrap();
    assert!(page.to_lowercase().contains("#123456"), "{page}");
}

#[test]
fn list_commands_read_the_config_file() {
    let syntax = "%YAML 1.2\n---\nname: Kazari Demo\nfile_extensions: [kzdemo]\nscope: source.kzdemo\ncontexts:\n  main: []\n";
    let tmp = site(&[
        ("themes/mine.json", JSON_THEME),
        (
            "kazari.config.yaml",
            "customThemes:\n  mine: themes/mine.json\n",
        ),
        (
            "syn/kazari.config.yaml",
            "engine: syntect\nsyntaxes: [.]\ncustomThemes:\n  dusk: dusk.tmTheme\n",
        ),
        ("syn/dusk.tmTheme", TM_THEME),
        ("syn/kzdemo.sublime-syntax", syntax),
    ]);
    let cfg = tmp.path().join("kazari.config.yaml");

    let named = run(&["themes", "--config", cfg.to_str().unwrap()], None);
    assert_eq!(named.code, 0, "{}", named.stderr);
    let names: Vec<&str> = named.stdout.lines().collect();
    assert!(names.contains(&"mine") && names.contains(&"github-dark"));
    assert!(names.windows(2).all(|w| w[0] <= w[1]), "sorted");

    // Discovered in the working directory, as the other commands do.
    let discovered = run_in(Some(tmp.path()), &["themes"], None);
    assert_eq!(discovered.stdout, named.stdout);
    assert!(!run(&["themes"], None).stdout.lines().any(|l| l == "mine"));

    // The config's engine is honoured, and the flag still overrides it.
    let syn = tmp.path().join("syn");
    let themes = run_in(Some(&syn), &["themes"], None);
    assert_eq!(themes.code, 0, "{}", themes.stderr);
    assert!(themes.stdout.lines().any(|l| l == "dusk"));
    assert!(themes.stdout.lines().any(|l| l == "InspiredGitHub"));
    assert!(!themes.stdout.lines().any(|l| l == "github-dark"));
    let languages = run_in(Some(&syn), &["languages"], None);
    assert_eq!(languages.code, 0, "{}", languages.stderr);
    assert!(languages.stdout.lines().any(|l| l == "Kazari Demo"));
    let overridden = run_in(Some(&syn), &["themes", "--engine", "irosashi"], None);
    assert_ne!(overridden.code, 0, "syntaxes and a .tmTheme need syntect");
}

#[test]
fn custom_theme_errors_name_the_config_and_the_theme() {
    let cases: &[(&str, &str, &str)] = &[
        (
            "customThemes:\n  github-dark: mine.json\n",
            "github-dark",
            "already has",
        ),
        ("customThemes:\n  \"a,b\": mine.json\n", "a,b", "comma"),
        (
            "customThemes:\n  mine.json: mine.json\n",
            "mine.json",
            "file path",
        ),
        (
            "customThemes:\n  mine: missing.json\n",
            "mine",
            "missing.json",
        ),
        ("customThemes:\n  mine: mine.tmTheme\n", "mine", "tmTheme"),
        (
            "engine: syntect\ncustomThemes:\n  mine: mine.json\n",
            "mine",
            "JSON",
        ),
        (
            "engine: syntect\ncustomThemes:\n  github-light: mine.tmTheme\n",
            "github-light",
            "already has",
        ),
    ];
    for (config, name, reason) in cases {
        let tmp = site(&[
            ("mine.json", JSON_THEME),
            ("mine.tmTheme", TM_THEME),
            ("kazari.config.yaml", config),
        ]);
        let cfg = tmp.path().join("kazari.config.yaml");
        let o = run(&["themes", "--config", cfg.to_str().unwrap()], None);
        assert_ne!(o.code, 0, "{config}");
        assert!(
            o.stderr.contains("kazari.config.yaml"),
            "{config}: {}",
            o.stderr
        );
        assert!(o.stderr.contains(name), "{config}: {}", o.stderr);
        assert!(o.stderr.contains(reason), "{config}: {}", o.stderr);
    }
}

/// `JSON_THEME` with a comment, a byte order mark and trailing commas, as extension themes
/// are often written.
const JSONC_THEME: &str = "\u{feff}{
  // Test theme
  \"name\": \"Test\",
  \"colors\": { \"editor.background\": \"#ffffff\", \"editor.foreground\": \"#000000\", },
  /* keyword colour */
  \"tokenColors\": [
    { \"scope\": [\"keyword\", \"storage\"], \"settings\": { \"foreground\": \"#123456\" } },
  ],
}";

#[test]
fn render_with_a_commented_json_theme_file() {
    let tmp = site(&[("mine.json", JSONC_THEME)]);
    let theme = tmp.path().join("mine.json");
    let o = run(
        &[
            "render",
            "-",
            "--lang",
            "javascript",
            "--theme-light",
            theme.to_str().unwrap(),
        ],
        Some("const x = 1;\n"),
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.to_lowercase().contains("#123456"), "{}", o.stdout);
}

/// A theme that builds on `JSON_THEME` through `include`: it adds a string colour,
/// overrides the base's `storage` rule with the same selector, and keeps its `keyword`.
const INCLUDING_THEME: &str = r##"{
  "include": "./base/base.json",
  "tokenColors": [
    { "scope": "string", "settings": { "foreground": "#abcdef" } },
    { "scope": "storage", "settings": { "foreground": "#fedcba" } },
  ],
}"##;

#[test]
fn render_with_a_theme_that_includes_a_base() {
    let tmp = site(&[
        ("base/base.json", JSON_THEME),
        ("mine.json", INCLUDING_THEME),
    ]);
    let theme = tmp.path().join("mine.json");
    let o = run(
        &[
            "render",
            "-",
            "--lang",
            "javascript",
            "--theme-light",
            theme.to_str().unwrap(),
            "--min-contrast",
            "0",
        ],
        Some("if (x) { const y = \"s\"; }\n"),
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    let out = o.stdout.to_lowercase();
    let light_color = |word: &str| {
        let end = out.find(&format!("\">{word}</span>")).expect(word);
        let start = out[..end].rfind("--sl:").expect(word) + 5;
        out[start..start + 7].to_owned()
    };
    assert_eq!(light_color("if"), "#123456", "{out}");
    assert_eq!(light_color("const"), "#fedcba", "{out}");
    assert!(out.contains("--sl:#abcdef"), "{out}");
}

#[test]
fn process_resolves_an_include_from_a_config_theme_path() {
    let tmp = site(&[
        ("index.html", PLAIN_PAGE),
        ("themes/base/base.json", JSON_THEME),
        ("themes/mine.json", INCLUDING_THEME),
        ("kazari.config.yaml", "themes:\n  light: themes/mine.json\n"),
    ]);
    let o = run(&["process", tmp.path().to_str().unwrap()], None);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let page = std::fs::read_to_string(tmp.path().join("index.html")).unwrap();
    assert!(page.to_lowercase().contains("#123456"), "{page}");
}

#[test]
fn theme_file_errors_name_the_file() {
    let tmp = site(&[
        ("broken.json", "{ \"tokenColors\": [ }"),
        (
            "include.json",
            r#"{"include": "./base.json", "tokenColors": []}"#,
        ),
        ("pointer.json", r#"{"tokenColors": "./colors.tmTheme"}"#),
        ("mine.json", JSON_THEME),
        ("mine.tmTheme", TM_THEME),
    ]);
    let path = |name: &str| tmp.path().join(name).to_str().unwrap().to_owned();
    let cases = [
        (path("missing.json"), None, "file not found"),
        (path("broken.json"), None, "invalid JSON"),
        (path("include.json"), None, "base.json\": file not found"),
        (path("pointer.json"), None, "\"tokenColors\""),
        (path("mine.json"), Some("syntect"), "VS Code JSON theme"),
        (path("mine.tmTheme"), None, "TextMate .tmTheme"),
        (path("missing.tmTheme"), Some("syntect"), "file not found"),
    ];
    for (theme, engine, expected) in cases {
        let mut args = vec!["render", "-", "--lang", "go", "--theme-light", &theme];
        if let Some(engine) = engine {
            args.extend(["--engine", engine]);
        }
        let o = run(&args, Some("package main\n"));
        assert_eq!(o.code, 2, "{theme}: {}", o.stderr);
        assert!(o.stderr.contains("theme file"), "{theme}: {}", o.stderr);
        assert!(o.stderr.contains(expected), "{theme}: {}", o.stderr);
        assert_eq!(o.stderr.trim().lines().count(), 1, "{}", o.stderr);
    }
}
