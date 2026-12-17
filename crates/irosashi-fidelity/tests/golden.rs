use std::fs;

use irosashi_fidelity::{
    FULL_MATRIX_HEADING, FidelityReport, golden_all_dir, golden_dir, held_all_path, held_path,
    highlighter, load_held, regressions_dir, render_full_matrix, render_markdown, report_path,
    run_suite, theme_stress_dir,
};

fn core_report() -> (FidelityReport, Vec<String>) {
    let highlighter = highlighter();
    run_suite(&highlighter, &golden_dir()).expect("core fixtures load")
}

fn held() -> Vec<String> {
    load_held(&held_path()).expect("held.toml parses")
}

fn held_all() -> Vec<String> {
    load_held(&held_all_path()).expect("held-all.toml parses")
}

fn diffs_to_show() -> usize {
    std::env::var("IRO_GOLDEN_ALL_DIFFS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10)
}

fn describe_failures(report: &FidelityReport, grammars: &[&str], limit: usize) -> String {
    let mut out = String::new();
    for result in &report.results {
        if result.pass() || !grammars.contains(&result.grammar.as_str()) {
            continue;
        }
        let shown: Vec<String> = result
            .diffs
            .iter()
            .take(limit)
            .map(|d| d.to_string())
            .collect();
        out.push_str(&format!(
            "\n{} x {}: {} diffs\n{}\n",
            result.grammar,
            result.theme,
            result.diffs.len(),
            shown.join("\n")
        ));
    }
    out
}

/// Non-held failures and holds that now pass, for one report against one held list.
fn gate<'r>(report: &'r FidelityReport, held: &[String]) -> (Vec<&'r str>, Vec<String>) {
    let failing = report.failing_grammars();
    let regressions: Vec<&str> = failing
        .iter()
        .copied()
        .filter(|g| !held.iter().any(|h| h == g))
        .collect();
    let stale_holds: Vec<String> = held
        .iter()
        .filter(|h| !failing.contains(&h.as_str()))
        .cloned()
        .collect();
    (regressions, stale_holds)
}

/// Every core grammar not in `held.toml` must be byte-identical on every theme, and
/// every held grammar must still fail somewhere (otherwise un-hold it).
#[test]
fn core_gate() {
    let (report, _) = core_report();
    let (regressions, stale_holds) = gate(&report, &held());
    assert!(
        regressions.is_empty(),
        "non-held grammars are not identical: {regressions:?}{}",
        describe_failures(&report, &regressions, 10)
    );
    assert!(
        stale_holds.is_empty(),
        "held grammars now pass; remove them from held.toml: {stale_holds:?}"
    );
    println!(
        "core: {}/{} triples identical",
        report.global.pass, report.global.total
    );
}

/// The core set ships only with an empty held list.
#[test]
fn core_ships_green() {
    let held = held();
    let (report, _) = core_report();
    let core: Vec<&str> = report.by_grammar.keys().map(String::as_str).collect();
    let held_core: Vec<&String> = held.iter().filter(|h| core.contains(&h.as_str())).collect();
    assert!(
        held_core.is_empty(),
        "core grammars are held (fidelity < 100%): {held_core:?}"
    );
}

/// Every regression fixture must be byte-identical on every theme; there is no held list.
#[test]
fn regressions() {
    let highlighter = highlighter();
    let (report, _) =
        run_suite(&highlighter, &regressions_dir()).expect("regression fixtures load");
    let failing = report.failing_grammars();
    assert!(
        failing.is_empty(),
        "regression fixtures are not identical: {failing:?}{}",
        describe_failures(&report, &failing, diffs_to_show())
    );
    println!(
        "regressions: {}/{} triples identical",
        report.global.pass, report.global.total
    );
}

/// `FIDELITY.md` must match the current results byte for byte. Set
/// `IRO_WRITE_REPORT=1` to regenerate it. The full-matrix section needs the synced
/// `golden-all` fixtures; without them only the core section is checked.
#[test]
fn fidelity_report() {
    let (report, themes) = core_report();
    let mut markdown = render_markdown(&report, &themes);
    let all_dir = golden_all_dir();
    let has_all = all_dir.is_dir();
    if has_all {
        let highlighter = highlighter();
        let (all, all_themes) =
            run_suite(&highlighter, &all_dir).expect("golden-all fixtures load");
        markdown.push_str(&render_full_matrix(&all, &all_themes, &held_all()));
    }
    let path = report_path();
    if std::env::var_os("IRO_WRITE_REPORT").is_some() {
        assert!(
            has_all,
            "regenerating FIDELITY.md needs the golden-all fixtures (run sync-assets)"
        );
        fs::write(&path, &markdown).expect("write FIDELITY.md");
        println!("wrote {}", path.display());
        return;
    }
    let existing = fs::read_to_string(&path).unwrap_or_default();
    let core_only = |text: &str| {
        text.split(&format!("\n{FULL_MATRIX_HEADING}"))
            .next()
            .unwrap_or_default()
            .to_owned()
    };
    let (want, got) = if has_all {
        (existing.clone(), markdown.clone())
    } else {
        (core_only(&existing), core_only(&markdown))
    };
    assert!(
        want == got,
        "FIDELITY.md is stale or missing; run `IRO_WRITE_REPORT=1 cargo test -p irosashi-fidelity --test golden fidelity_report`"
    );
}

