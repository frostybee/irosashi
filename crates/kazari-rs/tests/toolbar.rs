//! The title bar, toolbar button, file icon and expand button settings.

#![cfg(feature = "irosashi")]

use std::collections::HashMap;

use kazari_rs::{
    CollapsibleConfig, Frame, Kazari, KazariBuilder, Options, TitleBarMode, ToolbarButtonsMode,
};

fn builder() -> KazariBuilder {
    Kazari::builder(irosashi::Highlighter::new().unwrap()).minify(false)
}

fn render(builder: KazariBuilder, code: &str, meta: &str) -> String {
    builder
        .build()
        .unwrap()
        .render_with_meta(code, meta)
        .unwrap()
}

#[test]
fn title_bar_modes() {
    use TitleBarMode::{Always, Auto, Never};
    for (mode, meta, bar) in [
        (Always, "go", true),
        (Auto, "go", false),
        (Auto, "go title=\"main.go\"", true),
        (Auto, "go frame=terminal", true),
        (Never, "go title=\"main.go\"", false),
        (Never, "go frame=terminal", false),
        (Auto, "go titleBar=always", true),
        (Always, "go title=\"main.go\" titleBar=never", false),
        (Never, "go titleBar=sometimes", false),
    ] {
        let html = render(builder().title_bar(mode), "x", meta);
        assert_eq!(!html.contains("kz-no-bar"), bar, "{mode:?} {meta}: {html}");
        if meta.contains("title=") {
            assert!(
                html.contains("<span class=\"kz-title\">main.go</span>"),
                "{html}"
            );
        }
        if meta.contains("terminal") {
            assert!(html.contains("kz-terminal-dots"), "{html}");
        }
    }

    let options = Options {
        lang: "go".to_owned(),
        title_bar: Some(Always),
        ..Default::default()
    };
    let html = builder().build().unwrap().render("x", &options).unwrap();
    assert!(!html.contains("kz-no-bar"), "{html}");
}

#[test]
fn no_frame_keeps_the_label_title_and_buttons() {
    use TitleBarMode::{Always, Auto, Never};
    for mode in [Always, Auto, Never] {
        let html = render(
            builder().title_bar(mode),
            "x",
            "bash title=\"a.sh\" frame=none",
        );
        for want in [
            "<figure class=\"frame has-title kz-no-bar kz-no-frame\" data-lang=\"bash\">",
            "class=\"kz-lang\"",
            "<span class=\"kz-title\">a.sh</span>",
            "kz-wrap-btn",
            "kz-fs-btn",
            "kz-copy-btn",
        ] {
            assert!(html.contains(want), "{mode:?} {want}: {html}");
        }
        assert!(!html.contains("kz-terminal"), "{mode:?}: {html}");
    }

    let html = render(builder(), "// main.go\nx", "go frame=none");
    assert!(
        html.contains("<span class=\"kz-title\">main.go</span>"),
        "{html}"
    );
    let html = render(builder(), "x", "frame=none");
    assert!(html.contains("kz-toolbar-float"), "{html}");
    let html = render(builder().title_bar(Never), "x", "go");
    assert!(!html.contains("kz-no-frame"), "{html}");

    let collapsible = builder().collapsible(CollapsibleConfig::default());
    let html = render(collapsible, &"x\n".repeat(30), "go frame=none");
    assert!(html.contains("kz-collapse-toggle"), "{html}");
}

#[test]
fn copy_only_leaves_one_button() {
    let code = format!("{}---output---\ndone", "x\n".repeat(30));
    for mode in [ToolbarButtonsMode::Hover, ToolbarButtonsMode::Always] {
        for frame in ["code", "terminal", "none"] {
            for title in ["", " title=\"main.go\""] {
                let b = builder()
                    .toolbar_buttons(mode)
                    .line_numbers_button(true)
                    .theme_toggle(true)
                    .file_icons(true)
                    .output_panel(true)
                    .collapsible(CollapsibleConfig::default());
                let meta = format!("go frame={frame}{title} copyOnly showLineNumbers withOutput");
                let html = render(b, &code, &meta);
                for unwanted in [
                    "kz-lang",
                    "kz-toolbar-more",
                    "kz-wrap-btn",
                    "kz-fs-btn",
                    "kz-font-controls",
                    "kz-ln-btn",
                    "kz-theme-toggle-btn",
                    "kz-collapse-toggle",
                ] {
                    assert!(
                        !html.contains(unwanted),
                        "{mode:?} {meta} {unwanted}: {html}"
                    );
                }
                for want in [
                    "kz-copy-btn",
                    "data-lang=\"go\"",
                    "kz-collapse-bar",
                    "kz-output",
                    "kz-ln",
                ] {
                    assert!(html.contains(want), "{mode:?} {meta} {want}: {html}");
                }
                let terminal = frame == "terminal";
                let titled = !title.is_empty();
                assert_eq!(
                    html.contains("<span class=\"kz-title\">main.go</span>"),
                    titled
                );
                assert_eq!(html.contains("kz-file-icon"), titled && !terminal);
                assert_eq!(html.contains("kz-terminal-dots"), terminal);
                assert_eq!(html.contains("kz-toolbar-float"), !titled && !terminal);
            }
        }
    }
}

