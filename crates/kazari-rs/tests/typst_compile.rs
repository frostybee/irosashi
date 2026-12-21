#![cfg(feature = "irosashi")]

use std::path::Path;
use std::process::Command;

use kazari_rs::{InlineMarker, Kazari, KazariBuilder, MarkerType, Options};

fn builder() -> KazariBuilder {
    Kazari::builder(irosashi::Highlighter::new().unwrap())
}

fn inline(marker_type: MarkerType, text: &str) -> InlineMarker {
    InlineMarker {
        marker_type,
        text: text.into(),
        is_regex: false,
    }
}

const INLINE_CODE: &str = "const total = items.map((item) => item.price * 2).reduce(add, 0);";

fn inline_options() -> Options {
    Options {
        lang: "typescript".into(),
        inline_markers: vec![
            inline(MarkerType::Mark, "items.map((item) => item.price * 2)"),
            inline(MarkerType::Ins, "reduce(add, 0)"),
            inline(MarkerType::Del, "const total"),
        ],
        ..Default::default()
    }
}

/// Compiles the preamble and one block per feature with the Typst CLI, to PDF and to PNG.
/// Needs `typst` on `PATH`; run with `-- --ignored`. Without the CLI the test skips, or
/// fails when `IRO_REQUIRE_TYPST` is set.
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

    let light = builder()
        .themes("github-light", Some("github-dark"))
        .notation_comments(true)
        .build()
        .unwrap();
    let dark = builder().themes("github-dark", None).build().unwrap();
    let overrides = builder()
        .themes("github-light", None)
        .typst_font("DejaVu Sans Mono")
        .unwrap()
        .typst_size("10pt")
        .unwrap()
        .typst_marker_color("ins", "#c8f7d0")
        .unwrap()
        .typst_marker_color("mark", "#ffe58f")
        .unwrap()
        .build()
        .unwrap();
    let string_tokens = builder()
        .themes("github-light", None)
        .typst_tokens("string")
        .unwrap()
        .build()
        .unwrap();
    let raw_unknown = builder()
        .themes("github-light", None)
        .typst_unknown_languages("raw")
        .unwrap()
        .build()
        .unwrap();

    let markers = r#"text {1} ins={2} del={3} {"API":4} error={5} warning={6}"#;
    let escaping = "# $ * _ [ ] < > @ \\ \" ~ ` = - + / // /* \u{1}\u{7f}\n\n    héllo 日本語 🎉\n";
    let meta_samples = [
        (
            "package main\n\nfunc main() {\n}",
            "go showLineNumbers startLineNumber=98",
        ),
        ("a\nb\nc\nd\ne\nf", markers),
        (
            "x = 1 // [!code error]\ny = 2 // [!code warning]\nz = 3",
            "javascript",
        ),
        (
            "const a = 1;\nconst b = 2;\nconst c = 3;",
            "typescript focus={2}",
        ),
        ("fn main() {}", r#"rust title="app.rs""#),
        ("// main.go\npackage main", "go"),
        ("# Title\n\n**bold** and *italic* ~~struck~~", "markdown"),
        (
            " func main() {\n-    old()\n+    new()\n }",
            r#"diff lang="go""#,
        ),
        ("a\n\n   \nb", "text showLineNumbers"),
        ("    indented line\nflush line", "text hangingIndent=2"),
        (escaping, "text"),
        ("#let x = [*a* $b$]\n#x \\ `raw`\n", "typst"),
    ];

    let mut document = String::from("#set page(width: 16cm, height: auto, margin: 1cm)\n");
    document.push_str(kazari_rs::typst_preamble());
    document.push('\n');
    let mut push = |block: String| {
        document.push_str(&block);
        document.push('\n');
    };
    for (code, meta) in meta_samples {
        push(light.render_with_meta_typst(code, meta).unwrap());
    }
    push(
        dark.render_with_meta_typst("a\nb\nc\nd\ne\nf", markers)
            .unwrap(),
    );
    for engine in [&light, &dark, &overrides] {
        push(engine.render_typst(INLINE_CODE, &inline_options()).unwrap());
    }
    push(
        overrides
            .render_with_meta_typst("a\nb\nc word", r#"text ins={1} del={2} "word""#)
            .unwrap(),
    );
    push(
        string_tokens
            .render_with_meta_typst("let s = `a ${b}`;\nlet x = 1;", "javascript {2}")
            .unwrap(),
    );
    push(
        string_tokens
            .render_with_meta_typst(escaping, "text")
            .unwrap(),
    );
    push(
        raw_unknown
            .render_with_meta_typst(
                "fn main() {\n    say \"hi\"\n\n}",
                "kzdemo showLineNumbers {1} \"hi\"",
            )
            .unwrap(),
    );

    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let source = dir.join("kazari-typst-check.typ");
    std::fs::write(&source, document).unwrap();
    for (output, extra) in [
        ("kazari-typst-check.pdf", &[][..]),
        ("kazari-typst-check-{p}.png", &["--ppi", "144"][..]),
    ] {
        let output = dir.join(output);
        let run = Command::new("typst")
            .arg("compile")
            .args(extra)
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
}
