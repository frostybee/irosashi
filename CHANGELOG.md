# Changelog

All notable changes to the Irosashi workspace are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.6.1] - 2027-01-01

### Fixed

- **Line number alignment** (`kazari-rs`, `kazari-cli`): line numbers are now right-aligned, and the
  gutter line no longer moves at line 10 or on long lines, on pages with a
  `* { box-sizing: border-box }` reset.

## [0.6.0] - 2026-12-30

HTML output and the default look change (see Changed). Token output for code languages does not.

### Added

- **Title bar visibility** (`kazari-rs`): `titleBar` in the config file, or `.title_bar(...)`, sets
  when editor and terminal blocks draw the bar: `auto` (default) for blocks with a title and
  terminals, `always`, or `never`. A block overrides it with `titleBar=` in its fence. The
  language badge, title, dots and buttons stay when the bar is hidden.
- **Toolbar button visibility** (`kazari-rs`): `toolbarButtons` in the config file, or
  `.toolbar_buttons(...)`. `hover` (default) always shows the copy button and shows the others
  when the block is hovered or has keyboard focus. `always` shows every button. Touch screens
  and fullscreen always show every button.
- **Line numbers button** (`kazari-rs`): `lineNumbersButton: true`, or
  `.line_numbers_button(true)`, adds a button that hides and shows the line numbers of a block.
  Off by default.
- **Blocks with only a copy button** (`kazari-rs`): `copyOnly` in a fence, or `Options::copy_only`,
  leaves out the language badge and every button except copy on one block. The frame and title
  stay.

### Changed

- **Contrast correction is on by default** (`kazari-rs`, `kazari-cli`): `minContrast` is now `5.5`
  instead of `0`, so token colours in HTML output that are hard to read become darker or lighter.
  Set `minContrast: 0`, `.min_contrast(0.0)`, or `--min-contrast 0` to keep the theme's own
  colours. Typst output and the `irosashi` highlighter do not change.
- **Readable line numbers and diff signs** (`kazari-rs`): line numbers and the `+` and `-` signs
  reach a contrast of 4.5:1 with every bundled theme, unless `minContrast` is `0`. Colours you set
  with `--kz-ln-fg`, `--kz-ins-indicator-color`, or `--kz-del-indicator-color` still win. The two
  sign variables no longer have a default value, so custom CSS that reads them needs a fallback.
  The default of `--kz-ln-highlight-opacity` is now `0.9`.
- **Readable range labels** (`kazari-rs`): the badge of a labeled range is a solid colour with
  dark or white text, whichever is easier to read. It uses the solid form of the marker's border
  colour, such as `--kz-mark-border`. `--kz-label-fg` still sets the text colour, but no longer has
  a default value.
- **Readable terminal colours** (`kazari-rs`): text in `ansi` blocks reaches `minContrast` in HTML
  output, also on its own background colour. Many of the 16 named colours change, such as bright
  yellow on a white background, which becomes olive. The `--kz-ansi-*` variables still set these
  colours but no longer have a default value, so custom CSS that reads them needs a fallback.
  `minContrast: 0` keeps the original colours.
- **Lighter dimming of unfocused lines** (`kazari-rs`): `--kz-focus-dimmed-opacity` is `0.7`
  instead of `0.35`, and the whole block shows at full opacity while it is hovered or has keyboard
  focus. Typst output does not change.
- **Added and removed words** (`kazari-rs`): inline `ins` markers are underlined and `del` markers
  are struck through, so they differ by more than colour. To remove the lines, set
  `text-decoration: none` on `.kazari-block ins` and `.kazari-block del`.
- **Signs on labeled ranges** (`kazari-rs`): the label of an `ins` or `del` range starts with `+`
  or `-`. Before, the label replaced the sign.
- **Darker green after copying** (`kazari-rs`): `--kz-copy-success-bg` and
  `--kz-copy-success-border` are `#15803d`, so the white check mark is easier to see.
- **`js()` is never empty** (`kazari-rs`): it always contains the script that lets the keyboard
  scroll long lines. A page that left the script out because all buttons were off needs it for that.
- **`frame=none` hides only the frame** (`kazari-rs`): these blocks now keep the language badge,
  the title and every toolbar button, and follow `toolbarButtons` like other blocks. The title
  bar, dots, border and shadow stay hidden. Existing `frame=none` blocks become one row taller, and
  their HTML now has a `<figure class="frame kz-no-bar kz-no-frame">`. A file name comment that
  became the title was not shown anywhere on these blocks before. To keep only the copy button,
  use `frame=none copyOnly`.
- **Quieter code blocks by default** (`kazari-rs`): existing sites look different after an upgrade.
  Editor blocks without a title have no title bar, the copy button is at the far right, and the
  other buttons appear on hover. For the earlier look, set `titleBar: always` and
  `toolbarButtons: always`. Check custom CSS or scripts that expect the bar, the order of the
  buttons, or buttons that are direct children of `.kz-toolbar-right` or `.kz-terminal-actions`.
- **Shorter title bars** (`kazari-rs`): editor and terminal bars are both 35px high, instead of 47px
  and 55px, and 39px on touch screens. `--kz-toolbar-padding` and `--kz-terminal-header-padding`
  are now `0.125rem 1rem`. For the earlier heights, set them to `0.5rem 1rem` and
  `0.75rem 1rem`.
- **Expand button** (`kazari-rs`): it sits over the last faded lines and counts the hidden lines,
  such as "Show 24 more lines", in all bundled languages. It has an arrow, and its colors come
  from the code theme. A custom text is kept without a count and also shows on the arrow button
  in the toolbar. For the earlier text, set `expandButtonText: "Show more"` under `collapsible`.
  New UI string keys: `collapse.expand.singular`, `collapse.expand.plural` and
  `collapse.expand.highlighted`. `--kz-collapse-btn-icon` sets the arrow.
- **File icons are off by default** (`kazari-rs`): the empty icon slot showed as a gap on sites that
  did not fill it. Set `fileIcons: true` or `.file_icons(true)` to keep your icons. A
  `.file_icon_resolver(...)` turns them on, unless `fileIcons` is `false`. In Rust,
  `Config::file_icons` is now an `Option<bool>`.
