//! Theme rule resolution, mirroring vscode-textmate's `ThemeTrieElement`: rules are sorted
//! by selector, merged into a trie keyed by scope segments, and each scope on the stack
//! takes all of its properties from the single most specific rule that matches it.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::Arc;

use crate::Error;
use crate::theme::{Theme, TokenColor, TokenSettings};

/// Selectors with more dot segments in their last scope, or more space-separated scopes,
/// are skipped: they only match scope stacks at least that deep, the trie recurses once per
/// dot segment, and matching walks every parent scope.
const MAX_SELECTOR_SEGMENTS: usize = 64;

/// The most rules the trie may hold. Each new node copies its parent's rules, as in
/// vscode-textmate, so a small hostile theme could otherwise need gigabytes.
const MAX_TRIE_RULES: usize = 500_000;

#[derive(Debug, Clone, Default)]
struct TrieRule {
    scope_depth: usize,
    /// Deepest parent first, as vscode-textmate stores them. Empty for the main rule.
    /// Shared, since every new trie node copies its parent's rules.
    parents: Arc<[String]>,
    settings: TokenSettings,
}

impl TrieRule {
    fn accept_overwrite(&mut self, scope_depth: usize, settings: TokenSettings) {
        self.scope_depth = self.scope_depth.max(scope_depth);
        overwrite(&mut self.settings, settings);
    }
}

fn overwrite(target: &mut TokenSettings, settings: TokenSettings) {
    if settings.font_style.is_some() {
        target.font_style = settings.font_style;
    }
    if settings.foreground.is_some() {
        target.foreground = settings.foreground;
    }
    if settings.background.is_some() {
        target.background = settings.background;
    }
}

#[derive(Debug, Clone, Default)]
struct TrieNode {
    main: TrieRule,
    with_parents: Vec<TrieRule>,
    children: HashMap<String, TrieNode>,
    /// `with_parents` and `main`, most specific first; filled once the trie is built.
    sorted: Vec<TrieRule>,
}

impl TrieNode {
    /// Inserts one rule and returns how many rules were stored for it, copies included.
    fn insert(
        &mut self,
        scope_depth: usize,
        scope: &str,
        parents: Option<Arc<[String]>>,
        settings: TokenSettings,
    ) -> usize {
        if scope.is_empty() {
            return self.insert_here(scope_depth, parents, settings);
        }
        let (head, tail) = scope.split_once('.').unwrap_or((scope, ""));
        let TrieNode {
            main,
            with_parents,
            children,
            ..
        } = self;
        let mut stored = 0;
        // A new child starts as a copy of its parent at the time it is created.
        let child = children.entry(head.to_owned()).or_insert_with(|| {
            stored = with_parents.len() + 1;
            TrieNode {
                main: main.clone(),
                with_parents: with_parents.clone(),
                ..TrieNode::default()
            }
        });
        stored + child.insert(scope_depth + 1, tail, parents, settings)
    }

    fn insert_here(
        &mut self,
        scope_depth: usize,
        parents: Option<Arc<[String]>>,
        mut settings: TokenSettings,
    ) -> usize {
        let Some(parents) = parents else {
            self.main.accept_overwrite(scope_depth, settings);
            return 0;
        };
        if let Some(rule) = self
            .with_parents
            .iter_mut()
            .find(|r| *r.parents == *parents)
        {
            rule.accept_overwrite(scope_depth, settings);
            return 0;
        }
        let main = self.main.settings;
        settings.font_style = settings.font_style.or(main.font_style);
        settings.foreground = settings.foreground.or(main.foreground);
        settings.background = settings.background.or(main.background);
        self.with_parents.push(TrieRule {
            scope_depth,
            parents,
            settings,
        });
        1
    }

    /// Moves each node's rules into `sorted`; nothing else is read after the build.
    fn finish(&mut self) {
        let mut sorted = std::mem::take(&mut self.with_parents);
        sorted.push(std::mem::take(&mut self.main));
        sorted.sort_by(cmp_by_specificity);
        self.sorted = sorted;
        for child in self.children.values_mut() {
            child.finish();
        }
    }

