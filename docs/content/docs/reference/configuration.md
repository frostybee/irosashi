---
title: "Configuration"
description: "Builder methods, YAML config file, and per-block meta string overrides."
sidebar:
  order: 5
---

Kazari has three configuration layers. Each overrides the previous:

1. **Builder methods** set defaults at construction via `Kazari::builder(hl)`.
2. **Config file** (`kazari.config.yaml`) loaded with `.config_file(yaml)`.
3. **Meta string** on each fenced code block (highest priority).

## Builder

```rust
use kazari_rs::{CollapsibleConfig, DarkMode, Kazari};

let hl = irosashi::Highlighter::new()?;
let kz = Kazari::builder(hl)
    .themes("github-light", Some("github-dark"))
    .dark_mode(DarkMode::Selector(".dark".into()))
    .copy_button(true)
    .line_numbers(true)
    .collapsible(CollapsibleConfig {
        line_threshold: 15,
        preview_lines: 5,
        ..Default::default()
    })
    .min_contrast(5.5)
    .minify(true)
    .locale("en-US")
    .build()?;
```

See [KazariBuilder on docs.rs](https://docs.rs/kazari-rs/latest/kazari_rs/struct.KazariBuilder.html) for the full method list.

## Config file

Create `kazari.config.yaml` in the project directory. Keys use camelCase for compatibility with content written for Go Kazari. A config written for the Go library works unchanged.

```rust
let yaml = std::fs::read_to_string("kazari.config.yaml").expect("config file");
let kz = Kazari::builder(hl).config_file(&yaml)?.build()?;
```

Complete example with all recognized keys:

```yaml title="kazari.config.yaml"
themes:
  light: github-light
  dark: github-dark-default
darkMode:
  kind: selector
  selector: '[data-theme="dark"]'
copyButton: true
fullscreenButton: true
wrapButton: true
lineNumbersButton: true
titleBar: auto
toolbarButtons: hover
lineNumbers: true
frameDetection: true
fileNameExtraction: true
languageBadge: true
langIconMode: iconAndText
fileIcons: true
mermaidPassThrough: true
inlineLinks: true
themedScrollbars: true
themedSelection: true
terminalCommentStripping: true
terminalDotStyle: colored
dataLineCount: true
tabWidth: 2
minContrast: 5.5
minify: true
styleReset: true
cascadeLayer: kazari
themeCssRoot: ":root"
locale: en-US
outputPanel: true
outputDefaultCollapsed: false
outputSeparator: "---output---"
notationComments: true
visibleWhitespace: false
defaults:
  wrap: true
  preserveIndent: true
  hangingIndent: 0
  lineNumbers: true
  frame: auto
languageDefaults:
  "bash,sh,zsh,shell":
    frame: terminal
    lineNumbers: false
  "console,powershell":
    frame: terminal
    lineNumbers: false
languageAliases:
  ts: typescript
  js: javascript
  rs: rust
styleOverrides:
  --kz-radius: "0.75rem"
  --kz-font-size: "0.85rem"
collapsible:
  lineThreshold: 15
  previewLines: 5
  defaultCollapsed: true
  style: github
uiStrings:
  copy.label: Copy
  copy.success: Copied!
  collapse.expand.plural: Show {} more lines
  collapse.collapse: Show less
typst:
  font: "JetBrains Mono"
  size: 10pt
  markerColors:
    mark: "#fff8c5"
    ins: "#dafbe1"
    del: "#ffebe9"
```

## Key reference

Each row maps a YAML key to its builder method and the default value from `Config::default()`.

| YAML key | Builder method | Default |
|----------|---------------|---------|
| `engine` | none: read by the `kazari` binary only (`irosashi` or `syntect`); a library caller passes the highlighter to `Kazari::builder` | `irosashi` |
| `syntaxes` | none: read by the `kazari` binary only. A list of folders of `.sublime-syntax` files for the syntect engine, relative to the config file; an error with the `irosashi` engine. A library caller uses `SyntectHighlighter::add_syntax_dir` | none |
| `customThemes` | none: read by the `kazari` binary only. A map of theme name to theme file, relative to the config file ([named custom themes](/docs/styling/themes-and-dark-mode#named-custom-themes)). A library caller registers the theme on the highlighter | none |
| `themes.light` | `.themes("...", ...)`. The `kazari` binary also accepts a path to a VS Code `.json` theme, relative to the config file ([custom themes](/docs/styling/themes-and-dark-mode#custom-themes)) | `"github-light"` |
| `themes.dark` | `.themes(..., Some("..."))`. Accepts a `.json` theme path like `themes.light` | `Some("github-dark")` |
| `darkMode` | `.dark_mode(DarkMode::...)` | `Selector(".dark")` |
| `copyButton` | `.copy_button(bool)` | `true` |
| `wrapButton` | `.wrap_button(bool)` | `true` |
| `lineNumbersButton` | `.line_numbers_button(bool)`. A button that hides and shows the line numbers of a block. See [Line numbers button](#line-numbers-button) | `false` |
| `titleBar` | `.title_bar(TitleBarMode::...)`. See [Title bar and buttons](#title-bar-and-buttons) | `auto` |
| `toolbarButtons` | `.toolbar_buttons(ToolbarButtonsMode::...)`. See [Title bar and buttons](#title-bar-and-buttons) | `hover` |
| `fullscreenButton` | `.fullscreen_button(bool)` | `true` |
| `themeToggle` | `.theme_toggle(bool)` | `false` |
| `outputPanel` | `.output_panel(bool)` | `false` |
| `outputDefaultCollapsed` | `.output_collapsed(bool)` | `false` |
| `outputSeparator` | `.output_separator("...")` | `""` |
| `inlineLinks` | `.inline_links(bool)` | `false` |
| `codeGroups` | `.code_groups(bool)` | `false` (requires the `markdown` or `comrak` feature). `kazari markdown` defaults to `true`. |
| `mermaidPassThrough` | `.mermaid_pass_through(bool)` | `true` |
| `lineNumbers` | `.line_numbers(bool)` | depends on `defaults.lineNumbers` |
| `frameDetection` | `.frame_detection(bool)` | `true` |
| `fileNameExtraction` | `.file_name_extraction(bool)` | `true` |
| `languageBadge` | `.language_badge(bool)` | `true` |
| `fileIcons` | `.file_icons(bool)`. An empty `kz-file-icon` slot before the title, for your stylesheet to fill | `false`, or `true` with `.file_icon_resolver(...)` |
| `langIconMode` | `.lang_icon_mode(LangIconMode::...)` | `None` |
| `minContrast` | `.min_contrast(f64)` | `5.5`. `0` turns it off, along with the adjustment of line numbers and diff signs |
| `minify` | `.minify(bool)` | `true` |
| `tabWidth` | `.tab_width(usize)` | `2` |
| `terminalDotStyle` | `.terminal_dot_style(TerminalDotStyle::...)` | `Colored` |
| `notationComments` | `.notation_comments(bool)` | `false` |
| `visibleWhitespace` | `.visible_whitespace(bool)` | `false` |
| `locale` | `.locale("...")` | `"en-US"` |
| `cascadeLayer` | `.cascade_layer("...")` | `"kazari"` |
| `themeCssRoot` | `.theme_css_root("...")` | `":root"` |
| `styleOverrides` | `.style_overrides(BTreeMap)` | empty |
| `styleReset` | config only | `true` |
| `themedScrollbars` | config only | `true` |
| `themedSelection` | config only | `false` |
| `terminalCommentStripping` | config only | `true` |
| `dataLineCount` | config only | `true` |
| `collapsible` | `.collapsible(CollapsibleConfig { ... })` | `None` (disabled) |
| `uiStrings` | `.ui_strings(HashMap)` | built-in en-US strings |
| `typst.font` | `.typst_font("...")?` | template default, `DejaVu Sans Mono` |
| `typst.size` | `.typst_size("...")?` | template default, `9pt` |
| `typst.markerColors` | `.typst_marker_color("...", "...")?` | template palette |
| `typst.tokens` | `.typst_tokens("...")?` | `raw` |
| `typst.unknownLanguages` | `.typst_unknown_languages("...")?` | `plain` |
| `languageDefaults` | YAML only | empty |
| `languageAliases` | YAML only | empty |
| `defaults` | YAML only | `wrap: false`, `frame: auto` |

## Title bar and buttons

| Key | Value | Effect |
|-----|-------|--------|
| `titleBar` | `auto` (default) | Only blocks with a title and terminal blocks draw the bar |
| | `always` | Every editor and terminal block draws the bar |
| | `never` | No block draws the bar |
| `toolbarButtons` | `hover` (default) | The copy button is always visible. The others appear when the block is hovered or has keyboard focus |
| | `always` | Every button is always visible, with the copy button first |

The language badge, title, terminal dots, and buttons stay when the bar is hidden. Touch screens and fullscreen always show every button. A block overrides `titleBar` with [`titleBar=`](/docs/reference/meta-string-syntax/) in its fence.

For the look of version 0.5.0 and earlier:

```yaml title="kazari.config.yaml"
titleBar: always
toolbarButtons: always
styleOverrides:
  --kz-toolbar-padding: "0.5rem 1rem"
  --kz-terminal-header-padding: "0.75rem 1rem"
```

## Line numbers button

`lineNumbersButton` adds a `#` button to the toolbar of every block that has line numbers. A click hides the numbers of that block, and another click shows them again. The button is off by default.

Turn it on in the config file:

```yaml title="kazari.config.yaml"
lineNumbersButton: true
```

Or on the builder:

```rust
let kz = Kazari::builder(hl)
    .line_numbers_button(true)
    .build()?;
```

With the button on, the first of these two blocks has it. The second has no line numbers, so it has no button:

````
```rust title="main.rs" showLineNumbers
fn main() {
    println!("Hello, world!");
}
```

```rust title="main.rs" showLineNumbers=false
fn main() {
    println!("Hello, world!");
}
```
````

By default, the button appears when the block is hovered or has keyboard focus. [`toolbarButtons: always`](#title-bar-and-buttons) keeps it visible. A block with [`copyOnly`](/docs/reference/meta-string-syntax#block-options) never has the button. The page needs the script from `js()`, and reloading the page shows the numbers again.

To change the tooltip, set `lineNumbers.hide` and `lineNumbers.show` in `uiStrings`.

## Expand button text

The button of a collapsed block says how many lines are hidden, such as "Show 24 more lines". `collapsible.expandButtonText` replaces the text and drops the count. With `uiStrings` you can keep the count:

| Key | Default (en-US) |
|-----|-----------------|
| `collapse.expand.singular` | `Show 1 more line` |
| `collapse.expand.plural` | `Show {} more lines` |
| `collapse.expand.highlighted` | `{} highlighted`, shown in parentheses when highlighted lines are hidden |
| `collapse.expand` | `Show more`. Setting only this key also drops the count |
| `lineNumbers.hide`, `lineNumbers.show` | `Hide line numbers`, `Show line numbers` |

`{}` stands for the number. The `en-US`, `fr-FR`, and `ja-JP` locales include all of these texts.

## Words for marked lines

Screen readers hear a word where each run of marked lines starts. The word is not visible, and is not part of selected or copied text. Change it with `uiStrings`:

| Key | Default (en-US) |
|-----|-----------------|
| `marker.mark` | `Highlighted` |
| `marker.ins` | `Added` |
| `marker.del` | `Removed` |
| `marker.error` | `Error` |
| `marker.warning` | `Warning` |

## Typst options

The `typst` section applies to Typst output only. HTML output ignores it.

| Key | Accepted values |
|-----|-----------------|
| `font` | A font family name installed where the document is compiled. |
| `size` | A Typst length: a number followed by `pt`, `em`, `mm`, `cm`, or `in`. |
| `markerColors` | A map from `mark`, `ins`, `del`, `error`, or `warning` to a hex colour (`#rgb`, `#rrggbb`, or `#rrggbbaa`). Kinds left out keep the template colour. |
| `tokens` | `raw` (default) writes each token as a raw literal, so every glyph maps back to its character; `string` writes string arguments. See [token forms](/docs/reference/cli-typst#token-forms). |
| `unknownLanguages` | What to do with a block whose language the backend does not highlight. `plain` (default) writes unstyled text; `raw` writes each line as `#raw(lang: ...)` so Typst's own highlighter can colour it. See [unknown languages](/docs/reference/cli-typst#unknown-languages). |

The builder methods return `Result`, and an invalid value is a config error in both the builder and the config file. The overrides are written into each `#code-block(...)` call, so the preamble stays the same for every configuration.

## Meta string

Per-block overrides go after the language in the opening fence. They take the highest priority.

````
```rust title="main.rs" showLineNumbers {2, 4-6}
````

See [Meta string syntax](/docs/reference/meta-string-syntax/) for the full token reference.