#[test]
fn copy_only_with_other_settings() {
    let html = render(
        builder().title_bar(TitleBarMode::Always),
        "x",
        "go copyOnly",
    );
    assert!(!html.contains("kz-no-bar"), "{html}");
    assert!(
        html.contains("<div class=\"kz-toolbar\"><div class=\"kz-toolbar-left\"></div><div class=\"kz-toolbar-right\"><button class=\"kz-copy-btn\""),
        "{html}"
    );

    for frame in ["code", "terminal", "none"] {
        let meta = format!("go frame={frame} copyOnly");
        let html = render(builder().copy_button(false), "x", &meta);
        for unwanted in ["<button", "kz-terminal-actions", "kz-toolbar-more"] {
            assert!(!html.contains(unwanted), "{meta} {unwanted}: {html}");
        }
    }

    let options = Options {
        lang: "go".to_owned(),
        frame: Some(Frame::None),
        copy_only: true,
        ..Default::default()
    };
    assert_eq!(
        builder().build().unwrap().render("x", &options).unwrap(),
        render(builder(), "x", "go frame=none copyOnly")
    );
    let html = render(builder(), "x", "go copyOnly=false");
    assert!(
        html.contains("kz-lang") && html.contains("kz-wrap-btn"),
        "{html}"
    );
}

#[test]
fn buttons_float_without_a_label_row() {
    let float = |b: KazariBuilder, meta| render(b, "x", meta).contains("kz-toolbar-float");
    assert!(float(builder(), ""));
    assert!(float(builder().language_badge(false), "go"));
    assert!(!float(builder(), "go"));
    assert!(!float(builder(), "title=\"a.go\" titleBar=never"));
    assert!(!float(builder().title_bar(TitleBarMode::Always), ""));
}

#[test]
fn hover_mode_puts_copy_last() {
    let collapsible = || builder().collapsible(CollapsibleConfig::default());
    let code = "x\n".repeat(30);
    for meta in ["go frame=code", "go frame=terminal"] {
        let html = render(collapsible(), &code, meta);
        assert!(html.contains(" kz-hover-buttons "), "{html}");
        let more = &html[html.find("<div class=\"kz-toolbar-more\">").unwrap()..];
        let at = |class: &str| more.find(class).unwrap_or(usize::MAX);
        let copy = at("</div><button class=\"kz-copy-btn\"");
        assert!(
            at("kz-wrap-btn") < at("kz-fs-btn") && at("kz-fs-btn") < copy && copy != usize::MAX,
            "{html}"
        );
        if meta.contains("code") {
            assert!(at("kz-collapse-toggle") < copy, "{html}");
        }
    }
    let copy_only = builder().wrap_button(false).fullscreen_button(false);
    let html = render(copy_only, "x", "go");
    assert!(!html.contains("kz-toolbar-more"), "{html}");
    assert!(html.contains("kz-copy-btn"), "{html}");
}

#[test]
fn earlier_look_from_the_config_file() {
    let yaml = "titleBar: always\ntoolbarButtons: always\n";
    let from_builder = builder()
        .title_bar(TitleBarMode::Always)
        .toolbar_buttons(ToolbarButtonsMode::Always);
    for b in [from_builder, builder().config_file(yaml).unwrap()] {
        let kz = b.build().unwrap();
        for (frame, container) in [
            (Frame::Code, "kz-toolbar-right"),
            (Frame::Terminal, "kz-terminal-actions"),
        ] {
            let options = Options {
                lang: "go".to_owned(),
                frame: Some(frame),
                ..Default::default()
            };
            let html = kz.render("x", &options).unwrap();
            for unwanted in [
                "kz-no-bar",
                "kz-toolbar-float",
                "kz-hover-buttons",
                "kz-toolbar-more",
            ] {
                assert!(!html.contains(unwanted), "{unwanted}: {html}");
            }
            let first = format!("<div class=\"{container}\"><button class=\"kz-copy-btn\"");
            assert!(html.contains(&first), "{html}");
        }
    }
}

#[test]
fn unknown_config_values_are_errors() {
    for yaml in ["titleBar: sometimes", "toolbarButtons: never"] {
        assert!(builder().config_file(yaml).is_err(), "{yaml}");
    }
}

