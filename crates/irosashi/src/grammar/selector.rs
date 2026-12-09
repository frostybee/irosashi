use serde::{Deserialize, Serialize};

/// How an injection that matches at the same position as a grammar rule is ranked.
/// Ordered so that `Left < None < Right` mirrors vscode-textmate's `-1, 0, 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Priority {
    /// `L:` the injection wins ties.
    Left,
    None,
    /// `R:` the grammar wins ties.
    Right,
}

/// A parsed injection selector, read and evaluated as vscode-textmate's `createMatchers`
/// does with `nameMatcher`.
///
/// Grammar: `selector = composite (',' composite)*`, `composite = priority? operand*`,
/// `operand = '-' operand? | '(' conjunction (('|' | ',')+ conjunction)* ')'? | name+`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selector {
    pub composites: Vec<Composite>,
}

/// One comma-separated part of a selector: every operand must match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Composite {
    pub priority: Priority,
    pub operands: Vec<Operand>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Operand {
    /// Consecutive scope names, matched as an ordered subsequence of the stack.
    Names(Vec<String>),
    /// `-` and the operand after it, if any.
    Not(Option<Box<Operand>>),
    /// A parenthesized group: one of its conjunctions must match.
    Or(Vec<Vec<Operand>>),
}

/// Group and negation nesting deeper than this parses as a missing operand, so a hostile
/// selector cannot overflow the stack.
const MAX_DEPTH: usize = 64;

impl Selector {
    /// Lenient and infallible: bytes outside the token set are skipped and unterminated
    /// groups are tolerated.
    pub fn parse(input: &str) -> Self {
        let mut parser = Parser {
            tokens: tokenize(input),
            pos: 0,
            depth: 0,
        };
        parser.parse_selector()
    }

    /// The best (lowest) priority among the composites matching `scopes` (outermost
    /// first). vscode-textmate makes every composite its own injection and sorts them
    /// by priority, so the best matching composite decides where the rule is tried.
    pub fn matches(&self, scopes: &[&str]) -> Option<Priority> {
        self.composites
            .iter()
            .filter(|composite| all_match(&composite.operands, scopes))
            .map(|composite| composite.priority)
            .min()
    }
}

impl Operand {
    fn matches(&self, scopes: &[&str]) -> bool {
        match self {
            Operand::Names(names) => names_match(names, scopes),
            // A `-` with nothing after it never matches.
            Operand::Not(None) => false,
            Operand::Not(Some(operand)) => !operand.matches(scopes),
            Operand::Or(conjunctions) => conjunctions
                .iter()
                .any(|conjunction| all_match(conjunction, scopes)),
        }
    }
}

/// vscode-textmate evaluates a conjunction with `every`, so one without operands (`L:*`,
/// where `*` is not a token) matches every stack.
fn all_match(operands: &[Operand], scopes: &[&str]) -> bool {
    operands.iter().all(|operand| operand.matches(scopes))
}

/// `names` in order as a subsequence of `scopes`, outermost first.
fn names_match(names: &[String], scopes: &[&str]) -> bool {
    let mut rest = scopes.iter();
    names
        .iter()
        .all(|name| rest.any(|scope| scope_matches(name, scope)))
}

/// `selector` is `scope` or a prefix of it ending at a dot boundary.
fn scope_matches(selector: &str, scope: &str) -> bool {
    match scope.strip_prefix(selector) {
        Some(rest) => !scope.is_empty() && (rest.is_empty() || rest.starts_with('.')),
        None => false,
    }
}

fn is_name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':')
}

/// The tokens of `/([LR]:|[\w\.:][\w\.:\-]*|[\,\|\-\(\)])/g`, with JavaScript's
/// ASCII `\w`. Bytes no alternative matches at are skipped.
fn tokenize(input: &str) -> Vec<&str> {
    let bytes = input.as_bytes();
    let mut tokens = Vec::new();
    let mut pos = 0;
    while pos < bytes.len() {
        let b = bytes[pos];
        let len = if matches!(b, b'L' | b'R') && bytes.get(pos + 1) == Some(&b':') {
            2
        } else if is_name_byte(b) {
            1 + bytes[pos + 1..]
                .iter()
                .take_while(|&&b| is_name_byte(b) || b == b'-')
                .count()
        } else if matches!(b, b',' | b'|' | b'-' | b'(' | b')') {
            1
        } else {
            pos += 1;
            continue;
        };
        tokens.push(&input[pos..pos + len]);
        pos += len;
    }
    tokens
}

/// `isIdentifier`: any token with a word character, dot or colon, which includes `L:`
/// and `R:` when they are not at the start of a composite.
fn is_name(token: &str) -> bool {
    token.bytes().any(is_name_byte)
}