- **Smaller HTML** (`kazari-rs`): neighboring pieces of code with the same style share one `<span>`,
  and text in the most common color of the block has none. Colors and copied text stay the same.
  Check custom CSS or `post_render` callbacks that expect a `<span>` around every token. Typst
  output and the HTML of the `irosashi` crate do not change.
- **`themes` in the config file** (`kazari-rs`): a key that is left out keeps its default, so
  `themes: { light: nord }` still has the `github-dark` dark theme. Use `dark: ""` for a single
  theme. The `kazari` binary already worked this way for the omitted key. In Rust,
  `FileConfig::themes` holds `light` as an `Option<String>`.
- **`--kz-terminal-bg`, `--kz-terminal-titlebar-bg` and `--kz-group-tab-fg`** (`kazari-rs`) are no
  longer set on the page. They still work when a site sets them, and otherwise follow the block.

### Fixed

- **Scrolling long lines with the keyboard** (`kazari-rs`): a code area or output panel that is
  wider than its block can be reached with Tab and scrolled with the arrow keys. It has a visible
  focus ring, and a label for screen readers with the title or language. Blocks that fit are not
  extra tab stops. Change the label with the `scroll.label` UI string.
- **Closing a `collapse={N-M}` section again** (`kazari-rs`): with the default `github` style, the
  row disappeared when a section opened. The section could not be closed, and keyboard focus was
  lost. The row now stays as a slim line with a collapse icon.
- **Names of open sections** (`kazari-rs`): screen readers announce the text of an open section,
  such as "5 collapsed lines", in every collapse style.
- **Windows high contrast mode** (`kazari-rs`): only the selected code group tab is underlined.
  Marked and focused lines have a bar, and range labels, marked words, tooltips and the collapse
  icons are visible.
- **Marked lines in screen readers** (`kazari-rs`): each run of marked lines starts with
  "Highlighted", "Added", "Removed", "Error" or "Warning". The word is not visible or copied.
  It is in a new `data-kz-mark` attribute on the first line of the run.
  Change it with the `marker.mark`, `marker.ins`, `marker.del`, `marker.error` and
  `marker.warning` UI strings.
- **Position after "Show less"** (`kazari-rs`): closing a long block no longer leaves the reader
  far below it. If the top of the block is above the screen, the page moves to it.
  `scroll-padding-top` on the page is respected.
- **Contrast of the Output label** (`kazari-rs`): the label of the output panel is no longer faded.
- **Contrast on marked lines** (`kazari-rs`): code on the first line of a labeled range, and on
  error and warning lines, is measured against the background of that line, so it meets
  `minContrast` too.
- **Themes without a text colour** (`kazari-rs`): a block with such a theme in `theme=` lost all
  colours of that theme. It gets a dark or light text colour that suits the background.
- **`kazari process` keeps mdBook's hidden lines hidden** (`kazari-cli`): mdBook wraps hidden
  lines (`# ` lines in Rust blocks, and lines with a `hidelines` prefix) in
  `<span class="boring">`. The processor recovered them as ordinary lines, so they were
  visible in the processed page. Each run of hidden lines is now a collapsed section the
  reader can expand, the same output as `collapse={...}` in the meta string. A
  `data-kz-meta` attribute on the block still replaces the whole meta string.
- **Line numbers in options count the lines as written** (`kazari-rs`): when a file name
  comment becomes the title, `{4}`, `focus={4}` and `collapse={4-6}` no longer point at the wrong
  line. With `startLineNumber`, the marks from `diff lang="..."` and `[!code ...]` comments, the
  preview of a collapsed block and `collapse={...}` land on the right lines.
- **Collapsed blocks** (`kazari-rs`): the "Show more" button appears only when lines are hidden,
  counts only highlighted lines that exist, and has the right text on blocks that start open.
  Hidden lines keep their links, inline marks, labels and wrap indentation. A huge range such as
  `{2-99999999999}` no longer hangs.
- **Links and terminal output** (`irosashi`, `kazari-rs`): a link in an `ansi` block no longer
  panics or lands on the wrong words, an escape sequence that is not a color no longer removes
  the text after it, and an address can hold parentheses, such as `Go_(programming_language)`.
- **Titles** (`kazari-rs`): a `// ...` comment, and a `# README.md` heading in a Markdown block,
  stay in the code instead of becoming the title. A shell block with a file name comment gets the
  editor frame.
- **Diffs** (`kazari-rs`): the changed and unchanged lines of a `diff lang="..."` block line up.
  The copied text leaves out patch headers and is never empty.
- **Copying shell blocks** (`kazari-rs`): comments are left out of the copied text when the
  terminal frame was detected, as they already were with `frame=terminal`. A block with nothing
  but comments is copied as it is.
- **Fence options** (`kazari-rs`): `languageAliases` work in fences and ignore case, numbers can be
  quoted, options such as `showLineNumbers=true` take a value, `title=src/main.go` is a title, and
  a `/regex/` in first place is not the language.
- **An unknown theme in `theme=`** (`kazari-rs`) keeps the page's theme and calls the warning
  handler. It made the whole block fail before.
- **Windows line endings** (`kazari-rs`): code with CRLF renders like code with LF.
- **Italic and bold in the dark theme** (`kazari-rs`) come from the dark theme, not from the light
  one.
- **Display** (`kazari-rs`): the page no longer shows through title bars and output panels, and a
  terminal with its own `theme=` has that theme's background. Marked text is readable on dark
  themes. Collapsed blocks inside code tabs are collapsed, and tab labels use the code theme's
  color. File icons keep their size on pages with a `border-box` reset. A long terminal title
  stays clear of the dots. Tooltips no longer make the page scroll sideways, and the fade of a
  collapsed block no longer covers the scrollbar. The Wrap button indents wrapped lines, and the
  theme button works on the first click when dark mode follows both a selector and the system.
- **`kazari process` keeps the text around code** (`kazari-cli`): a caption, a second block in the
  same wrapper, and text next to a `<code>` inside a `<pre>` were deleted. On pages without
  `<head>` and `<body>` the stylesheet link goes after the doctype, so browsers stay out of quirks
  mode.
- **`kazari` no longer crashes when its output is cut short** (`kazari-cli`): a command piped to a
  program that stops reading early, such as `kazari languages | head -1`, ended with a Rust panic
  and exit status 101. It now keeps its normal exit status. Any other failure to write the output,
  such as a full disk, is reported as an error with exit status 2.
