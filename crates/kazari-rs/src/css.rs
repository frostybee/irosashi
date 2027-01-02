use crate::config::Config;
use crate::minify;
use crate::types::ThemeInfo;

static BASE: &str = include_str!("../assets/css/base.css");
static LINE_NUMBERS: &str = include_str!("../assets/css/line-numbers.css");
static MARKERS: &str = include_str!("../assets/css/markers.css");
static INLINE_MARKERS: &str = include_str!("../assets/css/inline-markers.css");
static FOCUS: &str = include_str!("../assets/css/focus.css");
static FRAME: &str = include_str!("../assets/css/frame.css");
static TOOLBAR: &str = include_str!("../assets/css/toolbar.css");
static NO_BAR: &str = include_str!("../assets/css/no-bar.css");
static TOOLTIP: &str = include_str!("../assets/css/tooltip.css");
static TERMINAL: &str = include_str!("../assets/css/terminal.css");
static TERMINAL_DOTS_COLORED: &str = include_str!("../assets/css/terminal-dots-colored.css");
static TERMINAL_DOTS_MINIMAL: &str = include_str!("../assets/css/terminal-dots-minimal.css");
static COPY: &str = include_str!("../assets/css/copy.css");
static WRAP: &str = include_str!("../assets/css/wrap.css");
static LINE_NUMBERS_BUTTON: &str = include_str!("../assets/css/line-numbers-button.css");
static SCROLLBAR: &str = include_str!("../assets/css/scrollbar.css");
static STYLE_RESET: &str = include_str!("../assets/css/style-reset.css");
static SELECTION: &str = include_str!("../assets/css/selection.css");
static FULLSCREEN: &str = include_str!("../assets/css/fullscreen.css");
static THEME_TOGGLE: &str = include_str!("../assets/css/theme-toggle.css");
static OUTPUT: &str = include_str!("../assets/css/output.css");
static LINKS: &str = include_str!("../assets/css/links.css");
static COLLAPSIBLE: &str = include_str!("../assets/css/collapsible.css");
static FILE_ICONS: &str = include_str!("../assets/css/file-icons.css");
static LANG_ICONS: &str = include_str!("../assets/css/lang-icons.css");
static CODEGROUP: &str = include_str!("../assets/css/codegroup.css");
static FORCED_COLORS: &str = include_str!("../assets/css/forced-colors.css");
static HOVER_BUTTONS: &str = include_str!("../assets/css/hover-buttons.css");

fn write_theme_css(sb: &mut String, cfg: &Config, light: &ThemeInfo, dark: Option<&ThemeInfo>) {
    sb.push_str(&crate::theme_css::generate_vars(cfg, light, dark));
    sb.push_str(&crate::theme_css::token_switching_css(cfg));
    sb.push_str(&crate::theme_css::theme_toggle_css(cfg, light, dark));
}

pub fn generate(cfg: &Config, light: &ThemeInfo, dark: Option<&ThemeInfo>) -> String {
    let mut sb = String::with_capacity(16384);

    write_theme_css(&mut sb, cfg, light, dark);

    sb.push_str(BASE);
    sb.push_str(LINE_NUMBERS);
    sb.push_str(MARKERS);
    sb.push_str(INLINE_MARKERS);
    sb.push_str(FOCUS);

    if cfg.style_reset {
        sb.push_str(STYLE_RESET);
    }
    if cfg.themed_scrollbars {
        sb.push_str(SCROLLBAR);
    }
    if cfg.themed_selection {
        sb.push_str(SELECTION);
    }

    sb.push_str(FRAME);
    sb.push_str(TOOLBAR);
    // Never gated: a meta `titleBar=` can hide the bar of one block on any engine.
    sb.push_str(NO_BAR);
    sb.push_str(TOOLTIP);
    if cfg.shows_file_icons() {
        sb.push_str(FILE_ICONS);
    }
    if cfg.lang_icon_mode != crate::config::LangIconMode::None {
        sb.push_str(LANG_ICONS);
    }
    sb.push_str(TERMINAL);
    sb.push_str(TERMINAL_DOTS_COLORED);
    sb.push_str(TERMINAL_DOTS_MINIMAL);

    if cfg.copy_button {
        sb.push_str(COPY);
    }

    sb.push_str(WRAP);
    if cfg.line_numbers_button {
        sb.push_str(LINE_NUMBERS_BUTTON);
    }
    // Never gated: a meta `collapse={ranges}` renders sections on any engine.
    sb.push_str(COLLAPSIBLE);

    if cfg.fullscreen_button {
        sb.push_str(FULLSCREEN);
    }
    if cfg.theme_toggle && cfg.dark_theme.is_some() {
        sb.push_str(THEME_TOGGLE);
    }
    if cfg.output_panel {
        sb.push_str(OUTPUT);
    }
    if cfg.inline_links {
        sb.push_str(LINKS);
    }
    if cfg.code_groups {
        sb.push_str(CODEGROUP);
    }

    // Never gated: the rules are keyed to a class that only hover engines write, so a
    // page that mixes engines stays styled.
    sb.push_str(HOVER_BUTTONS);
    // Last, so that it wins over the rules above.
    sb.push_str(FORCED_COLORS);

    finalize(sb, cfg)
}

