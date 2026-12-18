# Regression fixtures

`vscode-textmate` fixtures for inputs the synced golden sets do not cover. `tools/sync-assets`
never touches this directory. Generate with Nuri's `tools/genfixtures`, assuming the `nuri`
and `iro` checkouts are siblings, from `nuri/tools/genfixtures`:

```bash
node generate.mjs --config ../../../iro/crates/irosashi-fidelity/testdata/regressions/samples/genfixtures.config.json
node generate.mjs --config ../../../iro/crates/irosashi-fidelity/testdata/regressions/samples/theme-rules.config.json
node generate.mjs --config ../../../iro/crates/irosashi-fidelity/testdata/regressions/samples/injection-selectors.config.json
node generate.mjs --config ../../../iro/crates/irosashi-fidelity/testdata/regressions/samples/empty-rules.config.json
node generate.mjs --config ../../../iro/crates/irosashi-fidelity/testdata/regressions/samples/repository-binding.config.json
node generate.mjs --config ../../../iro/crates/irosashi-fidelity/testdata/regressions/samples/anchors-and-captures.config.json
```

Each config lists the themes for its own grammars: `genfixtures.config.json` the AutoHotkey
v2 non-ASCII hotkeys on the GitHub pair, `theme-rules.config.json` a JavaScript sample on four
themes whose rules repeat a selector with different colours, where the later rule wins, and
`injection-selectors.config.json` Blade, Edge, Jison and Glimmer inputs that reach an
injection selector with a negation inside a group (Blade and Edge comments and embedded
blocks, Jison strings and comments in actions, a Glimmer `<template>` inside a template-literal
substitution), and `empty-rules.config.json`, with its samples under `samples/empty-rules/`,
an XML sample with `begin` rules that have no `end` (a `--` inside a comment and a `<%--`),
a Blade sample with the same kind of rule (`isset`, `empty`, `unset`) and a Markdown `vue`
fence whose capture has an empty `patterns` list.

`repository-binding.config.json`, with its samples under `samples/repository-binding/`, pins
how `#name` includes resolve in grammars with a nested `repository`: HTML tags the grammar
does not know, with attributes it does (`<foo class="x">`), the same construct through the
grammars that enter HTML by key (Vue, Angular HTML, Razor, Wikitext), HAML for Ruby, the
shadowed keys of Objective-C and Objective-C++, and Crystal.

Every fixture here must be byte-identical (`cargo test -p irosashi-fidelity regressions`).

`anchors-and-captures.config.json`, with its samples under `samples/anchors-and-captures/`,
pins the `\G` anchor restored when a rule ends (Swift inheritance clauses), a retokenized
capture that ends before the newline (MATLAB `case` lines), captures written as strings
(Racket `|...|` identifiers) and a Razor injection reached first inside a retokenized capture.
