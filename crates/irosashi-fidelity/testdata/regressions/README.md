# Regression fixtures

`vscode-textmate` fixtures for inputs the synced golden sets do not cover. `tools/sync-assets`
never touches this directory. Generate with Nuri's `tools/genfixtures`, assuming the `nuri`
and `iro` checkouts are siblings, from `nuri/tools/genfixtures`:

```bash
node generate.mjs --config ../../../iro/crates/irosashi-fidelity/testdata/regressions/samples/genfixtures.config.json
node generate.mjs --config ../../../iro/crates/irosashi-fidelity/testdata/regressions/samples/theme-rules.config.json
```

Each config lists the themes for its own grammars: `genfixtures.config.json` the AutoHotkey
v2 non-ASCII hotkeys on the GitHub pair, `theme-rules.config.json` a JavaScript sample on four
themes whose rules repeat a selector with different colours, where the later rule wins.

Every fixture here must be byte-identical (`cargo test -p irosashi-fidelity regressions`).