/// Theme variables, token switching and theme toggle rules only, for a secondary
/// engine on a page whose structural rules come from another engine's `generate`.
pub fn generate_theme_only(cfg: &Config, light: &ThemeInfo, dark: Option<&ThemeInfo>) -> String {
    let mut sb = String::with_capacity(4096);
    write_theme_css(&mut sb, cfg, light, dark);
    if cfg.theme_toggle && cfg.dark_theme.is_some() {
        sb.push_str(THEME_TOGGLE);
    }
    finalize(sb, cfg)
}

fn finalize(content: String, cfg: &Config) -> String {
    let content = if cfg.cascade_layer.is_empty() {
        content
    } else {
        format!("@layer {} {{\n{}}}\n", cfg.cascade_layer, content)
    };
    if cfg.minify {
        minify::css(&content)
    } else {
        content
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain() -> Config {
        Config {
            minify: false,
            ..Default::default()
        }
    }

    fn light() -> ThemeInfo {
        ThemeInfo {
            fg: "#333".into(),
            bg: "#fff".into(),
            ..Default::default()
        }
    }

    #[test]
    fn generate_includes_base_and_vars() {
        let css = generate(&plain(), &light(), None);
        assert!(css.contains(":root {"));
        assert!(css.contains("--kz-radius"));
        assert!(css.contains(".kazari-block"));
    }

    #[test]
    fn generate_gates_copy_css() {
        let cfg = Config {
            copy_button: false,
            ..plain()
        };
        let css = generate(&cfg, &light(), None);
        assert!(!css.contains(COPY));
    }

    #[test]
    fn cascade_layer_wraps_everything_by_default() {
        let css = generate(&plain(), &light(), None);
        assert!(
            css.starts_with("@layer kazari {\n:root {"),
            "{}",
            &css[..60]
        );
        assert!(css.ends_with("}\n}\n"), "{}", &css[css.len() - 40..]);
        assert_eq!(css.matches("@layer").count(), 1);
    }

    #[test]
    fn empty_cascade_layer_disables_wrapper() {
        let cfg = Config {
            cascade_layer: String::new(),
            ..plain()
        };
        let css = generate(&cfg, &light(), None);
        assert!(css.starts_with(":root {"));
        assert!(!css.contains("@layer"));
    }

    #[test]
    fn minify_is_on_by_default_and_shrinks_output() {
        let minified = generate(&Config::default(), &light(), None);
        let plain = generate(&plain(), &light(), None);
        assert!(minified.len() < plain.len());
        assert!(minified.starts_with("@layer kazari{:root{--kz-radius:0.5rem;"));
        assert!(!minified.contains("/*"));
        assert!(minified.contains(".kazari-block{"));
    }

    #[test]
    fn theme_only_has_vars_but_no_structure() {
        let css = generate_theme_only(&plain(), &light(), None);
        assert!(css.starts_with("@layer kazari {\n:root {"));
        assert!(css.contains("--kz-editor-bg: #fff;"));
        assert!(css.contains(".kazari-block .kz-line span[style^=\"--\"]"));
        assert!(!css.contains(".kz-toolbar"));
        assert!(!css.contains(".kz-copy-btn"));
        assert!(!css.contains("grid-template"));
        assert!(!css.contains(".kz-theme-toggle-btn"));

        let toggled = Config {
            theme_toggle: true,
            ..plain()
        };
        let dark = ThemeInfo {
            fg: "#eee".into(),
            bg: "#111".into(),
            ..Default::default()
        };
        let css = generate_theme_only(&toggled, &light(), Some(&dark));
        assert!(css.contains("[data-kz-theme=\"dark\"] {"));
        assert!(css.contains(".kz-theme-toggle-btn"));
        assert!(!css.contains(".kz-toolbar {"));
    }

    #[test]
    fn all_static_files_non_empty() {
        assert!(!BASE.is_empty());
        assert!(!LINE_NUMBERS.is_empty());
        assert!(!MARKERS.is_empty());
        assert!(!INLINE_MARKERS.is_empty());
        assert!(!FOCUS.is_empty());
        assert!(!FRAME.is_empty());
        assert!(!TOOLBAR.is_empty());
        assert!(!TOOLTIP.is_empty());
        assert!(!TERMINAL.is_empty());
        assert!(!TERMINAL_DOTS_COLORED.is_empty());
        assert!(!TERMINAL_DOTS_MINIMAL.is_empty());
        assert!(!COPY.is_empty());
        assert!(!WRAP.is_empty());
        assert!(!SCROLLBAR.is_empty());
        assert!(!STYLE_RESET.is_empty());
        assert!(!SELECTION.is_empty());
        assert!(!FULLSCREEN.is_empty());
        assert!(!THEME_TOGGLE.is_empty());
        assert!(!OUTPUT.is_empty());
        assert!(!LINKS.is_empty());
        assert!(!COLLAPSIBLE.is_empty());
        assert!(!FILE_ICONS.is_empty());
        assert!(!LANG_ICONS.is_empty());
        assert!(!CODEGROUP.is_empty());
    }

    #[test]
    fn code_group_css_gated() {
        let off = generate(&plain(), &light(), None);
        assert!(!off.contains(".kz-group-tabs"));
        assert!(!off.contains("--kz-group-tab-bg"));
        let on = generate(
            &Config {
                code_groups: true,
                ..plain()
            },
            &light(),
            None,
        );
        assert!(on.contains(".kz-group"));
        assert!(on.contains("--kz-group-tab-bg: transparent;"));
        assert!(on.contains("--kz-group-tab-active-fg: #24292f;"));
    }

    #[test]
    fn terminal_and_tab_colors_follow_the_block() {
        let cfg = Config {
            code_groups: true,
            ..plain()
        };
        let css = generate(&cfg, &light(), None).replace(' ', "");
        assert!(css.contains("var(--kz-terminal-bg,var(--kz-editor-bg))"));
        assert!(css.contains("var(--kz-group-tab-fg,var(--kz-editor-fg))"));
        for name in [
            "--kz-terminal-bg:",
            "--kz-terminal-titlebar-bg:",
            "--kz-group-tab-fg:",
        ] {
            assert!(
                !css.contains(name),
                "{name} on the page hides a theme= block's color"
            );
        }
    }

    #[test]
    fn rules_for_open_blocks_skip_the_wrapper_of_code_tabs() {
        assert!(COLLAPSIBLE.contains(":not(.kz-collapsed, .kz-group)"));
        assert!(!COLLAPSIBLE.contains(":not(.kz-collapsed) "));
    }

    #[test]
    fn title_bar_and_hover_rules_always_ship() {
        let css = generate(&plain(), &light(), None);
        for want in [
            ".kz-no-bar",
            ".kz-no-frame",
            ".kz-hover-buttons",
            ".kz-toolbar-more",
        ] {
            assert!(css.contains(want), "{want}");
        }
    }

    #[test]
    fn line_numbers_button_css_gated() {
        let css = generate(&plain(), &light(), None);
        assert!(!css.contains(".kz-ln-btn") && !css.contains(".kz-hide-ln"));
        let cfg = Config {
            line_numbers_button: true,
            ..plain()
        };
        let css = generate(&cfg, &light(), None);
        assert!(css.contains(".kazari-block .kz-ln-btn"));
        assert!(css.contains(".kazari-block.kz-hide-ln .kz-gutter"));
    }

    #[test]
    fn line_number_width_survives_a_border_box_reset() {
        // The CSS sits in a cascade layer, so a page's own
        // `* { box-sizing: border-box }` wins over a normal declaration.
        for selector in [
            ".kazari-block .kz-gutter {",
            ".kazari-block .kz-gutter .kz-ln {",
        ] {
            let (_, rest) = LINE_NUMBERS.split_once(selector).unwrap();
            let (rule, _) = rest.split_once('}').unwrap();
            assert!(
                rule.contains("box-sizing: content-box !important;"),
                "{selector} {rule}"
            );
        }
    }

    #[test]
    fn open_section_keeps_its_summary() {
        let (screen, print) = COLLAPSIBLE.split_once("@media print").unwrap();
        assert!(print.contains("details.kz-section[open] > summary"));
        let hidden = regex::Regex::new(r"\[open\] > summary \{\s*display: none").unwrap();
        assert!(!hidden.is_match(screen));
        // display: none would leave the open summary without a name.
        let text = regex::Regex::new(r"details\[open\][^{]*\.text \{([^}]*)\}").unwrap();
        let rule = &text.captures(screen).unwrap()[1];
        assert!(!rule.contains("display"), "{rule}");
        assert!(rule.contains("clip-path: inset(50%)"), "{rule}");
    }

    #[test]
    fn label_badge_and_signs_are_readable() {
        for want in [
            "--cs-label-accent: var(--kz-mark-border);",
            "--cs-label-accent: var(--kz-ins-border);",
            "--cs-label-accent: var(--kz-del-border);",
            "--cs-label-accent: var(--kz-error-border);",
            "--cs-label-accent: var(--kz-warning-border);",
            "background: rgb(from var(--cs-label-accent) r g b / 1);",
            "color: var(--kz-label-fg, oklch(from var(--cs-label-accent)",
            "color: var(--kz-ins-indicator-color, var(--kz-ins-indicator-auto));",
            "color: var(--kz-del-indicator-color, var(--kz-del-indicator-auto));",
        ] {
            assert!(MARKERS.contains(want), "{want}");
        }
    }

    #[test]
    fn code_area_has_a_focus_ring() {
        assert!(BASE.contains(
            ".kazari-block pre:focus-visible {\n  outline: 2px solid var(--kz-focus-ring, currentColor);\n  outline-offset: -2px;"
        ));
    }
}
