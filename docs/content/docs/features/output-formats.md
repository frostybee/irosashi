---
title: Output formats
description: "Produce HTML, ANSI, SVG, Typst, JSON, plain text, or raw tokens from the same tokenization."
sidebar:
  order: 1
---

Irosashi tokenizes once and renders to seven formats. Each format has its own `code_to_*` method
on `Highlighter` and its own options struct. Every options struct has a `::new(lang, theme)`
constructor that fills in defaults.

## HTML

`code_to_html` produces a `<pre><code>` block with inline `style` attributes. Two dialects are
available.

**Irosashi dialect** (default): `.iro` class on `<pre>`, `--iro-*` CSS variables for
multi-theme output.

```rust
use irosashi::{CodeToHtmlOptions, Highlighter};

let hl = Highlighter::new()?;
let html = hl.code_to_html("fn main() {}", &CodeToHtmlOptions::new("rust", "github-dark"))?;
```

**Shiki dialect**: `.shiki` class on `<pre>`, `--shiki-*` variables, hast escaping rules.
Byte-identical to Shiki 4.4.3 output:

```rust
let html = hl.code_to_html(
    "fn main() {}",
    &CodeToHtmlOptions::new("rust", "github-dark").shiki(),
)?;
```

### Multi-theme HTML

Tokenize once, emit inline colours from the first key and CSS variables for the rest:

```rust
use std::collections::BTreeMap;
use irosashi::CodeToHtmlOptions;

let themes = BTreeMap::from([
    ("dark".to_owned(), "github-dark".to_owned()),
    ("light".to_owned(), "github-light".to_owned()),
]);
let html = hl.code_to_html("fn main() {}", &CodeToHtmlOptions::multi("rust", themes))?;
```

For a single `light-dark()` CSS declaration per token (no variables, no media queries):

```rust
use irosashi::{CodeToHtmlOptions, DefaultColor, HtmlOptions};

let html = hl.code_to_html("fn main() {}", &CodeToHtmlOptions {
    themes: BTreeMap::from([
        ("dark".to_owned(), "github-dark".to_owned()),
        ("light".to_owned(), "github-light".to_owned()),
    ]),
    html: HtmlOptions { default_color: DefaultColor::LightDark, ..Default::default() },
    ..Default::default()
})?;
```

### Theme order

Themes are emitted in the sorted order of their keys, because `themes` is a `BTreeMap`. The
order decides which theme `DefaultColor::First` writes inline and, in the Shiki dialect, the
order of the theme names in the `class` attribute and of the `--shiki-*` variables.

Shiki emits themes in the order of the keys in its `themes` object, with the default theme
first. To reproduce Shiki's output for an object whose keys are not in sorted order, pass the
themes as an ordered list with `multi_ordered`:

```rust
let options = CodeToHtmlOptions::multi_ordered(
    "rust",
    [("light", "github-light"), ("dark", "github-dark")],
)
.shiki();
let html = hl.code_to_html("fn main() {}", &options)?;
```

`multi_ordered` fills `themes` and `HtmlOptions::theme_order`. Set `theme_order` directly to
order an existing map: keys it does not list follow in sorted order, and a key that names no
theme is ignored. The Irosashi dialect always writes its classes and declarations in sorted
order, so there `theme_order` only selects the theme for `DefaultColor::First`.

### Style-to-class HTML

Replace inline styles with deterministic hashed class names. The `StyleClassMap` accumulates
mappings across multiple calls, and `css()` returns one stylesheet for the page:

```rust
use irosashi::{CodeToHtmlOptions, HtmlRenderer, StyleClassMap};

let mut classes = StyleClassMap::new();
let html = hl.code_to_html_with(
    "fn main() {}",
    &CodeToHtmlOptions::new("rust", "github-dark"),
    &mut HtmlRenderer::with_class_map(&mut classes),
)?;
let css = classes.css();
```

## ANSI

`code_to_ansi` wraps each token in SGR escape sequences for terminal output. Four colour
depths are supported: `Truecolor` (default), `Colors256`, `Colors16`, and `Colors8`.

```rust
use irosashi::{AnsiOptions, CodeToAnsiOptions, ColorDepth};

let out = hl.code_to_ansi("fn main() {}", &CodeToAnsiOptions {
    tokens: irosashi::CodeToTokensOptions::new("rust", "github-dark"),
    ansi: AnsiOptions::new(ColorDepth::Colors256),
})?;
print!("{out}");
```

Lines are joined by `\n`.

Token backgrounds are off by default. To emit the background a theme sets on a token (for
example on `invalid.deprecated`), turn on `token_backgrounds`:

```rust
let ansi = AnsiOptions::new(ColorDepth::Truecolor).with_token_backgrounds(true);
```

