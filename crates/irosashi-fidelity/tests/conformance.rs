//! vscode-textmate's own tokenizer test cases (`first-mate`, `suite1` and the while
//! tests), with expected tokens produced by running vscode-textmate over them. Each
//! test brings its own grammars, so it gets its own registry.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use irosashi::{Registry, RegistryBuilder, Session, TokenizeOptions};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Suite {
    grammars: BTreeMap<String, Value>,
    tests: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    desc: String,
    #[serde(rename = "scopeName")]
    scope_name: String,
    grammars: Vec<String>,
    injections: Vec<String>,
    lines: Vec<Line>,
}

#[derive(Deserialize)]
struct Line {
    line: String,
    tokens: Vec<Expected>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
struct Expected {
    start: usize,
    end: usize,
    scopes: Vec<String>,
}

/// Tests that are known to differ, with the reason. A held test that passes fails
/// the suite, so the list cannot go stale.
const HELD: &[(&str, &str, &str)] = &[(
    "suite1",
    "Issue #239 Wrong backreference escaping",
    "the reference escapes fewer characters in a substituted back-reference than Shiki's \
     fork of vscode-textmate does; which of the two to follow is an open decision",
)];

fn load(name: &str) -> Suite {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("testdata/conformance")
        .join(format!("{name}.json"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_slice(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A registry holding the test's grammars. The test names the grammars that are
/// injected into its own grammar; the engine reads that from `injectTo`.
fn registry(suite: &Suite, case: &Case) -> Result<Registry, String> {
    // A later grammar with the same scope name replaces an earlier one.
    let mut by_scope: BTreeMap<String, Value> = BTreeMap::new();
    for path in &case.grammars {
        let grammar = suite.grammars[path].clone();
        let scope = grammar["scopeName"].as_str().unwrap_or_default().to_owned();
        by_scope.insert(scope, grammar);
    }
    let mut builder = RegistryBuilder::without_bundled_assets();
    for (index, (scope, mut grammar)) in by_scope.into_iter().enumerate() {
        if case.injections.contains(&scope) {
            grammar["injectTo"] = Value::from(vec![case.scope_name.clone()]);
        }
        let json = serde_json::to_vec(&grammar).map_err(|e| e.to_string())?;
        builder = builder
            .grammar(&format!("g{index}"), json)
            .map_err(|e| e.to_string())?;
    }
    builder.build().map_err(|e| e.to_string())
}

fn run_case(suite: &Suite, case: &Case) -> Result<(), String> {
    let registry = Arc::new(registry(suite, case)?);
    let grammar = registry
        .grammar_by_scope(&case.scope_name)
        .map_err(|e| e.to_string())?;
    let mut session = Session::new(grammar, registry);
    let mut state = session.initial_state();
    for (index, line) in case.lines.iter().enumerate() {
        let result =
            session.tokenize_line(&line.line, &state, index == 0, TokenizeOptions::default());
        if let Some(diagnostic) = result.diagnostic {
            return Err(format!("line {index} {:?}: {diagnostic:?}", line.line));
        }
        let actual: Vec<Expected> = result
            .tokens
            .iter()
            .map(|token| Expected {
                start: token.start,
                end: token.end,
                scopes: session.scopes_vec(token.scopes),
            })
            .collect();
        if actual != line.tokens {
            let at = actual
                .iter()
                .zip(&line.tokens)
                .position(|(a, e)| a != e)
                .unwrap_or(actual.len().min(line.tokens.len()));
            return Err(format!(
                "line {index} {:?}, token {at}\n  want {:?}\n  got  {:?}",
                line.line,
                line.tokens.get(at),
                actual.get(at)
            ));
        }
        state = result.state;
    }
    Ok(())
}

fn run_suite(name: &str) {
    let suite = load(name);
    let mut failures = Vec::new();
    let mut stale = Vec::new();
    let mut passed = 0;
    for case in &suite.tests {
        let held = HELD
            .iter()
            .any(|(suite_name, desc, _)| *suite_name == name && *desc == case.desc);
        match run_case(&suite, case) {
            Ok(()) if held => stale.push(case.desc.clone()),
            Ok(()) => passed += 1,
            Err(_) if held => {}
            Err(message) => failures.push(format!("{}: {message}", case.desc)),
        }
    }
    println!("{name}: {passed}/{} tests identical", suite.tests.len());
    assert!(
        failures.is_empty(),
        "{name}: {} of {} tests differ from vscode-textmate:\n{}",
        failures.len(),
        suite.tests.len(),
        failures.join("\n")
    );
    assert!(
        stale.is_empty(),
        "{name}: held tests now pass; remove them from HELD: {stale:?}"
    );
}

#[test]
fn first_mate() {
    run_suite("first-mate");
}

#[test]
fn suite1() {
    run_suite("suite1");
}

#[test]
fn while_rules() {
    run_suite("while");
}
