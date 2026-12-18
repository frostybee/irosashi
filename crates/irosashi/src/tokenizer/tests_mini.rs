//! Mechanism tests over the hand-built mini grammars. These assert properties of the
//! token stream (a scope appears on a given text, offsets reconstruct the line), not
//! exact vectors; exactness is checked by the fidelity fixtures.

use std::path::Path;
use std::sync::Arc;

use crate::grammar::Grammar;
use crate::token::Token;
use crate::tokenizer::{Session, TokenizeOptions, split_lines};

// `mini/` is overwritten by `tools/sync-assets`; grammars that exist only in this crate
// live in `mini-local/`, which the sync never touches.
fn session(name: &str) -> Session {
    let testdata = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata");
    let synced = testdata.join("mini").join(name);
    let path = if synced.is_file() {
        synced
    } else {
        testdata.join("mini-local").join(name)
    };
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let grammar = Arc::new(Grammar::parse(&bytes).expect("mini grammar parses"));
    Session::new(grammar, Arc::new(()))
}

struct Line<'a> {
    text: &'a str,
    tokens: Vec<Token>,
}

fn tokenize<'a>(session: &mut Session, code: &'a str) -> Vec<Line<'a>> {
    let result = session.tokenize(code, TokenizeOptions::default());
    assert!(
        result.diagnostics.is_empty(),
        "diagnostics: {:?}",
        result.diagnostics
    );
    let lines: Vec<Line<'a>> = split_lines(code)
        .into_iter()
        .zip(result.lines)
        .map(|(range, tokens)| Line {
            text: &code[range],
            tokens,
        })
        .collect();
    for line in &lines {
        assert_reconstructs(line);
    }
    lines
}

fn assert_reconstructs(line: &Line<'_>) {
    let mut pos = 0;
    for token in &line.tokens {
        assert_eq!(
            token.start, pos,
            "gap or overlap before {token:?} in {:?}",
            line.text
        );
        assert!(
            token.end > token.start,
            "empty token {token:?} in {:?}",
            line.text
        );
        assert!(line.text.is_char_boundary(token.start) && line.text.is_char_boundary(token.end));
        pos = token.end;
    }
    assert_eq!(pos, line.text.len(), "tokens do not cover {:?}", line.text);
}

fn scopes_of<'s>(session: &'s Session, line: &Line<'_>, text: &str) -> Vec<&'s str> {
    let token = line
        .tokens
        .iter()
        .find(|t| t.text(line.text) == text)
        .unwrap_or_else(|| panic!("no token with text {text:?} in {:?}", line.text));
    session.scope_names(token.scopes)
}

fn has_scope(session: &Session, line: &Line<'_>, scope: &str) -> bool {
    line.tokens
        .iter()
        .any(|t| session.scope_names(t.scopes).contains(&scope))
}

#[test]
fn match_only() {
    let mut s = session("match_only.json");
    let lines = tokenize(&mut s, "if x return 42");
    let l = &lines[0];
    assert_eq!(
        scopes_of(&s, l, "if"),
        ["source.test-match", "keyword.control.test"]
    );
    assert_eq!(
        scopes_of(&s, l, "x"),
        ["source.test-match", "variable.other.test"]
    );
    assert_eq!(
        scopes_of(&s, l, "42"),
        ["source.test-match", "constant.numeric.test"]
    );
    assert_eq!(scopes_of(&s, l, " "), ["source.test-match"]);
}

