use std::path::Path;
use std::process::Command;

use irosashi::{CodeToTypstOptions, Highlighter, HighlighterBuilder};

const RUST: &str = r#"/// Adds one.
fn add_one(x: i32) -> i32 {
    let s = "a \"quoted\" #hash $dollar [bracket]";
	x + 1 // tab-indented
}
"#;

fn highlighter() -> Highlighter {
    HighlighterBuilder::from_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))
        .build()
        .unwrap()
}

#[test]
fn typst_snapshots() {
    let h = highlighter();
    for theme in ["github-dark", "github-light"] {
        let out = h
            .code_to_typst(RUST, &CodeToTypstOptions::new("rust", theme))
            .unwrap();
        insta::assert_snapshot!(format!("rust__{theme}"), out);
    }
}

/// Compiles rendered blocks with the Typst CLI: markup characters, control
/// characters, tabs, non-ASCII text and every font style must reach the compiler as
/// plain text. Needs `typst` on `PATH`; run with `-- --ignored`. Without the CLI the test
/// skips, or fails when `IRO_REQUIRE_TYPST` is set.
#[test]
#[ignore]
fn typst_output_compiles() {
    if Command::new("typst").arg("--version").output().is_err() {
        assert!(
            std::env::var_os("IRO_REQUIRE_TYPST").is_none(),
            "IRO_REQUIRE_TYPST is set but typst is not on PATH"
        );
        println!("typst not found on PATH; skipping");
        return;
    }
    let h = highlighter();
    let samples = [
        ("rust", RUST),
        (
            "markdown",
            "# Title\n\n**bold** *italic* ~~struck~~ `code` [link](x)\n",
        ),
        (
            "text",
            "# $ * _ [ ] < > @ \\ \" ~ ` = - + / // /* \u{1}\u{7f}\n\n    héllo 日本語 🎉\n",
        ),
        ("typst", "#let x = [*a* $b$]\n#x \\ `raw`\n"),
    ];
    let mut document = String::from("#set page(width: 16cm, height: auto, margin: 1cm)\n");
    for theme in ["github-dark", "github-light"] {
        for (lang, code) in samples {
            let mut options = CodeToTypstOptions::new(lang, theme);
            options.typst.size = Some("9pt".to_owned());
            document.push_str(&h.code_to_typst(code, &options).unwrap());
        }
    }
    let mut plain = CodeToTypstOptions::new("rust", "github-light");
    plain.typst.background = false;
    document.push_str(&h.code_to_typst(RUST, &plain).unwrap());

    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let source = dir.join("irosashi-typst-check.typ");
    let output = dir.join("irosashi-typst-check.pdf");
    std::fs::write(&source, document).unwrap();
    let run = Command::new("typst")
        .arg("compile")
        .arg(&source)
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "typst compile failed:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
    println!("compiled {}", output.display());
}
