use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::regex::raw::Regex;

type Compiled = Result<Arc<Regex>, Arc<str>>;

type Map = HashMap<Arc<str>, Compiled>;

pub(crate) const DEFAULT_DYNAMIC_LIMIT: usize = 1024;

/// Compiled patterns shared by every session of one highlighter, keyed by source.
///
/// Only the immutable compiled objects live here. Match caches and the scratch region
/// stay in each session's `PatternTable`.
///
/// Patterns written in a grammar are kept for good: their number is fixed by the
/// grammars. Dynamic patterns, built from text the input supplied (an `end` or `while`
/// with its back-references resolved), have no such bound, so they live in a section
/// that is emptied when it reaches its limit. A session keeps the objects it holds.
pub(crate) struct RegexStore {
    by_source: Mutex<Map>,
    dynamic: Mutex<Map>,
    dynamic_limit: usize,
}

impl Default for RegexStore {
    fn default() -> Self {
        Self::with_dynamic_limit(DEFAULT_DYNAMIC_LIMIT)
    }
}

impl RegexStore {
    pub fn with_dynamic_limit(dynamic_limit: usize) -> Self {
        Self {
            by_source: Mutex::default(),
            dynamic: Mutex::default(),
            dynamic_limit,
        }
    }

    /// The compiled pattern for `source` and whether this call compiled it. A pattern
    /// the engine rejects is remembered with its message. `dynamic` says the source was
    /// built from the input; a source a grammar also has is served from there.
    pub fn get_or_compile(&self, source: &str, dynamic: bool) -> (Compiled, bool) {
        if let Some(known) = lock(&self.by_source).get(source) {
            return (known.clone(), false);
        }
        if dynamic && let Some(known) = lock(&self.dynamic).get(source) {
            return (known.clone(), false);
        }
        // Compiled outside the lock so lookups of other patterns are not held up; when
        // two threads race, the first insert wins and both use that object.
        let compiled = Regex::new(source).map(Arc::new).map_err(Arc::from);
        if !dynamic {
            let mut by_source = lock(&self.by_source);
            let stored = by_source.entry(Arc::from(source)).or_insert(compiled);
            return (stored.clone(), true);
        }
        if self.dynamic_limit == 0 {
            return (compiled, true);
        }
        let mut section = lock(&self.dynamic);
        if section.len() >= self.dynamic_limit && !section.contains_key(source) {
            section.clear();
        }
        let stored = section.entry(Arc::from(source)).or_insert(compiled);
        (stored.clone(), true)
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        lock(&self.by_source).len()
    }

    #[cfg(test)]
    pub fn dynamic_len(&self) -> usize {
        lock(&self.dynamic).len()
    }
}

fn lock(map: &Mutex<Map>) -> MutexGuard<'_, Map> {
    map.lock().unwrap_or_else(PoisonError::into_inner)
}

impl std::fmt::Debug for RegexStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RegexStore")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_source_is_compiled_once() {
        let store = RegexStore::default();
        let (first, compiled) = store.get_or_compile(r"\w+", false);
        assert!(compiled);
        let (second, compiled) = store.get_or_compile(r"\w+", false);
        assert!(!compiled);
        assert!(Arc::ptr_eq(&first.unwrap(), &second.unwrap()));
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn rejected_patterns_are_remembered() {
        let store = RegexStore::default();
        let (first, compiled) = store.get_or_compile("(", false);
        assert!(compiled);
        let (second, compiled) = store.get_or_compile("(", false);
        assert!(!compiled);
        let (Err(first), Err(second)) = (first, second) else {
            panic!("unbalanced paren compiled");
        };
        assert!(Arc::ptr_eq(&first, &second));
    }

    #[test]
    fn racing_threads_end_with_one_object_per_source() {
        let store = Arc::new(RegexStore::default());
        let sources: Vec<String> = (0..50).map(|i| format!("a{{{i}}}b")).collect();
        let results: Vec<Vec<Arc<Regex>>> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        sources
                            .iter()
                            .map(|s| store.get_or_compile(s, false).0.unwrap())
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        assert_eq!(store.len(), sources.len());
        for other in &results[1..] {
            for (a, b) in results[0].iter().zip(other) {
                assert!(Arc::ptr_eq(a, b));
            }
        }
    }

    #[test]
    fn dynamic_patterns_are_shared_until_the_section_is_full() {
        let store = RegexStore::with_dynamic_limit(3);
        let (first, compiled) = store.get_or_compile("a1", true);
        assert!(compiled);
        let (again, compiled) = store.get_or_compile("a1", true);
        assert!(!compiled);
        assert!(Arc::ptr_eq(&first.unwrap(), &again.unwrap()));
        let _ = store.get_or_compile("a2", true);
        let _ = store.get_or_compile("(", true);
        assert_eq!(
            store.dynamic_len(),
            3,
            "a rejected pattern takes a place too"
        );

        // Full: the next new source empties the section first.
        let (_, compiled) = store.get_or_compile("a4", true);
        assert!(compiled);
        assert_eq!(store.dynamic_len(), 1);
        let (_, compiled) = store.get_or_compile("a1", true);
        assert!(compiled, "a1 was dropped and is compiled again");
        for i in 0..50 {
            let _ = store.get_or_compile(&format!("b{i}"), true);
            assert!(store.dynamic_len() <= 3);
        }
        assert_eq!(
            store.len(),
            0,
            "nothing dynamic reaches the grammar section"
        );
    }

    #[test]
    fn grammar_patterns_survive_and_are_not_duplicated() {
        let store = RegexStore::with_dynamic_limit(2);
        let (literal, _) = store.get_or_compile("end", false);
        let (same, compiled) = store.get_or_compile("end", true);
        assert!(!compiled);
        assert!(Arc::ptr_eq(&literal.unwrap(), &same.unwrap()));
        assert_eq!(store.dynamic_len(), 0);
        for i in 0..10 {
            let _ = store.get_or_compile(&format!("d{i}"), true);
        }
        assert_eq!(store.len(), 1);
        assert!(!store.get_or_compile("end", false).1);
    }

    #[test]
    fn a_zero_limit_shares_no_dynamic_pattern() {
        let store = RegexStore::with_dynamic_limit(0);
        assert!(store.get_or_compile("x", true).1);
        assert!(store.get_or_compile("x", true).1);
        assert_eq!(store.dynamic_len(), 0);
    }
}