The background code follows the foreground in each escape sequence and is reset at the end
of every line. The editor background of the theme is never painted, so the terminal keeps
its own background.

`AnsiOptions` is `#[non_exhaustive]`: build it with `AnsiOptions::new` or
`AnsiOptions::default()`, not with a struct literal.

## SVG

`code_to_svg` renders a self-contained `<svg>` element with `<text>` and `<tspan>` elements.
The output is suitable for README images, email, and static export.

```rust
use irosashi::{CodeToSvgOptions, SvgOptions};

let svg = hl.code_to_svg("fn main() {}", &CodeToSvgOptions {
    tokens: irosashi::CodeToTokensOptions::new("rust", "github-dark"),
    svg: SvgOptions { font_size: 16.0, corner_radius: 12.0, ..Default::default() },
})?;
```

`SvgOptions` controls font family, font size, line height, padding, tab width, corner radius,
and whether to draw the background rectangle.

## Typst

`code_to_typst` returns Typst markup for one code block in one theme. The markup compiles on
its own, with no preamble and no package: paste it into a `.typ` file, or write it to a file
and `#include` it from your document.

```rust
use irosashi::CodeToTypstOptions;

let mut options = CodeToTypstOptions::new("rust", "github-dark");
options.typst.size = Some("9pt".to_owned());
let typst = hl.code_to_typst("fn main() {}", &options)?;
```

The result is a block filled with the theme background, with one `text` call per styled run
and a `linebreak()` between lines:

```typst
#block(fill: rgb("#24292e"), inset: 8pt, radius: 4pt, width: 100%)[
#set text(fill: rgb("#e1e4e8"), font: "DejaVu Sans Mono", size: 9pt, ligatures: false, hyphenate: false)
#set par(justify: false)
#text(fill: rgb("#f97583"), "fn")#" "#text(fill: rgb("#b392f0"), "main")#"() {}"]
```

Every token is written as a Typst string, so characters such as `#`, `$`, `*` and `[` in the
source are never read as markup. Bold, italic, underline, strikethrough and token backgrounds
from the theme are kept. The `set` rules apply inside the block only, so the rest of your
document keeps its own font and colours.

`TypstOptions` has four fields:

| Field | Default | Effect |
|---|---|---|
| `font` | `"DejaVu Sans Mono"` | Font family for the code. The Typst CLI includes the default font. An empty string keeps the document's font. |
| `size` | `None` | Text size as a Typst length, such as `9pt` or `0.9em`. `None` keeps the document's size. A value that is not a number followed by `pt`, `mm`, `cm`, `in` or `em` is ignored. |
| `tab_width` | `4` | Number of spaces written for each tab. `0` is treated as `4`. |
| `background` | `true` | Fills the block with the theme background. With `false`, the block has no fill and the code sits on the page, so use a theme that is readable on your page colour. |

`TypstOptions` is `#[non_exhaustive]`: start from `TypstOptions::default()` or
`CodeToTypstOptions::new` and set the fields you need, not a struct literal.

`code_to_typst` adds no line numbers, markers, titles or diff styling. For those in Typst, use
[Kazari's Typst output](/docs/getting-started/kazari#typst-output).

## JSON

`code_to_json` serializes the token grid as JSON. Each token includes its text, colour, font
style, and optionally its scope names. Set `indent: true` for readable output:

```rust
use irosashi::CodeToJsonOptions;

let json = hl.code_to_json("fn main() {}", &CodeToJsonOptions {
    tokens: irosashi::CodeToTokensOptions::new("rust", "github-dark"),
    indent: true,
    ..Default::default()
})?;
```

Multi-theme JSON includes colours from all themes in each token. Pass the `themes` map the same
way as `CodeToHtmlOptions::multi`.

## Plain text

`code_to_plaintext` runs the tokenizer (to resolve language detection and line splitting) and
returns the source text with no styling:

```rust
use irosashi::CodeToTokensOptions;

let text = hl.code_to_plaintext("fn main() {}", &CodeToTokensOptions::new("rust", "github-dark"))?;
```

## Raw tokens

`code_to_tokens` returns the full `TokensResult` struct: the source, per-line `ThemedLine`s
with `ThemedToken`s, theme slots, colour table, and diagnostics. Use this when you need
programmatic access to the tokenization:

```rust
use irosashi::CodeToTokensOptions;

let result = hl.code_to_tokens("fn main() {}", &CodeToTokensOptions::new("rust", "github-dark"))?;
for line in &result.lines {
    let text = result.line_text(line);
    for token in &line.tokens {
        let color = token.style.color.map(|c| result.color(c));
        println!("{:?} {:?}", token.text(text), color);
    }
}
```

Each `ThemedToken` has byte offsets (`start`, `end`) into the line, a `TokenStyle` with colour
and font style indices, and when `include_scopes` is set on the options, the scope list for
theme matching.