- **Docs:** the engine table listed mdBook as a site that renders with syntect. mdBook
  highlights with highlight.js in the browser.

## [0.5.0] - 2026-12-23

Token output changes for the grammars and themes that changed upstream (see Changed).

### Added

- **Theme order for multi-theme HTML** (`irosashi`): `HtmlOptions::theme_order` lists theme
  keys in the order they are emitted, and `CodeToHtmlOptions::multi_ordered(lang, [(key,
  theme), ...])` fills it together with `themes`. Shiki emits themes in the order of its
  `themes` object, so the Shiki preset needs the order to match when the keys are not sorted,
  for example `{ light, dark }` with `defaultColor: false`. An empty `theme_order` keeps the
  sorted order and the current output. Code that builds `HtmlOptions` as a full struct literal
  must add the field or end the literal with `..Default::default()`.
- **comrak adapter** (`kazari-rs`): with the new `comrak` feature,
  `kazari_rs::comrak::render_markdown` converts a Markdown document with comrak 1.4 and renders
  every fenced code block through Kazari, and `kazari_rs::comrak::highlight_ast` does the same
  on a document tree you parsed yourself. `:::code-group` containers are supported as in the
  pulldown-cmark adapter. The rendered blocks do not need comrak's `render.unsafe` option.
- **`HighlighterBuilder::session_retire_dynamic_patterns`** and
  **`SessionFootprint::dynamic_patterns`** (`irosashi`): the limit described under Changed, and
  the number of input-built patterns a session holds.
- **Named custom themes** (`kazari-cli`): a `customThemes` map in `kazari.config.yaml` gives a
  theme file a name (`brand-light: themes/brand-light.json`, relative to the config file). The
  name works wherever a theme name does: the page themes, `--theme-light` and `--theme-dark`,
  and a block's `theme="brand-light"`, which could not use a theme file before. It takes VS Code
  `.json` themes with the Irosashi engine and `.tmTheme` files with syntect. A name that the
  engine already has, that contains a comma or that ends in `.json` or `.tmTheme` is an error.
  Code that builds `FileConfig` as a full struct literal must add the `custom_themes` field.
- **Custom syntaxes for the syntect backend** (`kazari-rs`, `kazari-cli`):
  `SyntectHighlighter::add_syntax_dir` adds every `.sublime-syntax` file under a folder to the
  bundled syntaxes, so a language syntect does not ship is highlighted instead of rendered as
  plain text. For the `kazari` binary, the new `syntaxes` key in `kazari.config.yaml` lists such
  folders, relative to the config file; it needs `engine: syntect`. syntect builds now depend
  on `yaml-rust`. Code that builds `FileConfig` as a full struct literal must add the
  `syntaxes` field.
- **`TokensResult::plain`** (`irosashi`): true when no grammar ran, for the plain-text
  languages and for an unknown language.
- **Typst output** (`irosashi`): `Highlighter::code_to_typst`, with `CodeToTypstOptions`,
  `TypstOptions` and `TypstRenderer`, returns Typst markup for a code block that compiles on
  its own, with no preamble and no package. Options set the font (DejaVu Sans Mono by
  default), the size, the tab width and whether the block is filled with the theme
  background. It adds no line numbers, markers or titles; for those in Typst, use `kazari-rs`.
- **Three languages** (`irosashi`): `nsis`, `rbs` and `smithy`, from the refreshed upstream
  grammars, for 260 bundled languages. All three are byte-identical to `vscode-textmate`.
- **Typst highlighting for unknown languages** (`kazari-rs`, `kazari-cli`): with
  `typst.unknownLanguages: raw`, `Kazari::typst_unknown_languages("raw")` or
  `kazari typst --unknown-languages raw`, a block whose language the backend does not highlight
  is written as one `#raw(lang: ...)` call per line, so Typst's own highlighter colours it,
  including syntaxes registered with `#set raw(syntaxes: ...)`. The default, `plain`, keeps
  the current output.
- **`Highlighter::has_language`** (`kazari-rs`): a provided trait method that reports whether a
  backend highlights a language. The default returns `true`, so existing implementations keep
  working; both bundled backends implement it.

### Changed

- **Bounded memory for patterns built from the input** (`irosashi`): an `end` or `while`
  pattern with a back-reference is compiled once per distinct text it is resolved against, for
  example each here-document terminator. A `Highlighter` used to keep all of them for its
  lifetime, in its shared pattern store and in every pooled session, so a long-running process
  highlighting arbitrary documents grew without limit. Now the store shares at most 1024 of
  them and a pooled session holding more than 1024 is dropped and replaced. Output is
  unchanged, and so is speed on the 237 fixtures, whose documents need at most 6. A `Session`
  obtained from `Highlighter::session` is yours and is not dropped.
- **`kazari themes` and `kazari languages` read the config file** (`kazari-cli`): both accept
  `--config`, discover a config file in the working directory like the other commands, and
  follow its `engine` key unless `--engine` is given. Their output now includes the config
  file's custom themes and the languages from its `syntaxes` folders. In a folder whose config
  says `engine: syntect`, plain `kazari themes` therefore lists syntect's themes; pass
  `--engine irosashi` for the previous output.
- **Grammars and themes refreshed** (`irosashi`): the bundled assets now come from
  `shikijs/textmate-grammars-themes` `8f1828e` (2026-10-08) instead of `022eed00`
  (2026-05-19). 58 grammars changed, among them C++, CSS, PHP, Rust, Ruby, SQL, Swift, Svelte,
  Vue and LaTeX, and Typst was replaced by the Tinymist grammar. 15 themes changed: the four
  Catppuccin flavours, the three Kanagawa themes, the three Rosé Pine themes, both Solarized
  themes, Monokai, One Dark Pro and Red. Output still matches `vscode-textmate` on all 237
  tested grammars (474 of 474 grammar/theme pairs) and all 65 themes.
- **Faster HTML rendering** (`irosashi`): `HtmlRenderer` computes each distinct token style
  once per block and, when no transformer is set, writes the markup directly instead of
  building a node tree. Rendering alone is 5 to 25 times faster on the benchmark inputs, and a
  warm two-theme `code_to_html` pass over a 55-block corpus went from about 15 ms to about
  10 ms. Output is byte-identical. `TokenStyle` now implements `Hash`.
