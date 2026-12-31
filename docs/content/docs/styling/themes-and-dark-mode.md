---
title: "Themes and dark mode"
description: "Set up dual-theme rendering with CSS-based light and dark switching."
sidebar:
  order: 1
---

Kazari renders code blocks with one or two themes. With two themes, the light and dark token colours are baked into CSS custom properties. Switching between them is pure CSS, with no JavaScript and no flash on page load.

## Single theme

Pass one theme name to `.themes()` and `None` for the dark theme. All token colours are inlined.

```rust
let kz = Kazari::builder(hl)
    .themes("github-dark", None)
    .build()?;
```

## Dual theme

Pass a light and a dark theme. The light theme's colours appear as inline styles. The dark theme's colours are present in the same HTML, as `--sd` custom properties on each token and `:root.dark` variables for the frame, and are activated by the dark mode selector.

```rust
let kz = Kazari::builder(hl)
    .themes("github-light", Some("github-dark"))
    .build()?;
```

This is the default configuration: `Config::default()` uses `github-light` and `github-dark`.

## Theme names per backend

Theme names are resolved by the highlighter backend, so the same name can mean different colours:

- **Irosashi** (default) accepts any of its 65 bundled VS Code themes by name, for example `github-dark`, `dracula`, `catppuccin-mocha` or `one-dark-pro`, and any VS Code theme you load yourself (see [custom themes](#custom-themes)). The [theme gallery](/docs/styling/theme-gallery) shows all 65. An unknown name is an error at `build()`.
- **syntect** ships seven themes: `InspiredGitHub`, `base16-ocean.dark`, `base16-ocean.light`, `base16-eighties.dark`, `base16-mocha.dark`, `Solarized (dark)` and `Solarized (light)`. `SyntectHighlighter` maps the common VS Code names to the closest of these (`github-light` to `InspiredGitHub`, `github-dark`, `dracula` and `one-dark-pro` to `base16-ocean.dark`, and so on). A name it does not know falls back to `InspiredGitHub` when it contains `light` and to `base16-ocean.dark` otherwise, without an error. A name ending in `.tmTheme` is loaded from that file path (see [custom themes](#custom-themes)).

If a project switches backends, keep the theme names and expect the syntect output to use the mapped theme. To control the mapping, build the highlighter with `SyntectHighlighter::with_theme_map` or register a `.tmTheme` under the VS Code name with `add_theme_file`:

```rust
use std::path::Path;
use kazari_rs::backends::syntect::SyntectHighlighter;

let mut hl = SyntectHighlighter::new();
hl.add_theme_file("catppuccin-mocha", Path::new("themes/catppuccin-mocha.tmTheme"))?;
let kz = Kazari::builder(hl)
    .themes("github-light", Some("catppuccin-mocha"))
    .build()?;
```

## Custom themes

Any VS Code color theme can be used in addition to the bundled ones: the files in a VS Code extension's `themes/` folder, with a `tokenColors` array, a `colors` object, or both. Comments and trailing commas are accepted, as in VS Code.

The `kazari` binary also resolves `include`, the key a theme uses to build on a base theme. The path is relative to the file that contains it, and the base can include another file, up to 8 levels deep. The base loads first; the including file's `colors` entries replace the base's, and its `tokenColors` rules are added after the base's, so they win when both match a token. With the Rust API, merge the files yourself before registering the theme.

Two VS Code features are not supported, and the `kazari` binary rejects a file that uses them:

- A `tokenColors` value that names another file instead of listing the rules. Copy the rules into the theme file.
- An `include` that names a TextMate `.tmTheme` file. Include a VS Code JSON theme instead.

### With the `kazari` binary

Give a path ending in `.json` wherever a theme name is accepted: `themes.light` and `themes.dark` in `kazari.config.yaml`, or `--theme-light` and `--theme-dark` on the command line. Bundled names and paths can be mixed:

```yaml title="kazari.config.yaml"
themes:
  light: themes/brand-light.json
  dark: github-dark
```

```bash
kazari render main.rs --theme-light themes/brand-light.json
```

A relative path in the config file is resolved against the directory that contains the config file, so `kazari process ./public` finds `./public/themes/brand-light.json` from any working directory. A relative path on the command line is resolved against the working directory.

The file and any files it includes are read when the command starts. A missing file, invalid JSON, an `include` cycle, or an unsupported key stops the command with a message that names the file, for example:

```text
kazari: theme file "themes/brand-light.json": file not found
```

JSON themes need the default `irosashi` engine. With `--engine syntect`, give a `.tmTheme` file instead; the same path rule applies.

### Named custom themes

To use a theme file for single blocks, or to refer to it by a short name, give it a name under `customThemes` in the config file. A relative path is resolved against the directory that contains the config file:

```yaml title="kazari.config.yaml"
customThemes:
  brand-light: themes/brand-light.json
  brand-dark: themes/brand-dark.json
themes:
  light: brand-light
  dark: brand-dark
```

The name works wherever a theme name is accepted: `themes.light` and `themes.dark`, `--theme-light` and `--theme-dark`, and the [`theme=` token of a block](#per-block-theme-override). `kazari themes` lists it with the bundled themes.

A name cannot be empty, contain a comma, end in `.json` or `.tmTheme`, or be a theme the engine already has, such as `github-dark`. With the syntect engine, the names it maps to its own themes, such as `github-light`, are taken too. Each of these stops the command with a message that names the config file and the theme.

### From Rust

Register the theme JSON under a name on the Irosashi highlighter, then pass that name to Kazari like a bundled one:

```rust
let hl = irosashi::HighlighterBuilder::embedded()
    .theme("brand-light", std::fs::read("themes/brand-light.json")?)?
    .build()?;
let kz = Kazari::builder(hl)
    .themes("brand-light", Some("github-dark"))
    .build()?;
```

`Highlighter::load_theme` registers a theme on a highlighter that is already built. With either call, a name that matches a bundled theme replaces that theme, so pick a name of your own unless you mean to override one.

## Dark mode strategies

The `DarkMode` enum controls how the dark theme variables are activated.

### Selector (default)

A CSS class on an ancestor element activates the dark theme. The default selector is `.dark`.

```rust
use kazari_rs::DarkMode;

let kz = Kazari::builder(hl)
    .dark_mode(DarkMode::Selector(".dark".into()))
    .build()?;
```

The generated CSS puts the dark theme variables on `:root.dark` (the `themeCssRoot` selector followed by the dark selector) and switches token colours with `.dark .kazari-block .kz-line span`. Change the selector to match the convention on the page, for example `[data-theme="dark"]` for frameworks that use a data attribute.

### Media query

The `prefers-color-scheme` media query activates the dark theme based on the operating system setting.

```rust
let kz = Kazari::builder(hl)
    .dark_mode(DarkMode::MediaQuery)
    .build()?;
```

### Both

Both the selector and the `prefers-color-scheme` media query are emitted; either one activates the dark theme.

```rust
let kz = Kazari::builder(hl)
    .dark_mode(DarkMode::Both(".dark".into()))
    .build()?;
```

In YAML, the three modes look like this:

```yaml title="kazari.config.yaml"
# Selector (default)
darkMode:
  kind: selector
  selector: ".dark"

# Media query
darkMode:
  kind: mediaQuery

# Both
darkMode:
  kind: both
  selector: ".dark"
```

## Per-block theme override

The `theme=` meta token overrides the theme for a single block. Pass one theme name for a single-theme block, or two comma-separated names for a dual-theme block. A name that does not exist keeps the page's theme and calls the warning handler.

````
```rust theme="dracula"
fn main() {}
```
````

````
```rust theme="dracula,github-light"
fn main() {}
```
````

The token takes theme names, not file paths. To use a theme file for one block, give it a name first: under [`customThemes`](#named-custom-themes) for the `kazari` binary, or by registering it on the highlighter [from Rust](#from-rust).

````
```rust theme="brand-light"
fn main() {}
```
````

## Theme toggle button

Enable `.theme_toggle(true)` to add a light/dark toggle button to every block's toolbar. The button switches the block between its light and dark themes independently of the page theme.

```rust
let kz = Kazari::builder(hl)
    .themes("github-light", Some("github-dark"))
    .theme_toggle(true)
    .build()?;
```

The toggle is JavaScript-driven and requires `kz.js()` to be included on the page.

## Theme colour adjustments

`ThemeAdjustments` shifts the hue or chroma of theme-derived colours in OKLCH colour space. This applies to both themes uniformly.

```rust
use kazari_rs::ThemeAdjustments;

let kz = Kazari::builder(hl)
    .theme_adjustments(ThemeAdjustments {
        hue: Some(30.0),
        chroma: Some(0.02),
        ..Default::default()
    })
    .build()?;
```

For more targeted control, `.theme_customizer()` accepts a callback that receives each colour and can return a modified value.

## Theme-only stylesheet

`kz.theme_css()` returns a stylesheet containing only the theme-derived CSS variables (editor background, foreground, line number colours, toolbar colours) without the base layout rules. Use this when the page already includes the full Kazari stylesheet and a second engine instance needs to contribute its theme variables.

```rust
let theme_vars = kz.theme_css();
```

## CSS variable structure

With dual themes, the generated CSS follows this structure:

```css
/* Light theme (default) */
:root {
  --kz-editor-bg: #ffffff;
  --kz-editor-fg: #24292e;
  --kz-ln-fg: #6e7781;
  /* ... */
}

/* Dark theme variables, activated by the dark mode selector */
:root.dark {
  --kz-editor-bg: #24292e;
  --kz-editor-fg: #e1e4e8;
  --kz-ln-fg: #6e7681;
  /* ... */
}
```

Token colours switch through a separate rule:

```css
/* Token colours: each span carries --sl (light) and --sd (dark) inline */
.dark .kazari-block .kz-line span[style^="--"] {
  color: var(--sd, inherit);
}

/* Text without a span: <code> carries the most common colour of the block */
.dark .kazari-block .kz-line:not(.kz-gap):not(summary *) .kz-code {
  color: var(--kz-fg-dark, inherit);
}
```

Neighbouring tokens of the same style share one `<span>`, and text in the most common colour of the block has no `<span>` at all. It takes its colour from `--kz-fg-light` and `--kz-fg-dark` on `<code>`. Each token `<span>` carries its light and dark colours as the inline custom properties `--sl` and `--sd`; the dark selector switches `color` from one to the other. The switch is instantaneous because both colours are present in the HTML from the first render.

See [CSS variables](/docs/reference/css-variables/) for the full list of `--kz-*` properties.
