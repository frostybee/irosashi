# Releasing

Steps for publishing the crates and the `kazari` binaries. Run them in order from the
repository root.

## 1. Check the workspace

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

CI runs the same three commands on Windows, Linux and macOS for every push to `main`.

If the Typst CLI is installed, compile the Typst output of both renderers too. CI does this
on Linux with Typst 0.13.1.

```bash
IRO_REQUIRE_TYPST=1 cargo test -p irosashi -p kazari-rs -- --ignored typst_output_compiles
```

With `IRO_REQUIRE_TYPST` set, the tests fail when `typst` is not on `PATH`. Without it, they
skip and still report `ok`.

## 2. Run the full fidelity gate

CI checks the 32-grammar core gate only. The full matrix (237 grammars, two themes) needs
30 MB of fixtures that are not in the repository, so it runs locally before every release.

If `crates/irosashi-fidelity/testdata/golden-all` is missing, copy it from a Nuri checkout:

```bash
cargo run -p sync-assets -- --nuri-root <path-to-nuri>
```

Then run the gate:

```bash
IRO_REQUIRE_GOLDEN_ALL=1 cargo test -p irosashi-fidelity --release -- --ignored golden_all --nocapture
```

The output must contain `474/474 triples identical, 237/237 grammars` and `failing: []`.
With `IRO_REQUIRE_GOLDEN_ALL` set, the test fails when the fixtures are missing. Without
it, the test skips and still reports `ok`.

The matrix tests one sample per grammar. The mutation run tests several variants of each
sample that reach rules the sample does not. Generate its fixtures in the Nuri checkout, from
`nuri/tools/genfixtures`, then point the test at them:

```bash
node mutate.mjs --seed 1 --variants 10
node generate.mjs --config matrix.mutations.config.json
IRO_FIXTURE_DIR=<nuri>/internal/fidelity/testdata/golden-mutations cargo test -p irosashi-fidelity --release -- --ignored fixture_dir --nocapture
```

Every triple must be identical except the differences listed as open in
`my-docs/differed-items.md`. Seeds 1 to 24 (56,880 variants) were identical in both engines on
2026-12-18; a release run of a few new seeds is enough unless the tokenizer changed. A new difference is a bug to fix before the release, or to record
there with its sample.

The core gate and `golden_all` test only the two GitHub themes. The theme-stress set covers
all 65 bundled themes on TypeScript, Markdown and HTML (26 MB, generated, not committed).
Generate it with Nuri's fixture generator, from `nuri/tools/genfixtures` (assuming the `nuri`
and `iro` checkouts are siblings):

```bash
node generate.mjs --config ../../../iro/crates/irosashi-fidelity/testdata/theme-stress.genfixtures.json
```

Regenerate it whenever the synced themes, grammars or samples change. Then run:

```bash
IRO_REQUIRE_GOLDEN_ALL=1 cargo test -p irosashi-fidelity --release --test golden -- --ignored theme_stress --nocapture
```

The output must contain `195/195 triples identical, 65/65 themes`. `IRO_REQUIRE_GOLDEN_ALL`
makes this test fail too when its fixtures are missing.

If grammars, themes or fixtures changed since the last release, regenerate the report and
commit it:

```bash
IRO_WRITE_REPORT=1 cargo test -p irosashi-fidelity
```

## 3. Set the versions

- Bump `version` in the `Cargo.toml` of every crate that changed: `crates/irosashi`,
  `crates/kazari-rs`, `crates/kazari-cli`. A breaking change in a `0.x` crate raises the
  minor version.
- Update the dependency versions that point at a bumped crate: `irosashi` in
  `crates/kazari-rs/Cargo.toml`, and `irosashi` and `kazari-rs` in
  `crates/kazari-cli/Cargo.toml`.
- Refresh `fuzz/Cargo.lock`, which records the `irosashi` version: run
  `cargo +nightly fuzz build`. CI fails on a stale file.
- In `CHANGELOG.md`, rename `[Unreleased]` to the new version with the date, add an empty
  `[Unreleased]` above it, and update the link references at the bottom of the file.
- Commit.

## 4. Publish to crates.io

Dry run first, then publish in dependency order. Each crate must be live on crates.io
before the next one is published.

```bash
cargo publish --dry-run -p irosashi
cargo publish -p irosashi
cargo publish -p kazari-rs
cargo publish -p kazari-cli
```

A dry run of `kazari-rs` or `kazari-cli` fails with "failed to select a version" until the
crate it depends on is live at the new version. That is expected: only `irosashi` can be
dry-run before anything is published.

Known issue: for 0.1.0, the 1.5 MiB `irosashi` upload failed three times from Windows
cargo (HTTP 503, then `STREAM_CLOSED`). Publishing from WSL with
`CARGO_TARGET_DIR=/tmp/iro-target` worked.

## 5. Tag

Tags follow the `irosashi` version (`v0.1.2` so far).

```bash
git tag v<version>
git push origin v<version>
```

The tag starts `.github/workflows/release.yml`, which builds `kazari`, runs each binary on
its own architecture (`tools/smoke-kazari.sh`: version, the theme and language lists, and a
render with each engine) and creates the GitHub release. The Linux `aarch64` binary runs on
GitHub's ARM runner. The Intel macOS binary runs under Rosetta, or the step prints `skipped`
if the runner has none. The archives use the `dist` profile (fat LTO, one codegen unit, stripped);
`cargo build --profile dist -p kazari-cli` reproduces one locally in `target/dist/`. To check
the archive builds without releasing, start the workflow by hand from the Actions tab: it
uploads the five archives as workflow artifacts and skips the release job.

## 6. Check the GitHub release

When the workflow finishes, the release must list five archives, each with a `.sha256`
file:

- `x86_64-pc-windows-msvc` (`.zip`)
- `x86_64-unknown-linux-gnu`
- `aarch64-unknown-linux-gnu`
- `x86_64-apple-darwin`
- `aarch64-apple-darwin`

The build matrix uses `fail-fast: false`, so one failed target does not stop the others.
A missing archive means its job failed, at the build or at the smoke test: open the workflow
run to see why. To repeat the smoke test locally, build with
`cargo build --profile dist -p kazari-cli` and run `tools/smoke-kazari.sh target/dist/kazari`.