- **Smaller release archives** (`kazari-cli`): the `kazari` binaries on the GitHub release are
  built with a new `dist` profile (fat LTO, one codegen unit, stripped). The Linux x86_64
  binary is about 26 percent smaller (11.0 to 8.2 MB) and the Windows one about 6 percent,
  and both run 4 to 10 percent faster. `cargo install kazari-cli` is unchanged.

### Fixed

- **Plain text in the Shiki preset matches Shiki** (`irosashi`): for `text`, `plaintext`, `txt`
  and `plain`, and for an unknown language, the Shiki preset wrote the theme foreground on
  every span and no span on an empty line. Shiki writes one span per line without a `style`,
  and `<span></span>` on an empty line; the preset does the same. The Irosashi dialect and the
  token API are unchanged.
- **An `include` beside a `repository` resolves in it** (`irosashi`): outside a `patterns` list,
  a rule with both `include` and `repository` looked the include up in the outer repositories.
  vscode-textmate merges the rule's own repository in first, so a key defined there wins. No
  bundled grammar has such a rule.
- **Popping a rule restores the parent's `\G` anchor** (`irosashi`): when a `begin` rule ended,
  the `\G` anchor was set to where that rule began its content. vscode-textmate restores the
  anchor that was in force before the rule was pushed, so an `end` pattern like `(?!\G)` in the
  parent can match right after the child closes. Swift is the visible case: in `class Residence:
  [Room]`, the `]` was scoped as part of an inherited class.
- **A retokenized capture ends where the capture ends** (`irosashi`): a capture with `patterns`
  was retokenized on the line cut at the capture's end plus a newline. vscode-textmate adds no
  newline there, so a pattern that looks past the capture sees the end of the text. MATLAB is
  the visible case: in `case 'alpha'`, the closing quote was scoped as string punctuation, where
  vscode-textmate keeps it as string content.
- **Captures follow vscode-textmate in four more places** (`irosashi`): a capture written as a
  string (`"1": "name"`) or a number adds no scope, it only starts a token (Racket uses the
  string form); a capture with `"patterns": []` is retokenized, which hides captures nested
  inside it; a capture retokenized from the start of the first line can match `\A`; and
  injections apply inside a retokenized capture.
- **Includes resolve as in vscode-textmate** (`irosashi`): a `#name` include was looked up
  in the repositories around the place the rule is written. vscode-textmate compiles a rule
  once, the first time a walk from the grammar root reaches it, and looks the name up in the
  repositories in force on that visit. The two differ in grammars with a nested `repository`.
  HTML is the visible case: on a tag the grammar does not know (`<foo class="x">`), `class`,
  `title` and `lang` are now scoped `meta.attribute.unrecognized.*`, as in vscode-textmate.
  Razor and Wikitext change the same way. New regression fixtures cover nine grammars.
- **Back-references are escaped as in vscode-textmate** (`irosashi`): text captured by `begin`
  and put into an `end` or `while` pattern had `-`, `,`, `#` and whitespace escaped as well.
  Only `\ | ( [ { } ] ) . ? * + ^ $` are escaped now, which matters for an end pattern
  written with `(?x)` or with the captured text inside a character class.
- **A capture without a name still cuts a token** (`irosashi`): a capture group listed as
  `{}` in `captures` was ignored. vscode-textmate starts a new token where such a group
  begins, with the same scopes. Token boundaries change where a grammar has such a capture;
  colors do not.
- **A `begin` rule without `end` closes at once** (`irosashi`): a rule with `begin` and no
  `end` was given an end pattern that never matches, so it stayed open to the end of the
  input. vscode-textmate uses the empty pattern, which closes the rule right after `begin`.
  XML is the visible case: a `--` inside a comment (`<!-- a -- b -->`) or a `<%--` turned
  the rest of the file into a comment. The AutoHotkey v2 and Blade grammars have such rules
  too. A new regression fixture covers XML.
- **Empty rules count as present** (`irosashi`): a rule with no usable `match`, no `begin` and
  no patterns (`{}`, `{"patterns": []}`, `{"match": ""}`) was dropped while parsing, from
  pattern lists and from the repository. vscode-textmate keeps it as a rule that matches
  nothing, and a `begin` rule is only removed when all of its patterns are missing. A `begin`
  rule whose patterns were an empty rule next to a missing include, or one include of an
  empty repository entry, was therefore removed by mistake. No bundled grammar was affected.
  An empty `match`, `include` or `while` next to other keys is also treated as absent now, so
  the other keys decide the kind of rule.
- **Theme default colors follow Shiki** (`irosashi`): the default foreground and background,
  used for the `<pre>` element, plain text and the JSON, ANSI and SVG output, now come from
  the theme's first rule without name or scope, then `editor.foreground` /
  `editor.background`, then Shiki's fallbacks for the theme type (`#bbbbbb` on `#1e1e1e`
  for dark, `#333333` on `#fffffe` for light) instead of `#000000`. Output changes for Nord,
  Min Dark, Min Light, Slack Ochin, the three Ayu themes and Monokai (letter case), and for
  plain-text tokens of Aurora X, Horizon, Horizon Bright and Synthwave '84. The Shiki preset
  is byte-identical to Shiki on new goldens for these themes.
- **Injection selectors match as in vscode-textmate** (`irosashi`): a parenthesized group in an
  injection selector was checked against one scope at a time, ignoring negations inside it.
  Selectors are now parsed and matched as vscode-textmate's `matcher.ts` does. Blade and Edge
  no longer highlight `{{ }}` echoes and directives inside comments and embedded blocks, Jison
  no longer highlights `$$` inside strings and comments of an action, and Glimmer
  (`glimmer-js`, `glimmer-ts`) now highlights a `<template>` inside a template-literal
  substitution. New regression fixtures from vscode-textmate cover these cases.

## [0.4.0] - 2026-12-06

Token colours change for 22 bundled themes and for custom themes that repeat a selector: theme
rules now resolve exactly as in vscode-textmate (see Fixed). The GitHub themes change only
where they repeat a selector, such as github-dark's regular expression escapes.

### Added

