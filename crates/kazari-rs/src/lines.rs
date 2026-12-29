//! Line numbers in options and markers are the displayed ones: the first line of a block
//! has its `startLineNumber`. Source-level steps count lines from 1.

use crate::config::ResolvedBlock;
use crate::types::{LineMarker, LineRange};

pub fn displayed_line(line: usize, first: usize) -> usize {
    line.saturating_sub(1).saturating_add(first)
}

pub fn displayed(ranges: &[LineRange], first: usize) -> Vec<LineRange> {
    ranges
        .iter()
        .map(|r| LineRange::new(displayed_line(r.start, first), displayed_line(r.end, first)))
        .collect()
}

pub fn displayed_markers(markers: Vec<LineMarker>, first: usize) -> Vec<LineMarker> {
    markers
        .into_iter()
        .map(|m| LineMarker {
            lines: displayed(&m.lines, first),
            ..m
        })
        .collect()
}

/// The reverse of [`displayed`]. Lines before the block become 0.
pub fn counted_from_one(ranges: &[LineRange], first: usize) -> Vec<LineRange> {
    let count = |line: usize| line.checked_sub(first).map_or(0, |n| n.saturating_add(1));
    ranges
        .iter()
        .map(|r| LineRange::new(count(r.start), count(r.end)))
        .collect()
}

/// Moves markers, focus lines and collapse ranges to the lines they were written for,
/// now that the `removed` ones (1-based) are gone.
pub fn skip_removed(resolved: &mut ResolvedBlock, removed: &[usize]) {
    let adjust = |ranges: &[LineRange]| -> Vec<LineRange> {
        ranges
            .iter()
            .filter_map(|r| {
                let before = removed.iter().filter(|&&line| line < r.start).count();
                let up_to_end = removed.iter().filter(|&&line| line <= r.end).count();
                let moved = LineRange::new(r.start - before, r.end - up_to_end);
                (moved.start <= moved.end).then_some(moved)
            })
            .collect()
    };
    update_ranges(resolved, adjust);
    if let Some(spec) = &mut resolved.collapse_spec {
        spec.ranges = adjust(&spec.ranges);
    }
}

/// Cuts markers and focus lines down to the lines the block has, so counts are right and
/// a huge range costs nothing.
pub fn keep_existing(resolved: &mut ResolvedBlock, line_count: usize) {
    let first = resolved.start_line_number;
    update_ranges(resolved, |ranges| {
        if line_count == 0 {
            return Vec::new();
        }
        let last = displayed_line(line_count, first);
        ranges
            .iter()
            .map(|r| LineRange::new(r.start.max(first), r.end.min(last)))
            .filter(|r| r.start <= r.end)
            .collect()
    });
}

/// Applies `update` to the lines of every marker and to the focus lines. Markers without
/// any line left are dropped.
fn update_ranges(resolved: &mut ResolvedBlock, update: impl Fn(&[LineRange]) -> Vec<LineRange>) {
    for marker in &mut resolved.line_markers {
        marker.lines = update(&marker.lines);
    }
    resolved.line_markers.retain(|m| !m.lines.is_empty());
    resolved.focus_lines = update(&resolved.focus_lines);
}