struct Parser<'a> {
    tokens: Vec<&'a str>,
    pos: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn token(&self) -> Option<&'a str> {
        self.tokens.get(self.pos).copied()
    }

    fn advance(&mut self) {
        self.pos += 1;
    }

    fn parse_selector(&mut self) -> Selector {
        let mut composites = Vec::new();
        while let Some(token) = self.token() {
            // Any two-byte token ending in `:` is a priority; letters other than L and
            // R give none.
            let priority = if token.len() == 2 && token.ends_with(':') {
                self.advance();
                match token {
                    "L:" => Priority::Left,
                    "R:" => Priority::Right,
                    _ => Priority::None,
                }
            } else {
                Priority::None
            };
            let operands = self.parse_conjunction();
            composites.push(Composite { priority, operands });
            if self.token() != Some(",") {
                break;
            }
            self.advance();
        }
        Selector { composites }
    }

    fn parse_conjunction(&mut self) -> Vec<Operand> {
        let mut operands = Vec::new();
        while let Some(operand) = self.parse_operand() {
            operands.push(operand);
        }
        operands
    }

    fn parse_operand(&mut self) -> Option<Operand> {
        let token = self.token()?;
        if (token == "-" || token == "(") && self.depth >= MAX_DEPTH {
            return None;
        }
        if token == "-" {
            self.advance();
            self.depth += 1;
            let negated = self.parse_operand().map(Box::new);
            self.depth -= 1;
            return Some(Operand::Not(negated));
        }
        if token == "(" {
            self.advance();
            self.depth += 1;
            let group = self.parse_inner_expression();
            self.depth -= 1;
            if self.token() == Some(")") {
                self.advance();
            }
            return Some(group);
        }
        if is_name(token) {
            let mut names = Vec::new();
            while let Some(token) = self.token().filter(|t| is_name(t)) {
                names.push(token.to_owned());
                self.advance();
            }
            return Some(Operand::Names(names));
        }
        None
    }

    fn parse_inner_expression(&mut self) -> Operand {
        let mut conjunctions = vec![self.parse_conjunction()];
        while matches!(self.token(), Some("|" | ",")) {
            while matches!(self.token(), Some("|" | ",")) {
                self.advance();
            }
            conjunctions.push(self.parse_conjunction());
        }
        Operand::Or(conjunctions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Operand {
        Operand::Names(list.iter().map(|s| (*s).to_owned()).collect())
    }

    fn not(operand: Operand) -> Operand {
        Operand::Not(Some(Box::new(operand)))
    }

    #[test]
    fn tokenizer_mirrors_the_vscode_textmate_regex() {
        assert_eq!(
            tokenize("L:source.ts#meta.decorator.ts -comment"),
            ["L:", "source.ts", "meta.decorator.ts", "-", "comment"]
        );
        assert_eq!(
            tokenize("meta.tag-name -a_b.c"),
            ["meta.tag-name", "-", "a_b.c"]
        );
        assert_eq!(tokenize("xL:a R:b"), ["xL:a", "R:", "b"]);
        assert_eq!(tokenize("é.ü -(x*"), [".", "-", "(", "x"]);
        assert!(tokenize("* !").is_empty());
    }

    #[test]
    fn parses_priority_prefixes() {
        let selector = Selector::parse("L:source.js");
        assert_eq!(
            selector.composites,
            [Composite {
                priority: Priority::Left,
                operands: vec![names(&["source.js"])],
            }]
        );
        assert_eq!(
            Selector::parse("R:source.python").composites[0].priority,
            Priority::Right
        );
        assert_eq!(
            Selector::parse("source.python").composites[0].priority,
            Priority::None
        );
        // Any two-byte token ending in `:` is taken as a priority, unknown ones as none.
        let unknown = Selector::parse("x: a");
        assert_eq!(unknown.composites[0].priority, Priority::None);
        assert_eq!(unknown.composites[0].operands, [names(&["a"])]);
    }

    #[test]
    fn consecutive_names_are_one_operand() {
        let selector = Selector::parse("L:source.ts#meta.decorator.ts -comment");
        assert_eq!(
            selector.composites[0].operands,
            [
                names(&["source.ts", "meta.decorator.ts"]),
                not(names(&["comment"]))
            ]
        );
        assert_eq!(
            selector.matches(&["source.ts.ng", "meta.decorator.ts", "meta.objectliteral.ts"]),
            Some(Priority::Left)
        );
        assert!(
            selector
                .matches(&["source.ts.ng", "meta.decorator.ts", "comment.line"])
                .is_none()
        );
        // `L:` after the first token is a name like any other.
        let selector = Selector::parse("a L: b");
        assert_eq!(selector.composites[0].operands, [names(&["a", "L:", "b"])]);
        assert!(selector.matches(&["a", "L:", "b"]).is_some());
        assert!(selector.matches(&["a", "b"]).is_none());
    }

    #[test]
    fn parses_negation_commas_and_groups() {
        assert_eq!(
            Selector::parse("L:source.ts, L:source.js, L:source.coffee")
                .composites
                .len(),
            3
        );
        let selector = Selector::parse(
            "L:(meta.script.svelte | meta.style.svelte) (meta.lang.ts | meta.lang.typescript) - (meta source)",
        );
        assert_eq!(
            selector.composites[0].operands,
            [
                Operand::Or(vec![
                    vec![names(&["meta.script.svelte"])],
                    vec![names(&["meta.style.svelte"])]
                ]),
                Operand::Or(vec![
                    vec![names(&["meta.lang.ts"])],
                    vec![names(&["meta.lang.typescript"])]
                ]),
                not(Operand::Or(vec![vec![names(&["meta", "source"])]])),
            ]
        );
        // Inside a group, runs of `|` and `,` separate alternatives.
        assert_eq!(
            Selector::parse("(a, | b)").composites[0].operands,
            [Operand::Or(vec![vec![names(&["a"])], vec![names(&["b"])]])]
        );
    }

    #[test]
    fn negation_takes_the_whole_next_operand() {
        // `-a b` negates the run `a b`, not just `a`.
        let selector = Selector::parse("x -a b");
        assert_eq!(
            selector.composites[0].operands,
            [names(&["x"]), not(names(&["a", "b"]))]
        );
        assert!(selector.matches(&["x", "a"]).is_some());
        assert!(selector.matches(&["x", "b"]).is_some());
        assert!(selector.matches(&["x", "a", "b"]).is_none());
        assert!(Selector::parse("x - - a").matches(&["x", "a"]).is_some());
        assert!(Selector::parse("x - - a").matches(&["x"]).is_none());
    }

    #[test]
    fn tolerates_garbage_without_hanging() {
        let selector = Selector::parse("!!! ((( L: , | ) source.js");
        assert!(!selector.composites.is_empty());
        assert!(Selector::parse("").composites.is_empty());
        assert_eq!(Selector::parse("").matches(&["source.js"]), None);
        Selector::parse("é.ü -(x");
    }

    #[test]
    fn deep_nesting_is_capped_without_overflow() {
        for input in [
            "(".repeat(10_000),
            "-".repeat(10_000),
            format!("{}a{}", "(".repeat(10_000), ")".repeat(10_000)),
            format!("{}a", "-(".repeat(10_000)),
        ] {
            let selector = Selector::parse(&input);
            let _ = selector.matches(&["a", "b"]);
        }
        let nested = format!("{}a{}", "(".repeat(60), ")".repeat(60));
        assert!(Selector::parse(&nested).matches(&["a"]).is_some());
        assert!(Selector::parse(&nested).matches(&["b"]).is_none());
    }

    #[test]
    fn matches_basic_prefix_rule() {
        let selector = Selector::parse("L:source.js");
        assert_eq!(selector.matches(&["source.js"]), Some(Priority::Left));
        assert_eq!(
            selector.matches(&["source.js", "meta.function"]),
            Some(Priority::Left)
        );
        assert_eq!(selector.matches(&["source.python"]), None);
        assert_eq!(
            selector.matches(&["text.html", "source.js.embedded"]),
            Some(Priority::Left)
        );
        assert_eq!(selector.matches(&["source.jsx"]), None);
        assert_eq!(selector.matches(&[""]), None);
        assert_eq!(
            Selector::parse("R:a").matches(&["a"]),
            Some(Priority::Right)
        );
        assert_eq!(Selector::parse("a").matches(&["a"]), Some(Priority::None));
        assert_eq!(
            Selector::parse("x, R:a").matches(&["a"]),
            Some(Priority::Right)
        );
    }

    #[test]
    fn matches_negation_over_whole_stack() {
        let selector = Selector::parse("L:text.html -comment.block");
        assert!(selector.matches(&["text.html", "meta.tag"]).is_some());
        assert!(selector.matches(&["text.html", "comment.block"]).is_none());
        assert!(
            selector
                .matches(&["text.html.basic", "comment.block.html"])
                .is_none()
        );
        assert!(selector.matches(&["text.html"]).is_some());
    }

    #[test]
    fn groups_are_evaluated_against_the_whole_stack() {
        let selector = Selector::parse("L:(source.ts | source.js)");
        assert!(selector.matches(&["source.ts"]).is_some());
        assert!(selector.matches(&["source.js"]).is_some());
        assert!(selector.matches(&["source.python"]).is_none());

        let selector = Selector::parse("L:meta.script.svelte - meta.lang - (meta source)");
        assert!(
            selector
                .matches(&["source.svelte", "meta.script.svelte"])
                .is_some()
        );
        assert!(
            selector
                .matches(&[
                    "source.svelte",
                    "meta.script.svelte",
                    "meta.embedded.block.svelte",
                    "source.js"
                ])
                .is_none()
        );
        assert!(
            selector
                .matches(&["source.svelte", "meta.script.svelte", "meta.lang.ts"])
                .is_none()
        );

        // The Blade form: a positive group with a negation inside.
        let blade = Selector::parse(
            "L:(text.html.php.blade meta.tag - (comment.block.blade | meta.embedded.block.blade))",
        );
        assert!(
            blade
                .matches(&["text.html.php.blade", "meta.tag.x"])
                .is_some()
        );
        assert!(blade.matches(&["text.html.php.blade"]).is_none());
        assert!(blade.matches(&["meta.tag.x"]).is_none());
        assert!(
            blade
                .matches(&["text.html.php.blade", "meta.tag.x", "comment.block.blade"])
                .is_none()
        );

        // The Glimmer form: a negated group with a negation inside.
        let glimmer = Selector::parse("L:source.gjs -comment -(string -meta.embedded)");
        assert!(glimmer.matches(&["source.gjs"]).is_some());
        assert!(glimmer.matches(&["source.gjs", "string.quoted"]).is_none());
        assert!(
            glimmer
                .matches(&["source.gjs", "string.template", "meta.embedded.x"])
                .is_some()
        );
        assert!(
            glimmer
                .matches(&["source.gjs", "meta.embedded.x", "comment.line"])
                .is_none()
        );

        // Operands are matched independently, in any order.
        let selector = Selector::parse("(a) (b)");
        assert!(selector.matches(&["a", "b"]).is_some());
        assert!(selector.matches(&["b", "a"]).is_some());
        assert!(selector.matches(&["a"]).is_none());
    }

    #[test]
    fn names_match_as_an_ordered_subsequence() {
        let selector = Selector::parse("a b");
        assert!(selector.matches(&["a", "x", "b"]).is_some());
        assert!(selector.matches(&["b", "a"]).is_none());
        assert!(selector.matches(&["a"]).is_none());
        assert!(Selector::parse("a a").matches(&["a"]).is_none());
        assert!(Selector::parse("a a").matches(&["a.b", "a"]).is_some());
    }

    #[test]
    fn empty_conjunctions_match_everything() {
        let star = Selector::parse("L:*");
        assert_eq!(star.matches(&["source.js"]), Some(Priority::Left));
        assert_eq!(star.matches(&[]), Some(Priority::Left));
        assert_eq!(Selector::parse("R:").matches(&["a"]), Some(Priority::Right));

        assert!(Selector::parse("*").composites.is_empty());
        assert_eq!(Selector::parse("*").matches(&["a"]), None);

        assert_eq!(Selector::parse("a,").composites.len(), 1);
        assert_eq!(Selector::parse("a, *").composites.len(), 1);
        assert_eq!(Selector::parse("a, *").matches(&["b"]), None);
        assert_eq!(
            Selector::parse("a, L:*").matches(&["b"]),
            Some(Priority::Left)
        );
        assert_eq!(Selector::parse(", a").matches(&["b"]), Some(Priority::None));

        assert_eq!(Selector::parse("-").matches(&["a"]), None);
        assert_eq!(Selector::parse("a -").matches(&["a"]), None);

        assert!(Selector::parse("(a | )").matches(&["b"]).is_some());
        assert!(Selector::parse("(a | c)").matches(&["b"]).is_none());
    }

    #[test]
    fn a_stray_closing_parenthesis_ends_the_selector() {
        let selector = Selector::parse("a ) , b");
        assert_eq!(selector.composites.len(), 1);
        assert!(selector.matches(&["b"]).is_none());
    }

    #[test]
    fn best_matching_composite_sets_the_priority() {
        let selector = Selector::parse("R:a, L:a b");
        assert_eq!(selector.matches(&["a", "b"]), Some(Priority::Left));
        assert_eq!(selector.matches(&["a"]), Some(Priority::Right));
        assert_eq!(
            Selector::parse("a, R:a").matches(&["a"]),
            Some(Priority::None)
        );
    }

    #[test]
    fn priority_ordering_mirrors_numeric_values() {
        assert!(Priority::Left < Priority::None);
        assert!(Priority::None < Priority::Right);
    }
}