- **`include` in JSON theme files** (`kazari-cli`): a theme file can build on a base theme with
  VS Code's `include` key. The path is resolved against the including file, chains of up to 8
  includes are followed, and the merge matches VS Code: the including file's `colors` replace
  the base's and its `tokenColors` rules are added after the base's. A cycle, a missing
  included file, or an `include` of a `.tmTheme` stops the command with a message naming the
  file.
- **`jsonc_to_json`** (`irosashi`): converts JSON with comments and trailing commas to plain
  JSON, keeping line and column positions for error messages.

### Changed

- **Theme files with comments and trailing commas** (`irosashi`, `kazari-cli`):
  `Theme::parse`, `HighlighterBuilder::theme` and `Highlighter::load_theme` accept comments,
  trailing commas and a UTF-8 byte order mark, as VS Code does, so most extension themes load
  without editing. Plain JSON parses as before.

### Fixed

- **Inline markers in dark Typst output** (`kazari-rs`): inline `mark`, `ins`, `del`, `error`
  and `warning` markers used the light palette even in a dark code block. They now switch
  palette with the block, as line markers do, through the new template function
  `kz-inline-mark`. Colours set in `typst.markerColors` are unchanged. A custom template that
  replaces the preamble must now define `kz-inline-mark(kind, body)`.