#[test]
fn line_numbers_button_needs_line_numbers() {
    for (enabled, meta, button) in [
        (true, "go showLineNumbers", true),
        (true, "go showLineNumbers frame=terminal", true),
        (false, "go showLineNumbers", false),
        (false, "go showLineNumbers frame=terminal", false),
        (true, "go", false),
        (true, "go frame=terminal", false),
        (true, "go showLineNumbers frame=none", true),
    ] {
        let html = render(builder().line_numbers_button(enabled), "x", meta);
        assert_eq!(
            html.contains("kz-ln-btn"),
            button,
            "{enabled} {meta}: {html}"
        );
        assert!(!html.contains("kz-hide-ln"), "{html}");
    }
    let from_file = builder().config_file("lineNumbersButton: true").unwrap();
    assert!(render(from_file, "x", "go showLineNumbers").contains("kz-ln-btn"));
}

#[test]
fn line_numbers_button_markup_and_place() {
    for mode in [ToolbarButtonsMode::Hover, ToolbarButtonsMode::Always] {
        let strings = HashMap::from([("lineNumbers.show".to_owned(), "Show \"all\"".to_owned())]);
        let b = builder()
            .line_numbers_button(true)
            .toolbar_buttons(mode)
            .ui_strings(strings);
        let html = render(b, "x", "go showLineNumbers");
        assert!(
            html.contains("</button><button class=\"kz-ln-btn\" aria-label=\"Hide line numbers\" data-tooltip=\"Hide line numbers\" data-hide=\"Hide line numbers\" data-show=\"Show &quot;all&quot;\"><svg class=\"kz-ln-icon\""),
            "{html}"
        );
        assert!(html.find("kz-wrap-btn") < html.find("kz-ln-btn"));
        assert!(html.find("kz-ln-btn") < html.find("kz-fs-btn"));
    }
}

#[test]
fn line_numbers_button_alone_in_a_terminal() {
    let b = || {
        builder()
            .copy_button(false)
            .wrap_button(false)
            .fullscreen_button(false)
            .line_numbers_button(true)
    };
    let html = render(b(), "x", "bash frame=terminal showLineNumbers");
    assert!(
        html.contains("<div class=\"kz-terminal-actions\"><div class=\"kz-toolbar-more\"><button class=\"kz-ln-btn\""),
        "{html}"
    );
    let html = render(b(), "x", "bash frame=terminal");
    assert!(!html.contains("kz-terminal-actions"), "{html}");
}

#[test]
fn file_icons_are_off_unless_asked() {
    let resolver = |_: &str| "<i class=\"kz-file-icon\">x</i>".to_owned();
    let off = "fileIcons: false";
    for (name, b, icons) in [
        ("default", builder(), false),
        ("on", builder().file_icons(true), true),
        ("resolver", builder().file_icon_resolver(resolver), true),
        (
            "resolver then off",
            builder().file_icon_resolver(resolver).file_icons(false),
            false,
        ),
        (
            "off then resolver",
            builder().file_icons(false).file_icon_resolver(resolver),
            false,
        ),
        (
            "off in the file then resolver",
            builder()
                .config_file(off)
                .unwrap()
                .file_icon_resolver(resolver),
            false,
        ),
        (
            "resolver then off in the file",
            builder()
                .file_icon_resolver(resolver)
                .config_file(off)
                .unwrap(),
            false,
        ),
    ] {
        let kz = b.build().unwrap();
        let html = kz.render_with_meta("x", "go title=\"main.go\"").unwrap();
        assert_eq!(html.contains("kz-file-icon"), icons, "{name}: {html}");
        assert_eq!(kz.css().contains("--kz-file-icon-size"), icons, "{name}");
    }
}

/// The count has to match the lines that are really hidden, also with several preview
/// segments and lines that sit in a collapse range.
#[test]
fn expand_buttons_count_the_hidden_lines() {
    let kz = builder()
        .collapsible(CollapsibleConfig {
            line_threshold: 10,
            preview_lines: 4,
            ..Default::default()
        })
        .build()
        .unwrap();
    let code = "x\n".repeat(30);
    for meta in [
        "go",
        "go {15}",
        "go collapse={20-24}",
        "go {15} collapse={3-6}",
        "go {15} startLineNumber=100",
        "go collapse={4-29}",
    ] {
        let html = kz.render_with_meta(&code, meta).unwrap();
        let hidden = html.matches("class=\"kz-line kz-hidden").count();
        let text = match hidden {
            1 => "Show 1 more line".to_owned(),
            n => format!("Show {n} more lines"),
        };
        let attr = format!("data-expand=\"{text}");
        assert_eq!(html.matches(&attr).count(), 2, "{meta}, {hidden}: {html}");
    }
}

#[test]
fn custom_expand_text_has_no_count() {
    let kz = builder()
        .collapsible(CollapsibleConfig {
            expand_button_text: "Show more".to_owned(),
            ..Default::default()
        })
        .build()
        .unwrap();
    let html = kz.render_with_meta(&"x\n".repeat(30), "go").unwrap();
    assert_eq!(
        html.matches("data-expand=\"Show more\"").count(),
        2,
        "{html}"
    );
}