    fn lookup(&self, scope: &str) -> &[TrieRule] {
        let mut node = self;
        let mut scope = scope;
        while !scope.is_empty() {
            let (head, tail) = scope.split_once('.').unwrap_or((scope, ""));
            match node.children.get(head) {
                Some(child) => {
                    node = child;
                    scope = tail;
                }
                None => break,
            }
        }
        &node.sorted
    }
}

fn cmp_by_specificity(a: &TrieRule, b: &TrieRule) -> Ordering {
    if a.scope_depth != b.scope_depth {
        return b.scope_depth.cmp(&a.scope_depth);
    }
    let (mut i, mut j) = (0, 0);
    loop {
        if a.parents.get(i).is_some_and(|p| p == ">") {
            i += 1;
        }
        if b.parents.get(j).is_some_and(|p| p == ">") {
            j += 1;
        }
        if i >= a.parents.len() || j >= b.parents.len() {
            break;
        }
        let by_length = b.parents[j].len().cmp(&a.parents[i].len());
        if by_length != Ordering::Equal {
            return by_length;
        }
        i += 1;
        j += 1;
    }
    b.parents.len().cmp(&a.parents.len())
}

/// The compiled rules of a theme: the trie plus the settings of scopeless rules, which
/// apply to every token.
#[derive(Debug, Clone, Default)]
pub(crate) struct RuleTrie {
    root: TrieNode,
    defaults: TokenSettings,
    stored: usize,
}

impl RuleTrie {
    pub(crate) fn build(token_colors: &[TokenColor]) -> Result<RuleTrie, Error> {
        struct Parsed<'a> {
            scope: &'a str,
            parents: Option<Vec<&'a str>>,
            settings: TokenSettings,
        }
        let mut rules: Vec<Parsed> = Vec::new();
        for entry in token_colors {
            for selector in &entry.scopes {
                let mut segments: Vec<&str> = selector.split(' ').collect();
                if segments.len() > MAX_SELECTOR_SEGMENTS {
                    continue;
                }
                let scope = segments.pop().unwrap_or("");
                if scope.split('.').count() > MAX_SELECTOR_SEGMENTS {
                    continue;
                }
                let parents = (!segments.is_empty()).then(|| {
                    segments.reverse();
                    segments
                });
                rules.push(Parsed {
                    scope,
                    parents,
                    settings: entry.settings,
                });
            }
        }
        // Stable, so rules with the same selector stay in theme order and the later one
        // overwrites the earlier one.
        rules.sort_by(|a, b| {
            a.scope
                .cmp(b.scope)
                .then_with(|| cmp_parents(a.parents.as_deref(), b.parents.as_deref()))
        });

        let mut trie = RuleTrie::default();
        let mut stored = 0;
        for rule in rules {
            if rule.scope.is_empty() && rule.parents.is_none() {
                overwrite(&mut trie.defaults, rule.settings);
                continue;
            }
            let parents = rule
                .parents
                .map(|p| p.into_iter().map(str::to_owned).collect());
            stored += trie.root.insert(0, rule.scope, parents, rule.settings);
            if stored > MAX_TRIE_RULES {
                return Err(Error::ThemeParse(format!(
                    "theme rules too complex: more than {MAX_TRIE_RULES} resolved rules"
                )));
            }
        }
        trie.root.finish();
        trie.stored = stored;
        Ok(trie)
    }

    /// The settings of the most specific rule matching `scopes[index]` in the context of
    /// the scopes outside it.
    fn match_at(&self, scopes: &[&str], index: usize) -> Option<TokenSettings> {
        self.root
            .lookup(scopes[index])
            .iter()
            .find(|rule| parents_match(&scopes[..index], &rule.parents))
            .map(|rule| rule.settings)
    }
}

/// vscode-textmate's `strArrCmp`: no parents sort first, then shorter lists, then by name.
fn cmp_parents(a: Option<&[&str]>, b: Option<&[&str]>) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(a), Some(b)) => a.len().cmp(&b.len()).then_with(|| a.cmp(b)),
    }
}