/// Any directory of vscode-textmate fixtures, named by `IRO_FIXTURE_DIR`: the mutation
/// run that Nuri's `tools/genfixtures/mutate.mjs` and `generate.mjs` write, or a
/// scratch set. Every fixture must be identical; failures are listed per sample.
#[test]
#[ignore]
fn fixture_dir() {
    let Some(dir) = std::env::var_os("IRO_FIXTURE_DIR") else {
        println!("IRO_FIXTURE_DIR not set; skipping");
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let fixtures = irosashi_fidelity::load_fixtures(&dir).expect("fixtures load");
    assert!(!fixtures.is_empty(), "no fixtures in {}", dir.display());
    let highlighter = highlighter();
    let limit = diffs_to_show();
    let mut failing = Vec::new();
    let mut triples = 0;
    for fixture in &fixtures {
        for theme in fixture.themes.keys() {
            triples += 1;
            let result = irosashi_fidelity::run_triple(&highlighter, fixture, theme);
            if result.pass() {
                continue;
            }
            let shown: Vec<String> = result
                .diffs
                .iter()
                .take(limit)
                .map(|d| d.to_string())
                .collect();
            println!(
                "\n{} {} x {theme}: {} diffs\n{}",
                fixture.grammar,
                fixture.sample,
                result.diffs.len(),
                shown.join("\n")
            );
            failing.push(format!("{}/{}", fixture.grammar, fixture.sample));
        }
    }
    println!(
        "fixture-dir: {}/{triples} triples identical",
        triples - failing.len()
    );
    assert!(failing.is_empty(), "not identical: {failing:?}");
}

/// The full 234-grammar matrix, gated by `held-all.toml`. Skips when the fixtures are
/// not synced. `IRO_GOLDEN_ALL_DIFFS=N` controls how many diffs are shown per failing
/// triple.
#[test]
#[ignore]
fn golden_all() {
    let dir = golden_all_dir();
    if !dir.is_dir() {
        // A release gate must not pass without having tested anything.
        assert!(
            std::env::var_os("IRO_REQUIRE_GOLDEN_ALL").is_none(),
            "golden-all not synced at {}; run `cargo run -p sync-assets`",
            dir.display()
        );
        println!("golden-all not synced at {}; skipping", dir.display());
        return;
    }
    let highlighter = highlighter();
    let (report, themes) = run_suite(&highlighter, &dir).expect("golden-all fixtures load");
    let failing = report.failing_grammars();
    println!(
        "golden-all: {}/{} triples identical, {}/{} grammars, themes {themes:?}",
        report.global.pass,
        report.global.total,
        report.by_grammar.len() - failing.len(),
        report.by_grammar.len()
    );
    println!("failing: {failing:?}");
    println!("{}", describe_failures(&report, &failing, diffs_to_show()));
    let (regressions, stale_holds) = gate(&report, &held_all());
    assert!(
        regressions.is_empty(),
        "non-held grammars are not identical: {regressions:?}"
    );
    assert!(
        stale_holds.is_empty(),
        "held grammars now pass; remove them from held-all.toml: {stale_holds:?}"
    );
}

/// Every bundled theme on TypeScript, Markdown and HTML, from fixtures generated locally
/// (26 MB, not committed; see `RELEASING.md`). Skips when they are missing, unless
/// `IRO_REQUIRE_GOLDEN_ALL` is set.
#[test]
#[ignore]
fn theme_stress() {
    let dir = theme_stress_dir();
    if !dir.is_dir() {
        assert!(
            std::env::var_os("IRO_REQUIRE_GOLDEN_ALL").is_none(),
            "theme-stress fixtures not generated at {}; see RELEASING.md",
            dir.display()
        );
        println!("theme-stress not generated at {}; skipping", dir.display());
        return;
    }
    let highlighter = highlighter();
    let (report, _) = run_suite(&highlighter, &dir).expect("theme-stress fixtures load");
    let failing_themes: Vec<&str> = report
        .by_theme
        .iter()
        .filter(|(_, score)| score.pass < score.total)
        .map(|(theme, _)| theme.as_str())
        .collect();
    println!(
        "theme-stress: {}/{} triples identical, {}/{} themes",
        report.global.pass,
        report.global.total,
        report.by_theme.len() - failing_themes.len(),
        report.by_theme.len()
    );
    println!("failing themes: {failing_themes:?}");
    let grammars = report.failing_grammars();
    println!("{}", describe_failures(&report, &grammars, diffs_to_show()));
    assert!(
        failing_themes.is_empty(),
        "themes not identical: {failing_themes:?}"
    );
}
