---
title: "`kazari typst` reference"
description: "Flags, preamble handling, compilation workflow, and output details for the typst command."
sidebar:
  order: 11
---

`kazari typst` renders a source file as a Typst `#code-block(...)` call for PDF export. This page covers every flag, the preamble, the compilation workflow, and the single-theme behavior.

For installation and a quick walkthrough, see the [command line getting started](/docs/getting-started/cli).

## Flags

```
kazari typst <input> [flags]
```

`input` is a file path or `-` for stdin.

| Flag | Default | Effect |
|---|---|---|
| `--lang <NAME>` | detected from the file name | Language name. Overridden by `--meta` when both are given. |
| `--meta <META>` | none | Full fence meta string. Overrides `--lang` and adds per-block options (title, line numbers, markers, focus). Uses the same syntax as the [meta string reference](/docs/reference/meta-string-syntax). |
| `--font <NAME>` | `typst.font` from the config, else `DejaVu Sans Mono` | Font family of the code block. The font must be installed where the document is compiled. |
| `--font-size <LENGTH>` | `typst.size` from the config, else `9pt` | Text size as a Typst length, for example `10pt` or `0.9em`. |
| `--tokens <FORM>` | `typst.tokens` from the config, else `raw` | How token text is written: `raw` (raw literals) or `string` (string arguments). See [token forms](#token-forms). |
| `--unknown-languages <MODE>` | `typst.unknownLanguages` from the config, else `plain` | What to do with a language the backend does not highlight: `plain` (unstyled text) or `raw` (Typst's own highlighter). See [unknown languages](#unknown-languages). |
| `--no-preamble` | off | Omit the `#code-block` template from the output. Use this when appending blocks to a document that already includes the template. |
| `--config <PATH>` | auto-discover | Path to a config file. Without it, the tool probes `kazari.config.yaml`, `.yml`, and `.json` in the working directory. |
| `--engine <NAME>` | `engine` from the config, else `irosashi` | Highlighting backend, `irosashi` or `syntect`. See [backends](/docs/getting-started/cli#backends). |
| `--theme-light <NAME|PATH>` | `github-light` | Syntax theme for the output. A bundled name or a path to a VS Code `.json` theme, relative to the working directory ([custom themes](/docs/styling/themes-and-dark-mode#custom-themes)). |
| `--theme-dark <NAME|PATH>` | `github-dark` | Ignored. Typst output uses only the light theme (see [single-theme output](#single-theme-output)). |
| `--min-contrast <RATIO>` | off | Ignored. Contrast correction applies to HTML output only. The flag is accepted for consistency with the other commands. |

Language detection follows the same rules as [`kazari render`](/docs/reference/cli-render#language-detection): file name first, then `--lang`, then `--meta`.

## The preamble

By default, the output starts with the `#code-block` Typst template (about 110 lines). This template defines the `code-block` and `code-line` functions that the generated calls depend on. The template defaults to `DejaVu Sans Mono` at `9pt`. `--font` and `--font-size` change both per block without changing the preamble. To change the marker colours, set [`typst.markerColors`](/docs/reference/configuration#typst-options) in the config file.

A self-contained `.typ` file:

```bash
kazari typst main.rs > main.typ
typst compile main.typ main.pdf
```

When building a multi-block document, include the preamble once at the top and append blocks with `--no-preamble`:

```bash
kazari typst first.rs > document.typ
kazari typst second.py --no-preamble >> document.typ
```

Or emit the preamble separately and include it from a master document:

```bash
kazari typst first.rs --no-preamble > blocks.typ
```

```typst title="document.typ"
#import "blocks.typ": *
// Or inline the preamble from kazari typst's first run
```

## Single-theme output

Typst produces a static PDF. There is no dark-mode toggle or CSS variable mechanism, so the Typst path uses only the light theme. The `--theme-dark` flag is accepted for consistency with other commands but has no effect on the output.

To produce a dark-themed PDF, pass the dark theme as `--theme-light`:

```bash
kazari typst main.rs --theme-light github-dark > dark.typ
```

Each `#code-block(...)` call carries `mode: "light"` or `mode: "dark"`, decided by the luminance of the theme's background. The template uses it to choose the marker fills, for line markers and inline markers alike: solid pastel fills on light backgrounds, and on dark backgrounds the same translucent fills as the HTML output.

## Output structure

Each block is a `#code-block(...)` call containing `#code-line(...)` calls, one per source line. Tokens carry their colour and font style as `#text(...)` arguments, for example `#text(fill: rgb("#d73a49"), weight: "bold")`.

### Token forms

By default each token's text is a raw literal: ``#text(fill: rgb("#d73a49"))[`let`]``, or a bare `` `x` `` when the token has no arguments. Raw literals keep the text verbatim, so markup characters (`//`, `--`, `~`, quotes, URLs) are safe. Every glyph also keeps a source position on the literal. In a Typst preview, clicking a glyph jumps to the exact character in the generated file, and a caller can map it back to the code with [`render_with_meta_typst_block`](/docs/getting-started/kazari#typst-output). A token containing a backtick or a control character cannot be a single-backtick raw literal, so it is written as a string instead.

With `--tokens string` (or `typst.tokens: string`), every token is a string argument: `#text(fill: rgb("#d73a49"), "let")`. Strings render the same, but glyphs map at best to the start of their token, and tokens without arguments get no source position at all.

### Unknown languages

When the backend has no grammar for a block's language, the block is written as unstyled text in the theme's foreground colour. With `--unknown-languages raw` (or `typst.unknownLanguages: raw`), the text of each line is written as `#raw(lang: "zig", "...")` instead, so Typst highlights it if it knows the language. Typst knows the languages bundled with its compiler and any you register in the document:

```typst title="document.typ"
#set raw(syntaxes: "zig.sublime-syntax")
```

Line numbers, line markers, focus, inline markers and links work as for other blocks. The plain-text names (`text`, `txt`, `plaintext`, `plain`) and `ansi` are never handed to Typst.

Typst highlights each `#raw` call on its own, which has two consequences:

- A construct that spans lines, such as a block comment or a multi-line string, is coloured on its first line only.
- An inline marker or link splits a line into several `#raw` calls, so a string or comment that crosses the marker's edge loses its colour.

Typst colours the code with its default theme, which is designed for light backgrounds. For a dark Kazari theme, set a matching one with `#set raw(theme: "dark.tmTheme")`. These tokens are written as strings, so glyphs map back only to the start of their token (see [token forms](#token-forms)).

### Custom templates

A template that replaces the preamble must define `code-block` and `code-line` with the parameters the output passes, including `mode` on `code-block`, and `kz-inline-mark(kind, body)` for inline markers, where `kind` is `"mark"`, `"ins"`, `"del"`, `"error"` or `"warning"`. For raw-literal tokens it must also undo the font and size that Typst gives raw text, inside `code-block`:

```typst
show raw: set text(font: font, size: 1.25em)
```

Without that rule, tokens render in Typst's raw font at 80 % of the block's size.

The generated output supports:

- Line numbers with auto-width gutter
- Line markers (highlight, ins, del, error, warning) with coloured backgrounds and labels
- Focus lines (unfocused lines are transparentized)
- Inline markers (`#kz-inline-mark` spans, or `#highlight` with a colour set in `typst.markerColors`)
- Inline links (`#link`)
- Hanging indent with preserved leading whitespace
- Titles and language labels

Terminal frames, wrap toggle, copy buttons, and visible whitespace have no Typst counterpart and are ignored.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Success. |
| 2 | Usage error, invalid config, unknown theme, or a rendering error. |