/// Whether `parents` (deepest first, `>` for a direct child) match `outer`, the scopes
/// enclosing the target, outermost first.
fn parents_match(outer: &[&str], parents: &[String]) -> bool {
    let mut remaining = outer.len();
    let mut index = 0;
    while index < parents.len() {
        let mut pattern = parents[index].as_str();
        let mut direct = false;
        if pattern == ">" {
            if index == parents.len() - 1 {
                return false;
            }
            index += 1;
            pattern = parents[index].as_str();
            direct = true;
        }
        loop {
            if remaining == 0 {
                return false;
            }
            if scope_prefix_match(pattern, outer[remaining - 1]) {
                break;
            }
            if direct {
                return false;
            }
            remaining -= 1;
        }
        remaining -= 1;
        index += 1;
    }
    true
}

/// `selector` equals `scope` or is a prefix of it ending on a dot boundary.
pub fn scope_prefix_match(selector: &str, scope: &str) -> bool {
    scope == selector
        || (scope.len() > selector.len()
            && scope.starts_with(selector)
            && scope.as_bytes()[selector.len()] == b'.')
}

impl Theme {
    /// Resolves the style of the innermost scope of `scopes` (outermost first) the way
    /// vscode-textmate does while tokenizing: each scope's best rule overrides the
    /// properties it sets, starting from the scopeless rules. `None` means no rule sets
    /// the property.
    pub fn resolve(&self, scopes: &[&str]) -> TokenSettings {
        let mut result = self.rules.defaults;
        for index in 0..scopes.len() {
            if let Some(settings) = self.rules.match_at(scopes, index) {
                overwrite(&mut result, settings);
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::FontStyle;

    fn theme(json: &str) -> Theme {
        Theme::parse(json.as_bytes()).expect("theme parses")
    }

    fn fg(theme: &Theme, scopes: &[&str]) -> Option<String> {
        theme
            .resolve(scopes)
            .foreground
            .map(|id| theme.color(id).to_owned())
    }

    fn rules(theme: &Theme) -> usize {
        theme.rules.stored
    }

    #[test]
    fn bundled_themes_stay_far_below_the_rule_limit() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/themes");
        let mut largest = (0, String::new());
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let t = Theme::parse(&std::fs::read(&path).unwrap()).unwrap();
            if rules(&t) > largest.0 {
                largest = (rules(&t), path.display().to_string());
            }
        }
        println!("largest rule trie: {} rules in {}", largest.0, largest.1);
        assert!(largest.0 * 10 < MAX_TRIE_RULES, "{largest:?}");
    }

    #[test]
    fn very_deep_selectors_are_skipped_without_overflowing() {
        let deep = vec!["a"; 200_000].join(".");
        let t = theme(&format!(
            r##"{{"tokenColors": [
                {{"scope": "{deep}", "settings": {{"foreground": "#111111"}}}},
                {{"scope": "keyword", "settings": {{"foreground": "#222222"}}}}
            ]}}"##
        ));
        assert_eq!(fg(&t, &["keyword"]).as_deref(), Some("#222222"));
        assert_eq!(fg(&t, &[deep.as_str()]), None);
        let limit = vec!["a"; MAX_SELECTOR_SEGMENTS].join(".");
        let t = theme(&format!(
            r##"{{"tokenColors": [{{"scope": "{limit}", "settings": {{"foreground": "#111111"}}}}]}}"##
        ));
        assert_eq!(fg(&t, &[limit.as_str()]).as_deref(), Some("#111111"));
    }

    #[test]
    fn selectors_with_too_many_parents_are_skipped() {
        let long = vec!["p"; 200_000].join(" ");
        let t = theme(&format!(
            r##"{{"tokenColors": [
                {{"scope": "{long} a", "settings": {{"foreground": "#111111"}}}},
                {{"scope": "a", "settings": {{"foreground": "#222222"}}}}
            ]}}"##
        ));
        assert_eq!(fg(&t, &["p", "a"]).as_deref(), Some("#222222"));
        let parents = vec!["p"; MAX_SELECTOR_SEGMENTS - 1].join(" ");
        let t = theme(&format!(
            r##"{{"tokenColors": [{{"scope": "{parents} a", "settings": {{"foreground": "#111111"}}}}]}}"##
        ));
        let mut stack = vec!["p"; MAX_SELECTOR_SEGMENTS - 1];
        stack.push("a");
        assert_eq!(fg(&t, &stack).as_deref(), Some("#111111"));
    }

    #[test]
    fn rule_copies_are_capped() {
        // Many parent-scoped rules on one scope, then many child scopes that each copy them.
        let mut entries: Vec<String> = (0..2_000)
            .map(|i| format!(r##"{{"scope": "p{i} a", "settings": {{"foreground": "#111111"}}}}"##))
            .collect();
        entries.extend((0..2_000).map(|i| {
            format!(r##"{{"scope": "a.c{i}", "settings": {{"foreground": "#222222"}}}}"##)
        }));
        let json = format!(r#"{{"tokenColors": [{}]}}"#, entries.join(","));
        let err = Theme::parse(json.as_bytes()).unwrap_err();
        assert!(err.to_string().contains("too complex"), "{err}");
    }

    #[test]
    fn prefix_match_requires_dot_boundary() {
        assert!(scope_prefix_match("keyword", "keyword"));
        assert!(scope_prefix_match("keyword", "keyword.control.go"));
        assert!(!scope_prefix_match("keyword", "keywordx"));
        assert!(!scope_prefix_match("keyword", "keywords.other"));
        assert!(!scope_prefix_match("keyword.control", "keyword"));
    }

    #[test]
    fn inner_scope_overrides_outer_scope() {
        let t = theme(
            r##"{"tokenColors": [
                {"scope": "meta.function.name", "settings": {"foreground": "#111111"}},
                {"scope": "entity", "settings": {"foreground": "#222222"}}
            ]}"##,
        );
        assert_eq!(
            fg(&t, &["source.go", "meta.function.name", "entity.name"]).as_deref(),
            Some("#222222")
        );
    }

    #[test]
    fn deeper_selector_then_parents_win() {
        let t = theme(
            r##"{"tokenColors": [
                {"scope": "entity", "settings": {"foreground": "#111111"}},
                {"scope": "entity.name", "settings": {"foreground": "#222222"}},
                {"scope": "source.go entity.name", "settings": {"foreground": "#333333"}},
                {"scope": "source.js entity.name", "settings": {"foreground": "#444444"}}
            ]}"##,
        );
        assert_eq!(
            fg(&t, &["source.go", "entity.name.function"]).as_deref(),
            Some("#333333")
        );
        assert_eq!(
            fg(&t, &["source.py", "entity.name.function"]).as_deref(),
            Some("#222222")
        );
    }

    #[test]
    fn parents_match_as_a_subsequence() {
        let t = theme(
            r##"{"tokenColors": [
                {"scope": "source string", "settings": {"foreground": "#111111"}}
            ]}"##,
        );
        assert_eq!(
            fg(&t, &["source.go", "meta.block", "string.quoted"]).as_deref(),
            Some("#111111")
        );
        assert_eq!(fg(&t, &["string.quoted", "source.go"]), None);
    }

    #[test]
    fn child_combinator_requires_the_direct_parent() {
        let t = theme(
            r##"{"tokenColors": [
                {"scope": "meta.tag > string", "settings": {"foreground": "#111111"}}
            ]}"##,
        );
        assert_eq!(
            fg(&t, &["meta.tag", "string.quoted"]).as_deref(),
            Some("#111111")
        );
        assert_eq!(fg(&t, &["meta.tag", "meta.attr", "string.quoted"]), None);
    }

    // Checked against vscode-textmate 9.3.2: on identical selectors the later rule wins
    // each property it sets.
    #[test]
    fn identical_selectors_let_the_later_rule_win() {
        let t = theme(
            r##"{"tokenColors": [
                {"scope": "string", "settings": {"foreground": "#111111"}},
                {"scope": "string", "settings": {"foreground": "#222222"}},
                {"scope": "keyword", "settings": {"foreground": "#333333", "fontStyle": "bold"}},
                {"scope": "keyword", "settings": {"fontStyle": "italic"}}
            ]}"##,
        );
        assert_eq!(
            fg(&t, &["string.quoted.double"]).as_deref(),
            Some("#222222")
        );
        let keyword = t.resolve(&["keyword.control"]);
        assert_eq!(t.color(keyword.foreground.unwrap()), "#333333");
        assert_eq!(keyword.font_style, Some(FontStyle::ITALIC));
    }

    #[test]
    fn a_rule_inherits_unset_properties_from_its_scope_prefix() {
        let t = theme(
            r##"{"tokenColors": [
                {"scope": "comment", "settings": {"fontStyle": "italic"}},
                {"scope": "comment.line", "settings": {"foreground": "#111111"}}
            ]}"##,
        );
        let settings = t.resolve(&["comment.line.double-slash"]);
        assert_eq!(t.color(settings.foreground.unwrap()), "#111111");
        assert_eq!(settings.font_style, Some(FontStyle::ITALIC));
        assert_eq!(settings.background, None);
    }

    // Checked against vscode-textmate 9.3.2: the parent rule is cloned into the deeper
    // node with its shallower depth, so the deeper selector wins and the parent rule's
    // bold is not applied.
    #[test]
    fn deeper_selector_beats_a_shallower_rule_with_parents() {
        let t = theme(
            r##"{"tokenColors": [
                {"scope": "meta string", "settings": {"fontStyle": "bold"}},
                {"scope": "string.quoted", "settings": {"foreground": "#111111"}}
            ]}"##,
        );
        let settings = t.resolve(&["meta.block", "string.quoted.double"]);
        assert_eq!(t.color(settings.foreground.unwrap()), "#111111");
        assert_eq!(settings.font_style, None);
    }

    #[test]
    fn empty_font_style_resets_and_absent_inherits() {
        let t = theme(
            r##"{"tokenColors": [
                {"scope": "markup", "settings": {"fontStyle": "bold"}},
                {"scope": "markup.plain", "settings": {"fontStyle": ""}},
                {"scope": "markup.heading", "settings": {"foreground": "#111111"}}
            ]}"##,
        );
        assert_eq!(
            t.resolve(&["markup.plain"]).font_style,
            Some(FontStyle::empty())
        );
        assert_eq!(
            t.resolve(&["markup.heading"]).font_style,
            Some(FontStyle::BOLD)
        );
        assert_eq!(t.resolve(&["other"]).font_style, None);
    }

    #[test]
    fn multi_scope_rule_matches_each_selector() {
        let t = theme(
            r##"{"tokenColors": [
                {"scope": ["string", "string.quoted.double"], "settings": {"foreground": "#111111"}},
                {"scope": "string.quoted", "settings": {"foreground": "#222222"}}
            ]}"##,
        );
        assert_eq!(
            fg(&t, &["string.quoted.double"]).as_deref(),
            Some("#111111")
        );
        assert_eq!(
            fg(&t, &["string.quoted.single"]).as_deref(),
            Some("#222222")
        );
    }

    #[test]
    fn scopeless_rules_style_every_token() {
        let t = theme(
            r##"{"tokenColors": [
                {"settings": {"foreground": "#111111", "fontStyle": "italic"}},
                {"scope": "keyword", "settings": {"foreground": "#222222"}}
            ]}"##,
        );
        let plain = t.resolve(&["source.x"]);
        assert_eq!(t.color(plain.foreground.unwrap()), "#111111");
        assert_eq!(plain.font_style, Some(FontStyle::ITALIC));
        let keyword = t.resolve(&["source.x", "keyword"]);
        assert_eq!(t.color(keyword.foreground.unwrap()), "#222222");
        assert_eq!(keyword.font_style, Some(FontStyle::ITALIC));
    }
}