#[test]
fn begin_end_with_captures_and_nested_escape() {
    let mut s = session("begin_end.json");
    let lines = tokenize(&mut s, r#"say "hi\n there" now"#);
    let l = &lines[0];
    assert_eq!(
        scopes_of(&s, l, "say"),
        ["source.test-beginend", "variable.other.test"]
    );
    assert_eq!(
        scopes_of(&s, l, "hi"),
        ["source.test-beginend", "string.quoted.double.test"]
    );
    assert_eq!(
        scopes_of(&s, l, r"\n"),
        [
            "source.test-beginend",
            "string.quoted.double.test",
            "constant.character.escape.test"
        ]
    );
    let quotes: Vec<_> = l.tokens.iter().filter(|t| t.text(l.text) == "\"").collect();
    assert_eq!(quotes.len(), 2);
    assert_eq!(
        s.scope_names(quotes[0].scopes),
        [
            "source.test-beginend",
            "string.quoted.double.test",
            "punctuation.definition.string.begin.test"
        ]
    );
    assert_eq!(
        s.scope_names(quotes[1].scopes),
        [
            "source.test-beginend",
            "string.quoted.double.test",
            "punctuation.definition.string.end.test"
        ]
    );
}

#[test]
fn begin_end_spans_lines_and_state_carries() {
    let mut s = session("begin_end.json");
    let lines = tokenize(&mut s, "\"open\nstill\" done");
    assert!(has_scope(&s, &lines[1], "string.quoted.double.test"));
    assert_eq!(
        scopes_of(&s, &lines[1], "done"),
        ["source.test-beginend", "variable.other.test"]
    );
}

#[test]
fn begin_end_backref_end_uses_the_begin_quote() {
    let mut s = session("begin_end_backref.json");
    let lines = tokenize(&mut s, "'a\"b' x \"c'd\" y");
    let l = &lines[0];
    assert_eq!(
        scopes_of(&s, l, "a\"b"),
        ["source.test-backref", "string.quoted.test"]
    );
    assert_eq!(
        scopes_of(&s, l, "c'd"),
        ["source.test-backref", "string.quoted.test"]
    );
    assert_eq!(
        scopes_of(&s, l, "x"),
        ["source.test-backref", "variable.other.test"]
    );
    assert_eq!(
        scopes_of(&s, l, "y"),
        ["source.test-backref", "variable.other.test"]
    );
}

#[test]
fn g_anchor_matches_only_at_the_anchor_position() {
    let mut s = session("g_anchor.json");
    let lines = tokenize(&mut s, "- hello world");
    let l = &lines[0];
    assert_eq!(
        scopes_of(&s, l, "- "),
        [
            "source.test-ganchor",
            "meta.list.test",
            "punctuation.definition.list.test"
        ]
    );
    assert_eq!(
        scopes_of(&s, l, "hello"),
        [
            "source.test-ganchor",
            "meta.list.test",
            "entity.name.first-word.test"
        ]
    );
    assert_eq!(
        scopes_of(&s, l, "world"),
        [
            "source.test-ganchor",
            "meta.list.test",
            "variable.other.test"
        ]
    );
}

#[test]
fn begin_while_captured_eol_keeps_the_block_open() {
    let mut s = session("begin_while_eol.json");
    let lines = tokenize(&mut s, ">>>\n.one\n.two\nthree");
    assert_eq!(lines.len(), 4);
    assert!(has_scope(&s, &lines[1], "meta.block.test"));
    assert!(has_scope(&s, &lines[1], "inner.word.test"));
    assert!(has_scope(&s, &lines[2], "meta.block.test"));
    assert!(!has_scope(&s, &lines[3], "meta.block.test"));
    assert!(has_scope(&s, &lines[3], "other.word.test"));
}

#[test]
fn begin_while_without_captured_eol_pops_on_next_line() {
    let mut s = session("begin_while_no_eol.json");
    let lines = tokenize(&mut s, "<<< x\n.one");
    assert!(has_scope(&s, &lines[0], "meta.block.test"));
    assert!(!has_scope(&s, &lines[1], "meta.block.test"));
}

#[test]
fn injection_self_adds_patterns_to_root() {
    let mut s = session("injection_self.json");
    let lines = tokenize(&mut s, "if # note else");
    let l = &lines[0];
    assert_eq!(
        scopes_of(&s, l, "if"),
        ["source.test-injection", "keyword.test"]
    );
    assert_eq!(
        scopes_of(&s, l, "# note else"),
        ["source.test-injection", "comment.line.test"]
    );
}

#[test]
fn injection_begin_end_rule() {
    let mut s = session("injection_begin_end.json");
    let lines = tokenize(&mut s, "a {12 b} c");
    let l = &lines[0];
    assert_eq!(
        scopes_of(&s, l, "a"),
        ["source.test-injection-be", "word.test"]
    );
    assert_eq!(
        scopes_of(&s, l, "12"),
        [
            "source.test-injection-be",
            "block.injected.test",
            "number.injected.test"
        ]
    );
    assert_eq!(
        scopes_of(&s, l, "{"),
        ["source.test-injection-be", "block.injected.test"]
    );
    assert_eq!(
        scopes_of(&s, l, "c"),
        ["source.test-injection-be", "word.test"]
    );
}

#[test]
fn injection_negation_excludes_comments() {
    let mut s = session("injection_negation.json");
    let lines = tokenize(&mut s, "if 42 // 43");
    let l = &lines[0];
    assert_eq!(
        scopes_of(&s, l, "42"),
        ["source.test-negation", "injected.number.test"]
    );
    let injected_inside_comment = l.tokens.iter().any(|t| {
        let names = s.scope_names(t.scopes);
        names.contains(&"comment.line.test") && names.contains(&"injected.number.test")
    });
    assert!(!injected_inside_comment);
    assert_eq!(
        scopes_of(&s, l, " 43"),
        ["source.test-negation", "comment.line.test"]
    );
}

#[test]
fn injection_priority_left_wins_ties() {
    let mut s = session("injection_priority_left.json");
    let lines = tokenize(&mut s, "abc");
    assert_eq!(
        scopes_of(&s, &lines[0], "abc"),
        ["source.test-priority-left", "injected.word.test"]
    );
}

#[test]
fn injection_priority_right_loses_ties() {
    let mut s = session("injection_priority_right.json");
    let lines = tokenize(&mut s, "abc");
    assert_eq!(
        scopes_of(&s, &lines[0], "abc"),
        ["source.test-priority-right", "word.test"]
    );
}

#[test]
fn injection_order_plain_is_tried_before_right() {
    let mut s = session("injection_order_right_before_plain.json");
    let lines = tokenize(&mut s, "abc");
    assert_eq!(
        scopes_of(&s, &lines[0], "abc"),
        ["source.test-order", "plain.word.test"]
    );
}

#[test]
fn injection_star_selector_matches_every_stack() {
    let mut s = session("injection_star_selector.json");
    let lines = tokenize(&mut s, "abc");
    assert_eq!(
        scopes_of(&s, &lines[0], "abc"),
        ["source.test-star", "injected.word.test"]
    );
}

#[test]
fn empty_begin_pattern_opens_a_rule() {
    let mut s = session("begin_empty.json");
    let lines = tokenize(&mut s, "if abc");
    assert_eq!(
        scopes_of(&s, &lines[0], "abc"),
        [
            "source.test-begin-empty",
            "meta.flow.test",
            "embedded.test",
            "word.test"
        ]
    );
}

/// Token texts with their scopes below the root, as `text:scope scope`, `-` for none.
fn render(session: &Session, line: &Line<'_>) -> Vec<String> {
    line.tokens
        .iter()
        .map(|t| {
            let scopes = session.scope_names(t.scopes);
            let below = if scopes.len() > 1 {
                scopes[1..].join(" ")
            } else {
                "-".to_owned()
            };
            format!("{}:{below}", t.text(line.text))
        })
        .collect()
}

// Expected tokens are vscode-textmate's own output for this grammar and input.
#[test]
fn rules_outside_pattern_lists_dispatch_as_vscode_textmate() {
    let mut s = session("rule_dispatch.json");
    let lines = tokenize(&mut s, "m w b( w ) z q\nl( m w y z )");
    // Outside a `patterns` list, `match`, `begin` and a `patterns` key win over
    // `include`, and an include resolves in the rule's own repository first.
    assert_eq!(
        render(&s, &lines[0]),
        [
            "m:entry.match.test",
            " :-",
            "w:plain.word.test",
            " :-",
            "b(:entry.begin.test",
            " w :entry.begin.test",
            "):entry.begin.test",
            " z :-",
            "q:local.q.test"
        ]
    );
    // Inside a `patterns` list the include wins; an injection rule is outside one.
    assert_eq!(
        render(&s, &lines[1]),
        [
            "l(:list.test",
            " m :list.test",
            "w:list.test word.test",
            " :list.test",
            "y:list.test inj.y.test",
            " z :list.test",
            "):list.test"
        ]
    );
}

// Expected tokens are vscode-textmate's own output for this grammar and input.
#[test]
fn popping_a_rule_restores_the_anchor_of_its_parent() {
    let mut s = session("anchor_restore.json");
    let lines = tokenize(&mut s, "aa] x\naab x\naa x");
    assert_eq!(
        render(&s, &lines[0]),
        ["aa:outer.test inner.test", "] :-", "x:x.test"]
    );
    assert_eq!(
        render(&s, &lines[1]),
        [
            "aa:outer.test inner.test",
            "b:outer.test inner.test b.test",
            " :-",
            "x:x.test"
        ]
    );
    assert_eq!(
        render(&s, &lines[2]),
        ["aa :outer.test inner.test", "x:x.test"]
    );
}

// Expected tokens are vscode-textmate's own output for this grammar and input.
#[test]
fn a_retokenized_capture_ends_where_the_capture_ends() {
    let mut s = session("capture_line_end.json");
    let lines = tokenize(&mut s, "k 'ab'\nn 'ab'\nk 'ab' z");
    let quote = "':string.test punctuation.begin.test";
    let close = "':string.test punctuation.end.test";
    // No newline follows the capture, so the end pattern's lookahead fails.
    assert_eq!(
        render(&s, &lines[0]),
        ["k:k.test", " :-", quote, "ab':string.test"]
    );
    // A capture that takes the newline keeps it.
    assert_eq!(
        render(&s, &lines[1]),
        ["n:n.test", " :-", quote, "ab:string.test", close]
    );
    assert_eq!(
        render(&s, &lines[2]),
        ["k:k.test", " :-", quote, "ab:string.test", close, " z:-"]
    );
}

// Expected tokens are vscode-textmate's own output for this grammar and input.
#[test]
fn injections_apply_inside_a_retokenized_capture() {
    let mut s = session("capture_injection.json");
    let lines = tokenize(&mut s, "k wzy\nzy");
    assert_eq!(
        render(&s, &lines[0]),
        [
            "k:k.test",
            " :rest.test",
            "w:rest.test w.test",
            "z:rest.test z.injected",
            "y:rest.test y.injected"
        ]
    );
    assert_eq!(render(&s, &lines[1]), ["z:z.injected", "y:-"]);
}

// Expected tokens are vscode-textmate's own output for this grammar and input.
#[test]
fn capture_edge_cases_follow_vscode_textmate() {
    let mut s = session("capture_edge.json");
    let lines = tokenize(&mut s, "q ab <x>\ncdc efe q");
    // A capture written as a string has no name; `\A` matches in a capture
    // retokenized at the start of the first line.
    assert_eq!(
        render(&s, &lines[0]),
        [
            "q:first.q",
            " :-",
            "a:-",
            "b:obj.name",
            " :-",
            "<:meta.angle",
            "x:meta.angle",
            ">:meta.angle end.obj"
        ]
    );
    // An empty `patterns` list still retokenizes the capture, which hides the
    // nested capture; `\A` does not match on a later line.
    assert_eq!(
        render(&s, &lines[1]),
        [
            "cdc:outer.name",
            " :-",
            "e:outer2.name",
            "f:outer2.name inner2.name",
            "e:outer2.name",
            " :-",
            "q:other.q"
        ]
    );
    let mut s = session("capture_edge.json");
    let lines = tokenize(&mut s, "zq");
    assert_eq!(render(&s, &lines[0]), ["z:-", "q:other.q"]);
}

// Expected scopes are vscode-textmate's own output for this grammar and input.
#[test]
fn includes_resolve_in_the_repository_chain_of_the_first_visit() {
    let mut s = session("repository_binding.json");
    let code = "s( x )\nu( q )\nr( x )\nl( x )\nb( x )\nc[xx]\nd[xx]\ni( x )";
    let lines = tokenize(&mut s, code);
    let root = "source.test-binding";
    for (line, text, scopes) in [
        // Written at the top level, first reached through a collection whose
        // repository shadows `word`.
        (0, "x", vec!["shared.test", "nested.word.test"]),
        // The key exists only in that collection's repository.
        (1, "q", vec!["user.test", "nested.only.test"]),
        // First reached from the root, so a later include from a collection with
        // its own `word` does not rebind it.
        (2, "x", vec!["rootfirst.test", "top.word.test"]),
        (3, "x", vec!["late.test", "late.word.test"]),
        // A `repository` on a begin rule is ignored.
        (4, "x", vec!["beginrepo.test", "top.word.test"]),
        // Capture patterns follow the chain of the rule they belong to.
        (5, "x", vec!["nestedcapture.test", "nested.word.test"]),
        (6, "x", vec!["rootcapture.test", "top.word.test"]),
        // Injections are compiled against the top-level repository.
        (7, "x", vec!["meta.injected.test", "top.word.test"]),
    ] {
        let mut want = vec![root];
        want.extend(scopes);
        assert_eq!(scopes_of(&s, &lines[line], text), want, "line {line}");
    }
}

// Expected scopes are vscode-textmate's own output for this grammar and input.
#[test]
fn empty_rules_count_as_present_children() {
    let mut s = session("empty_rules.json");
    let code = "a( x ) y\nb( x ) y\nc( x ) y\nd( x ) y\ne( x ) y\nfff y\ng( x ) y\nh( x ) y\nz";
    let lines = tokenize(&mut s, code);
    let root = "source.test-empty-rules";
    for (line, open, scope) in [
        (0, "a(", "kept.empty-object.test"),
        (1, "b(", "kept.empty-repository-entry.test"),
        (3, "d(", "kept.empty-match.test"),
        (4, "e(", "kept.name-only.test"),
        (6, "g(", "begin.beside-empty-match.test"),
        (7, "h(", "begin-end.beside-empty-while.test"),
    ] {
        let l = &lines[line];
        let texts: Vec<&str> = l.tokens.iter().map(|t| t.text(l.text)).collect();
        assert_eq!(texts, [open, " x ", ")", " y"], "line {line}");
        for inside in [open, " x ", ")"] {
            assert_eq!(scopes_of(&s, l, inside), [root, scope], "line {line}");
        }
        assert_eq!(scopes_of(&s, l, " y"), [root], "line {line}");
    }
    // A begin rule whose only child is a missing include is still removed.
    assert_eq!(lines[2].tokens.len(), 1);
    assert_eq!(scopes_of(&s, &lines[2], "c( x ) y"), [root]);
    assert_eq!(
        scopes_of(&s, &lines[5], "fff"),
        [root, "match.beside-empty-include.test"]
    );
    // An empty `while` leaves a begin/end rule, which is closed by the last line.
    assert_eq!(scopes_of(&s, &lines[8], "z"), [root]);
}

#[test]
fn z_anchor_never_ends_a_rule_on_a_line_with_a_newline() {
    let mut s = session("z_anchor.json");
    let lines = tokenize(&mut s, "open\nabc\nxyz");
    for (line, word) in [(1, "abc"), (2, "xyz")] {
        assert_eq!(
            scopes_of(&s, &lines[line], word),
            ["source.test-z-anchor", "block.test", "word.test"]
        );
    }
}

#[test]
fn overlapping_captures_split_around_sub_captures() {
    let mut s = session("overlapping_captures.json");
    let lines = tokenize(&mut s, "fn main(a, b)");
    let l = &lines[0];
    let root = "source.test-captures";
    assert_eq!(
        scopes_of(&s, l, "fn"),
        [root, "meta.function.test", "keyword.function.test"]
    );
    assert_eq!(scopes_of(&s, l, " "), [root, "meta.function.test"]);
    assert_eq!(
        scopes_of(&s, l, "main"),
        [root, "meta.function.test", "entity.name.function.test"]
    );
    assert_eq!(
        scopes_of(&s, l, "(a, b)"),
        [root, "meta.function.test", "meta.parameters.test"]
    );

    let lines = tokenize(&mut s, "let x = 5");
    let l = &lines[0];
    assert_eq!(
        scopes_of(&s, l, "let"),
        [root, "meta.assignment.test", "storage.type.test"]
    );
    assert_eq!(
        scopes_of(&s, l, "x"),
        [root, "meta.assignment.test", "variable.name.test"]
    );
    assert_eq!(scopes_of(&s, l, " = "), [root, "meta.assignment.test"]);
    assert_eq!(
        scopes_of(&s, l, "5"),
        [root, "meta.assignment.test", "variable.value.test"]
    );
}

#[test]
fn non_ascii_offsets_are_bytes_on_char_boundaries() {
    let mut s = session("begin_end.json");
    let code = "héllo \"日本語 😀\" wörld";
    let lines = tokenize(&mut s, code);
    let l = &lines[0];
    assert_eq!(
        scopes_of(&s, l, "héllo"),
        ["source.test-beginend", "variable.other.test"]
    );
    assert_eq!(
        scopes_of(&s, l, "日本語 😀"),
        ["source.test-beginend", "string.quoted.double.test"]
    );
    assert_eq!(
        scopes_of(&s, l, "wörld"),
        ["source.test-beginend", "variable.other.test"]
    );
    let string = l
        .tokens
        .iter()
        .find(|t| t.text(l.text) == "日本語 😀")
        .unwrap();
    assert_eq!((string.start, string.end), (8, 22));
}

#[test]
fn tokenize_line_api_matches_whole_buffer() {
    let mut s = session("begin_end.json");
    let code = "a \"b\nc\" d";
    let whole = s.tokenize(code, TokenizeOptions::default());
    let mut state = s.initial_state();
    let mut per_line = Vec::new();
    for (i, range) in split_lines(code).into_iter().enumerate() {
        let r = s.tokenize_line(&code[range], &state, i == 0, TokenizeOptions::default());
        per_line.push(r.tokens);
        state = r.state;
    }
    assert_eq!(whole.lines, per_line);
    assert_eq!(state, s.initial_state());
}
