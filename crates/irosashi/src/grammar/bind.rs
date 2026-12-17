//! Repository binding: which repositories a rule's `#name` includes are looked up in.

use crate::grammar::rules::{Captures, Include, ROOT_RULE_ID, Repository, Rule, RuleId};

/// Binds every rule to the repository chain vscode-textmate would compile it with.
///
/// vscode-textmate compiles a rule once, the first time a depth-first walk from the
/// grammar root reaches it, and resolves the `#name` includes inside it against the
/// repositories in force on that visit. A rule written at the top level but first
/// reached through a collection with its own repository therefore sees that
/// collection's keys, shadowing included.
///
/// `enclosing` comes in holding the lexical chain (the nearest collection with a
/// repository around each rule) and leaves holding the chain of the first visit. The
/// walk starts at the root, continues with the injections in order, and then with the
/// top-level repository entries nothing has reached yet (they can only be reached
/// from another grammar, which starts at the top-level repository). A rule no walk
/// reaches keeps its lexical chain.
pub(crate) fn bind_repositories(
    rules: &[Rule],
    enclosing: &mut [Option<RuleId>],
    repository: &Repository,
    injections: impl Iterator<Item = RuleId>,
) {
    let mut visited = vec![false; rules.len()];
    // The walk is depth-first in pattern order. Items are popped in that order, so the
    // children of a rule are pushed last to first.
    let mut stack: Vec<(RuleId, Option<RuleId>)> = Vec::new();
    let mut children: Vec<(RuleId, Option<RuleId>)> = Vec::new();

    let mut starts = vec![ROOT_RULE_ID];
    starts.extend(injections);
    let mut keys: Vec<(&String, &RuleId)> = repository.0.iter().collect();
    keys.sort_by(|a, b| a.0.cmp(b.0));
    starts.extend(keys.into_iter().map(|(_, id)| *id));

    for start in starts {
        stack.push((start, None));
        while let Some((id, inner)) = stack.pop() {
            let Some(seen) = visited.get_mut(id.index()) else {
                continue;
            };
            if *seen {
                continue;
            }
            *seen = true;
            enclosing[id.index()] = inner;

            children.clear();
            match &rules[id.index()] {
                Rule::Match { captures, .. } => capture_rules(captures, inner, &mut children),
                Rule::BeginEnd {
                    begin_captures,
                    end_captures,
                    patterns,
                    ..
                } => {
                    capture_rules(begin_captures, inner, &mut children);
                    capture_rules(end_captures, inner, &mut children);
                    children.extend(patterns.iter().map(|&child| (child, inner)));
                }
                Rule::BeginWhile {
                    begin_captures,
                    while_captures,
                    patterns,
                    ..
                } => {
                    capture_rules(begin_captures, inner, &mut children);
                    capture_rules(while_captures, inner, &mut children);
                    children.extend(patterns.iter().map(|&child| (child, inner)));
                }
                Rule::Collection {
                    patterns,
                    repository: local,
                } => {
                    let inner = if local.is_some() { Some(id) } else { inner };
                    children.extend(patterns.iter().map(|&child| (child, inner)));
                }
                // The target is compiled with the includer's chain, not with the one
                // around its own definition.
                Rule::Include(Include::Local(key)) => {
                    if let Some(target) = lookup(rules, enclosing, repository, inner, key) {
                        children.push((target, inner));
                    }
                }
                Rule::Include(_) | Rule::Noop => {}
            }
            stack.extend(children.drain(..).rev());
        }
    }
}

fn capture_rules(
    captures: &Captures,
    inner: Option<RuleId>,
    out: &mut Vec<(RuleId, Option<RuleId>)>,
) {
    out.extend(
        captures
            .0
            .iter()
            .flatten()
            .filter_map(|capture| capture.patterns)
            .map(|patterns| (patterns, inner)),
    );
}

/// Looks `key` up in the chain that starts at `inner`, innermost repository first.
fn lookup(
    rules: &[Rule],
    enclosing: &[Option<RuleId>],
    repository: &Repository,
    inner: Option<RuleId>,
    key: &str,
) -> Option<RuleId> {
    let mut current = inner;
    // A chain cannot be longer than the rule list; the bound guards a malformed one.
    for _ in 0..=rules.len() {
        let Some(collection) = current else {
            break;
        };
        if let Rule::Collection {
            repository: Some(local),
            ..
        } = &rules[collection.index()]
            && let Some(found) = local.get(key)
        {
            return Some(found);
        }
        current = enclosing[collection.index()];
    }
    repository.get(key)
}