- **Token colours on 22 bundled themes** (`irosashi`): theme rules now resolve the way
  vscode-textmate resolves them. When two rules have the same selector, the later one wins,
  where Irosashi kept the earlier one; within one scope, the most specific matching rule
  supplies all its properties; selectors with `>` match only a direct parent; scopeless rules
  apply to every token; and colours that are not valid hex and `fontStyle` words in another
  case are ignored. Before, 22 of the 65 bundled themes coloured some tokens differently
  from Shiki on TypeScript, Markdown and HTML (dark-plus, light-plus, night-owl, nord, the
  material themes and others; github-dark's regular expression escapes, for example). All
  65 now match. Token colours change for these themes, and for custom themes with repeated
  selectors.
- **Theme size limits** (`irosashi`): a selector with more than 64 space-separated scopes,
  or whose last scope has more than 64 dot segments, is ignored, and a theme whose rules would resolve to more than 500,000 entries is
  rejected with an error, so a hostile theme file cannot overflow the stack or exhaust memory.
  Bundled themes need at most about 2,100.

## [0.3.3] - 2026-12-06

### Added

- **Custom VS Code themes in the `kazari` binary** (`kazari-cli`): a theme value ending in
  `.json`, in `themes.light` / `themes.dark` of the config file or in `--theme-light` /
  `--theme-dark`, is read as a VS Code color theme file and used like a bundled theme. A
  relative path in the config file is resolved against the config file's directory, one on the
  command line against the working directory. A missing file, invalid JSON, a theme that uses
  `include`, or a `.json` theme with `--engine syntect` stops the command with a message naming
  the file. Library users could already do this with `HighlighterBuilder::theme`; see
  [custom themes](https://github.com/frostybee/irosashi/blob/main/docs/content/docs/styling/themes-and-dark-mode.md#custom-themes).

### Changed

- **`.tmTheme` paths in the config file** (`kazari-cli`): with `--engine syntect`, a relative
  `.tmTheme` path in `kazari.config.yaml` is now resolved against the config file's directory
  instead of the working directory, matching `.json` themes. A path on the command line is
  unchanged.

## [0.3.2] - 2026-11-27

### Changed

- **Smaller binaries with embedded assets** (`irosashi`): the grammars and themes compiled in by
  the default `embedded-assets` feature are now stored deflated and inflated when a language or
  theme is first used. A stripped release binary that embeds them shrinks from 10.9 MB to
  3.9 MB, and the `kazari` binary from 15.9 MB to 8.8 MB (Windows, measured). Output, API and
  cold-start time are unchanged. The `include_dir` dependency is replaced by `miniz_oxide`,
  which is pure Rust; the crate now has a build script.
- **Ferroni 2.9.1** (`irosashi`): the minimum engine version moves from 2.7.0 to 2.9.1. The
  release fixes three matcher bugs (the backtrack stack cap is now enforced inside star loops,
  among others) and reworks internal data layouts. Output is unchanged (468/468 fixtures
  identical, 234/234 grammars) and warm tokenization over all 234 grammar fixtures is within
  noise of 2.7.0. The performance tables still show the 2.7.0 measurements.

### Documentation

- **Engine comparison record**: `docs/perf/2026-11-13-engine-comparison.md` measures Irosashi,
  giallo 0.6.0 and ferriki 1.3.0 against Shiki 3.19 on one corpus in one session (fidelity,
  speed, binary size). The README states the added binary size and links to the record.

## [0.3.1] - 2026-11-08

### Fixed

- **AutoHotkey v2 hotkeys with non-ASCII key names** (`irosashi`): `中::`, `Ā::`, `é::` and
  `😀::` now get `keyword.keys.ahk2`, as in VS Code. The 0.3.0 pattern rewrite dropped the
  grammar's `|[^\x00-\xff]` alternative on the claim that it never matches valid UTF-8; that
  was tested outside the rule's `(?i:`, under which vscode-oniguruma matches every non-ASCII
  character with it. The alternative is now rewritten to `|[^\x00-\x7f]`, which has the same
  match set there and compiles on Ferroni. A `vscode-textmate` fixture with non-ASCII hotkeys
  is added under `crates/irosashi-fidelity/testdata/regressions/` and runs with `cargo test`.
  Reported against the grammar as thqby/vscode-autohotkey2-lsp#868, where the maintainer
  showed the VS Code behaviour.

### Changed

- **Ferroni 2.7.0** (`irosashi`): the minimum engine version moves from 1.9.0 to 2.7.0.
  The 1.9.x patches are performance work plus three look-behind and multibyte fixes in the
  matcher; 1.10.0 adds public API (a cloneable `Regex`, search from a start position,
  replace and split) that Irosashi does not use yet; 2.0.0 makes the parser and compiler
  internals crate-private, lowers the default pattern nesting limit to 128 groups, and
  moves the Unicode tables to 18.0; 2.1.x is matcher performance work; 2.2.x rewrites
  greedy repeats as possessive where safe, compiles bounded single-class repeats as
  counted loops, and fixes `FIND_LONGEST` and malformed UTF-8 in the character map
  search; 2.3.0 bounds the inline expansion of `{n,}` and builds class case folds as C
  does; 2.4.0 specialises negated byte-class runs and executes registered callouts;
  2.5.0 through 2.7.0 add precompiled pattern archives and eager DFA modes to Ferroni's
  own scanner, which Irosashi does not use. The only change in Irosashi is the import
  path of the compiled-pattern type. Output is unchanged on every step (468/468 fixtures
  identical, 234/234 grammars, every grammar pattern still compiles under the new nesting
  limit). Warm tokenization over all 234 grammar fixtures is 9 percent faster than on
  1.9.0: 6 percent from 1.9.1 and 3 percent from 2.2.x, where 45 grammars gain more than
  5 percent (`shellsession` is 2.4 times faster, `jinja`, `sas`, `mermaid`, `php`,
  `powershell` and `cobol` 20 to 35 percent) and none loses more than noise; 2.3.0
  through 2.7.0 are within noise of 2.2.x. The performance tables in the README and the docs
  were re-measured on 2.7.0 (`docs/perf/2026-11-08-ferroni-2.7.md`).

## [0.3.0] - 2026-10-07

### Breaking

- **Regex engine is Ferroni** (`irosashi`): the engine is now
  [Ferroni](https://crates.io/crates/ferroni) 1.9.0, a pure Rust port of Oniguruma, and
  `onig_sys` is gone. No C compiler is needed on any platform, and the workspace has no
  `unsafe` code of its own. MSRV is Rust 1.94. Output is unchanged: byte-identical to
  `vscode-textmate` on all 234 grammars and 468 grammar/theme pairs. Measured across every
  fixture of the 234 grammars, warm tokenization is 27 percent faster than on C Oniguruma,
  and faster than Shiki 4.4.3 on 9 of the 10 benchmarked languages;
  cold start (first use of a grammar, pattern compilation) is 1.3 times slower and peak
  memory with all 234 grammars loaded is 2.4 times higher (373 against 155 MiB), because
  Ferroni's compiled patterns are larger. The performance tables in the README and
  the docs were re-measured on Ferroni (`docs/perf/2026-10-07-ferroni.md`). Two Ferroni parity
  fixes found during the switch were contributed upstream (ferroni#226, ferroni#229).
  Ferroni follows the final C Oniguruma, which rejects raw byte escapes `\x80`-`\xff` in
  UTF-8 patterns; the one bundled grammar that has one (AutoHotkey v2, an alternative that
  never matches valid UTF-8) is handled by a pattern rewrite with no output change.

- **Typst tokens are raw literals** (`kazari-rs`, `kazari-cli`): each token's text is now
  written as a raw literal, ``#text(fill: ...)[`tok`]``, instead of a string argument. Every
  glyph keeps a source position, so click-to-source in a Typst preview lands on the exact
  character; with strings, tokens without a colour had no position at all. The output looks
  the same. A custom template that replaces the preamble needs
  `show raw: set text(font: font, size: 1.25em)` inside `code-block`. Set `typst.tokens: string`
  for the previous form.
- **`mode` argument on `#code-block`** (`kazari-rs`): every block call passes
  `mode: "light"` or `mode: "dark"`, from the luminance of the theme's background. A custom
  `code-block` must accept it.

### Added

- **Typst token table** (`kazari-rs`): `Kazari::render_with_meta_typst_block` and
  `render_typst_block` return a `TypstBlock` with the Typst text, the code that was
  highlighted, and one `TypstToken` per token (its byte range in the output, and its line and
  byte columns in the code), for mapping positions in a compiled document back to the code.
- **`typst.tokens`** (`kazari-rs`, `kazari-cli`): `raw` (default) or `string`, as a config key,
  the builder method `typst_tokens` and `--tokens` on `kazari typst`.
- **Dark marker fills in the Typst template** (`kazari-rs`): with `mode: "dark"`, line markers
  use the translucent fills of the HTML output instead of the light pastel palette.

- **Pluggable highlighter backend in `kazari-rs`:** the new `kazari_rs::Highlighter` trait
  (`tokenize` and `theme_info`) is what `Kazari::builder` accepts. `irosashi::Highlighter`
  implements it behind the default `irosashi` feature; the new `syntect` feature adds
  `kazari_rs::backends::syntect::SyntectHighlighter` on syntect's bundled grammars and
  `.tmTheme` themes, selected with `default-features = false, features = ["syntect"]`
  for sites that already render with syntect. Every presentation feature works on
  either backend. New example `backends` renders the same document through both, and the
  demo site gained an "Irosashi vs syntect" page (the `showcase` example now needs
  `--features markdown,syntect`).

- **`kazari --engine irosashi|syntect`:** every subcommand of the `kazari` binary, including
  `themes` and `languages`, takes `--engine`, and `kazari.config.yaml` takes a top-level
  `engine:` key (`kazari_rs::EngineName`, read by the binary; the library ignores it). The
  flag wins over the file; the default is `irosashi`. With `syntect`, theme names are mapped
  to its bundled themes and not validated. `SyntectHighlighter::detect_language` detects a
  language from a file name's extension.

### Changed

- **`kazari-rs` without `irosashi`:** `ThemeInfo::from_irosashi` and the
  `From<irosashi::Error>` conversion exist only with the `irosashi` feature (on by default).
  `Kazari::builder` still takes an `irosashi::Highlighter` by value; existing code compiles
  unchanged.

- **Runnable examples:** `ansi`, `dual_theme`, `incremental`, `custom_grammar`, `detect`,
  `style_to_class`, `transformers` and `tokens_json` in `crates/irosashi/examples/`, and
  `config_file` in `crates/kazari-rs/examples/`, with an examples page in the docs.

### Fixed

- **Configuration reference:** the example `kazari.config.yaml` used four keys the parser
  rejects (`links`, `languageIconMode`, `themeToggleButton`, `themeCSSRoot`). The page now
  uses `inlineLinks`, `langIconMode`, `themeToggle` and `themeCssRoot`, and the example
  parses.

## [0.2.0] - 2026-09-21

`irosashi` 0.2.0, `kazari-rs` 0.2.0 and `kazari-cli` 0.2.0. The minor version rises because of
the breaking change below.

### Breaking

- **`AnsiOptions` is `#[non_exhaustive]`:** a struct literal such as
  `AnsiOptions { color_depth: ColorDepth::Colors256 }` no longer compiles. Use
  `AnsiOptions::new(ColorDepth::Colors256)`, or `AnsiOptions::default()` and assign the
  fields. New options can now be added without another break.

### Added

- **ANSI token backgrounds:** `AnsiOptions::token_backgrounds` (off by default, set with
  `.with_token_backgrounds(true)`) emits the background a theme sets on a token, at every
  colour depth. The default output is unchanged.
- **ARM Linux binary:** releases include a `kazari` archive for
  `aarch64-unknown-linux-gnu`, built on a native ARM64 runner.
- **Typst font, size and marker colours** (`kazari-rs`, `kazari-cli`): a `typst` section in
  `kazari.config.yaml` (`font`, `size`, `markerColors`), the builder methods `typst_font`,
  `typst_size` and `typst_marker_color`, and `--font` and `--font-size` on `kazari typst`.
  Values are validated when set. Without them the Typst output is unchanged.
- **`--min-contrast <RATIO>`** (`kazari-cli`): sets the minimum WCAG contrast ratio of token
  colours (0 to 21, `0` turns it off) on every command and overrides `minContrast` from the
  config file. It affects HTML output; `kazari typst` accepts it and ignores it.
- **`kazari markdown --disable <FEATURE>`** (`kazari-cli`): turns off Markdown extensions or
  code groups. Takes a comma-separated list and can be repeated. Values: `tables`,
  `footnotes`, `strikethrough`, `task-lists`, `heading-attributes`, `code-groups`, and `gfm`
  for all five extensions.

### Changed

- **Compiled patterns are shared across sessions:** every session of a `Highlighter`
  takes its compiled Oniguruma patterns from one store, so a pattern is compiled once per
  process. A second session of a language starts 1.7 to 27 times faster, a language that
  embeds already-used ones (`html` after `javascript` and `css`) about 6 times faster, and
  peak memory over all 234 fixtures drops from 227 MiB to 155 MiB. The first use of a
  language in a fresh `Highlighter` is unchanged. `SessionStats` gains
  `pattern_shared_hits`.
- **The `onig-regset` dependency is gone:** Irosashi calls Oniguruma through `onig_sys`
  only. A C compiler is still needed for the vendored build.
- **Copy button text of diff blocks** (`kazari-rs`): a `diff lang="..."` block copies the
  code after the change, without the `+` and `-` prefixes and without the removed lines.
  With `notationComments` on, lines marked `[!code --]` are left out of the copied text the
  same way. A plain `diff` fence still copies verbatim. The `data-kz-id` of these blocks
  changes, because it is derived from the copy text.

### Fixed

- **Language detection by first line** now searches the line for a grammar's
  `firstLineMatch`, where it used to require the pattern to match the whole line. A
  shebang with arguments (`#!/usr/bin/env swift -O`) and `<!DOCTYPE html>` are now
  detected.
- **Injection order follows vscode-textmate:** injections that match the same scope stack
  are tried `L:` first and `R:` last, in source order inside each class, and a selector
  takes the best priority among its matching composites. An `R:` injection listed before
  a plain one no longer wins a tie. No bundled grammar was affected (468 of 468 fixtures
  before and after).
- **Empty selector conjunctions match:** an injection selector such as `L:*` now applies
  to every scope stack, as in vscode-textmate. A selector without any token still never
  matches.
- **`codeGroups: false` is respected by `kazari markdown`** (`kazari-cli`): the command used
  to turn code groups on after reading the config file.

## [0.1.2] - 2026-09-18

`irosashi` 0.1.2, `kazari-rs` 0.1.2, and the first release of `kazari-cli` (0.1.0).

### Added

- **`kazari-cli`, the `kazari` binary:** `kazari process <dir>` upgrades the code blocks of a
  built static site in place. It recognizes the HTML that Hugo, Jekyll, Eleventy, mdBook,
  Sphinx, Zola, Astro and hand-written pages emit, recovers the source, re-renders each
  block with Kazari, keeps every other byte, and writes `kazari.css` and `kazari.js` once.
  `--check` reports pending changes without writing. `render`, `markdown`, `typst`, `css`,
  `js`, `themes`, `languages` and `version` wrap the library for single files.
- **Prebuilt binaries:** a release workflow builds `kazari` on every `v*` tag for `x86_64`
  Windows, Linux and macOS and for `aarch64` macOS, with SHA-256 sums.
- **`process` config section** (`kazari-rs`): `FileConfig` reads `process.skipUnlabeled`,
  `assetsBase`, `hashedAssets`, `concurrency` and `maxFileBytes`, and
  `FileConfig::from_json` loads a JSON config file.
- **Session counters** (`irosashi`): `SessionStats` gains `pattern_compiles`,
  `pattern_searches`, `pattern_cache_hits` and `regex_engine_errors`, and
  `SessionFootprint` gains `compiled_patterns`.
- Documentation site, with reference pages for the `kazari` commands.

### Changed

- **Per-pattern scanner with a last-match cache** (`irosashi`): each pattern is compiled
  once and searched on its own, with vscode-oniguruma's cache rule. This replaces the
  whole-set search of 0.1.0. On 50 KiB inputs JavaScript went from 198.0 ms to 98.4 ms,
  TypeScript from 190.2 to 89.1, Go from 79.4 to 39.0 and Rust from 47.4 to 22.2. PHP and
  CSS became 11 to 12 percent slower, and across all 234 grammars 187 got faster and 34
  slower, none above 1.7 ms on its fixture. Cold first tokens for JavaScript went from
  57.9 ms to 20.6 ms. Output is unchanged: 468 of 468 fixtures before and after.
- `onig_sys` is a direct dependency of `irosashi`.

## [0.1.1] - 2026-09-16

### Fixed

- **crates.io README images.** Image sources and in-repo links are now absolute GitHub
  URLs so they render correctly on crates.io. The workspace README previously used
  relative paths, which crates.io resolved against the crate subdirectory.

### Changed

- `kazari-rs` now has its own README, brand assets (logo and favicon from Go Kazari),
  and crate description on crates.io, instead of inheriting the workspace README.
- Showcase examples ported from Go to Rust; the engine is named Irosashi throughout.
- CI: `actions/checkout` bumped from v4 to v5 (silences the Node.js 20 deprecation
  warning on GitHub runners).
- CI: `.gitattributes` forces LF checkout for all text files, fixing a
  Windows-only test failure where `include_str!` CSS assets gained CRLF line endings.

## [0.1.0] - 2026-09-16

Initial release of `irosashi` and `kazari-rs` on crates.io.

### irosashi

- **TextMate grammar engine.** A Rust port of vscode-textmate's tokenizer covering
  begin/end rules, begin/while rules, captures, end-pattern backreferences, the `\G`
  anchor, injections, embedded grammars, and `$self`/`$base`/`#repository` includes.
  Pattern quirks are mirrored: `\z` rewrite, empty `match` no-op, `captures` fallback
  for `beginCaptures`/`endCaptures`, empty rules removed to a fixpoint.
- **Native Oniguruma.** The real regex engine via `onig-regset`, using its regset API to
  search a whole pattern set per call. No WASM, no subprocess.
- **234/234 fidelity.** Every tested grammar produces output byte-identical to
  `vscode-textmate` across both `github-dark` and `github-light` (468 of 468
  grammar/theme pairs). The Shiki HTML preset is byte-identical to Shiki 4.4.3 on
  generated goldens.
- **Six output formats.** HTML (two dialects: Irosashi and Shiki), ANSI terminal
  (8/16/256/truecolor), SVG, JSON, plain text, and raw tokens.
- **Multi-theme mode.** Tokenize once and resolve colours from several themes. Supports
  inline styles from the first key with CSS variables for the rest, or a single
  `light-dark()` declaration per token.
- **Transformer pipeline.** Built-in `Notation` (`[!code ++]`, `[!code highlight]`,
  `[!code focus]`), `Meta` (`{1,3-5}`), and `Whitespace` (visible tabs and spaces),
  plus the `Transformer` trait for custom hooks.
- **Per-line session API.** `Session::tokenize_line` with an explicit `StateStack`
  handle for incremental editor and preview use.
- **Style-to-class mode.** Deterministic hashed class names via `StyleClassMap`, with
  one shared stylesheet across code blocks.
- **Embedded assets.** 257 grammars and 65 VS Code themes compiled into the binary
  (feature `embedded-assets`, on by default), or loaded from a directory with
  `HighlighterBuilder::from_dir`.
- **Language detection.** By file extension, exact filename, or first-line shebang,
  plus runtime alias and extension registration.
- **WCAG contrast correction.** Optional foreground adjustment against the theme
  background (`HighlighterBuilder::min_contrast`), off by default.
- **Safety.** Max-line-length guard, per-line panic recovery reported as `Diagnostic`,
  fuzz targets for `parse_grammar` and `tokenize`. No panics on any input.
- **Deterministic output.** Attributes and styles in sorted key order; class hashes
  stable across runs.

### kazari-rs

- **Frames and chrome.** Editor and terminal frames with macOS-style dots (coloured or
  minimal), automatic frame detection, title bars with file icons and language badges,
  file name extraction from code comments.
- **Toolbar.** Copy to clipboard, word wrap toggle, fullscreen with font size controls,
  per-block theme toggle.
- **Line markers.** Highlight, insertion, and deletion markers with coloured backgrounds
  and gutter accents, range syntax (`{3, 5-8}`), labeled ranges (`{"API":3-7}`),
  overlap resolution.
- **Inline markers.** Literal text, regex with capture groups, inline `ins=`/`del=`
  spanning multiple tokens.
- **Focus lines.** `focus={N-M}` dims every line outside the focused range.
- **Notation comments.** `// [!code ++]`, `// [!code highlight]`, `// [!code focus]`,
  `// [!code error]`, `// [!code warning]`.
- **Line numbers.** Engine-wide, per-language, and per-block control with
  `startLineNumber=N` and auto-width gutter.
- **Word wrap.** `wrap`, `preserveIndent`, `hangingIndent=N`.
- **Collapsible sections.** Threshold-based auto-collapse, range-based
  `collapse={N-M}`, four styles (github, collapsible-start, collapsible-end,
  collapsible-auto).
- **Code groups.** `:::code-group` tabbed containers with tab sync (feature
  `markdown`).
- **Themes.** Dual-theme rendering via CSS custom properties, per-block override
  (`theme="dracula"`), dark mode via class selector, media query, or both, OKLCH-based
  adjustments and a theme customizer callback, theme-only stylesheet.
- **Output panel.** `withOutput` and `---output---` separator split code and output
  into one block.
- **Mermaid pass-through.** Fenced `mermaid` blocks emit raw code for Mermaid.js.
- **Typst renderer.** `render_with_meta_typst` emits `#code-block(...)` calls with the
  same colours as the HTML; `typst_preamble()` ships the template.
- **pulldown-cmark adapter.** `render_markdown` and `highlight_events` (feature
  `markdown`).
- **YAML config.** `kazari.config.yaml` with the same camelCase keys as Go Kazari.
- **Post-render callbacks.** `KazariBuilder::post_render` for wrapping or injecting
  elements after rendering.
- **CSS/JS minification** and content-hashed asset file names.
- **Showcase generator.** 59-example multi-page site (`cargo run -p kazari-rs
  --features markdown --example showcase`).
- **i18n.** en-US, fr-FR, ja-JP with per-string overrides.
- **Accessibility.** WCAG contrast per token (including against marker backgrounds),
  ARIA labels, live regions, `all: revert` style reset, cascade layer.

## Releasing

The changelog is maintained by hand. Add entries under `[Unreleased]` as work lands on
`main`. The release steps, including how this file is updated for a new version, are in
[RELEASING.md](https://github.com/frostybee/irosashi/blob/main/RELEASING.md).

[Unreleased]: https://github.com/frostybee/irosashi/compare/v0.6.1...HEAD
[0.6.1]: https://github.com/frostybee/irosashi/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/frostybee/irosashi/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/frostybee/irosashi/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/frostybee/irosashi/compare/v0.3.3...v0.4.0
[0.3.3]: https://github.com/frostybee/irosashi/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/frostybee/irosashi/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/frostybee/irosashi/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/frostybee/irosashi/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/frostybee/irosashi/compare/v0.1.2...v0.2.0
[0.1.2]: https://github.com/frostybee/irosashi/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/frostybee/irosashi/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/frostybee/irosashi/releases/tag/v0.1.0
