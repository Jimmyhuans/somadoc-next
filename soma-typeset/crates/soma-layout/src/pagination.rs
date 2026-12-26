//! Vertical Knuth-Plass over lines.
//!
//! The page breaker sees one `VItem` per line of a splittable block (or per
//! atomic block). Heights are fixed and additive, so the "stop once the page is
//! full" window is an exact prune, not a heuristic.
//!
//! Page fill includes the glue before each item (except at the top of a page,
//! which is discarded, as in TeX) and the glue after every item. Stretch and
//! shrink on that glue feed the page badness, so a page can consciously pull
//! title spacing apart instead of leaving a hole at the bottom.

use alloc::vec;
use alloc::vec::Vec;

use super::*;

pub(crate) fn build_stream(
    items: &[FlowItem],
    params: VerticalParams,
) -> (Vec<VItem>, Vec<(usize, usize)>) {
    let mut stream: Vec<VItem> = Vec::new();
    let mut segments: Vec<(usize, usize)> = Vec::new();
    let mut start = 0usize;

    for (index, item) in items.iter().enumerate() {
        let force_new_segment = item.forced_break || item.page_break_before;
        if force_new_segment && stream.len() > start {
            segments.push((start, stream.len()));
            start = stream.len();
        }
        if item.forced_break {
            continue;
        }
        push_item(&mut stream, index, item, params);
    }

    if stream.len() > start {
        segments.push((start, stream.len()));
    }
    (stream, segments)
}

fn push_item(out: &mut Vec<VItem>, index: usize, item: &FlowItem, params: VerticalParams) {
    if item.parts.is_empty() {
        out.push(VItem {
            item: index,
            part: 0,
            height: item.height,
            before: item.before,
            after: item.after,
            notes: item.footnotes.clone(),
            penalty: 0,
            can_break: !item.keep_with_next,
            master: item.master,
            table: item.table,
            start_reserve: Width::ZERO,
            end_reserve: Width::ZERO,
        });
        return;
    }

    let last = item.parts.len() - 1;
    let code = item.code.as_ref();
    let badge_overhead = code
        .and_then(|code| code.badge.as_ref())
        .map(|badge| Width(badge.height.0 + badge.gap.0))
        .unwrap_or(Width::ZERO);
    for (part_index, part) in item.parts.iter().enumerate() {
        if let Some(code) = code {
            let is_last = part_index == last;
            let mut height = part.height;
            if part_index == 0 {
                height = height + code.frame.width + code.pad_top + code.label_overhead;
            }
            if is_last {
                height = height + code.pad_bottom + code.frame.width;
            }
            let start_reserve = if part_index == 0 {
                Width::ZERO
            } else {
                Width(code.frame.width.0 + code.pad_top.0 + badge_overhead.0)
            };
            let end_reserve = if is_last {
                Width::ZERO
            } else {
                Width(code.pad_bottom.0 + code.frame.width.0)
            };
            out.push(VItem {
                item: index,
                part: part_index,
                height,
                before: if part_index == 0 {
                    item.before
                } else {
                    Glue::ZERO
                },
                after: if is_last { item.after } else { Glue::ZERO },
                notes: part.notes.clone(),
                penalty: 0,
                // A page break inside a code listing keeps at least two
                // visual lines on each side, so a fragment never opens or
                // closes a page with a lone code line (ADR-0164). The end of
                // the listing itself may always end a page.
                can_break: if is_last {
                    !item.keep_with_next
                } else {
                    part.breakable && part_index > 0 && last - part_index >= 2
                },
                master: item.master,
                table: None,
                start_reserve,
                end_reserve,
            });
            continue;
        }
        let mut penalty = 0i64;
        match item.table {
            // A table band starting at row zero that ends on the page leaves
            // the repeated header alone: charge the club penalty for it.
            Some(table) if table.header_rows > 0 && part_index == 0 && last > 0 => {
                penalty += params.club_penalty;
            }
            // A page should not end after a single body row. Charge the club
            // penalty when this part would leave fewer than two body rows on
            // the page; the last part is allowed to be short.
            Some(table) if part_index < last => {
                let next_row = item
                    .parts
                    .get(part_index + 1)
                    .map(|next| next.row)
                    .unwrap_or(table.row_count);
                let body_start = table.header_rows.max(part.row);
                let body_rows = next_row.saturating_sub(body_start);
                if body_rows < 2 {
                    penalty += params.club_penalty;
                }
            }
            Some(_) => {}
            None => {
                if part_index == 0 && last > 0 {
                    penalty += params.club_penalty;
                }
                if part_index + 1 == last && last > 0 {
                    penalty += params.widow_penalty;
                }
            }
        }
        // A table's first part is often just the header row. A page must not
        // end there: the header would sit alone at the foot of the page while
        // its body starts on the next one.
        let header_alone = matches!(
            item.table,
            Some(table) if table.header_rows > 0 && part_index == 0 && last > 0
        );
        let mut can_break = !header_alone && !(part_index == last && item.keep_with_next);
        // Template `orphan-lines` / `widow-lines` are hard constraints for a
        // paragraph's line parts: a two-line paragraph stays together, and a
        // longer one never leaves one line at either page edge when another
        // break is available. Pathological pages still fall back to greedy.
        if item.table.is_none() && last > 0 && part_index < last {
            if part_index + 1 < usize::from(item.orphan_lines) {
                can_break = false;
            }
            if last - part_index < usize::from(item.widow_lines) {
                can_break = false;
            }
        }
        out.push(VItem {
            item: index,
            part: part_index,
            height: part.height,
            before: if part_index == 0 {
                item.before
            } else {
                Glue::ZERO
            },
            after: if part_index == last {
                item.after
            } else {
                Glue::ZERO
            },
            notes: part.notes.clone(),
            penalty,
            can_break,
            master: item.master,
            table: item.table.map(|mut table| {
                table.row = part.row;
                table
            }),
            start_reserve: Width::ZERO,
            end_reserve: Width::ZERO,
        });
    }
}

/// Header height that must be reserved at the top of a page that starts in the
/// middle of a table.
pub(crate) fn header_reserve(item: &VItem) -> Width {
    match item.table {
        // A page that starts in the middle of a table repeats the header and
        // prints the "续表" marker above it. A table without a header still
        // gets the marker.
        Some(table) if table.row > 0 => Width(table.header_height.0 + table.continuation_height.0),
        Some(_) => Width::ZERO,
        // A code continuation page starts with its badge and frame top.
        None => item.start_reserve,
    }
}

/// Optimal page breaks for every segment. Returns page end indices.
pub(crate) fn place_kp(
    items: &[VItem],
    segments: &[(usize, usize)],
    capacity: Width,
    notes: &NoteMap,
    params: VerticalParams,
) -> Option<Vec<usize>> {
    let mut ends = Vec::new();
    for &(start, end) in segments {
        ends.extend(place_segment(items, start, end, capacity, notes, params)?);
    }
    Some(ends)
}

fn place_segment(
    items: &[VItem],
    start: usize,
    end: usize,
    capacity: Width,
    notes: &NoteMap,
    params: VerticalParams,
) -> Option<Vec<usize>> {
    let n = end - start;
    if n == 0 {
        return Some(Vec::new());
    }
    let margin = notes.is_margin();
    let mut best: Vec<Option<(i64, u32, usize)>> = vec![None; n + 1];
    best[0] = Some((0, 0, start));

    for i in start..end {
        let offset = i - start;
        let Some((base_cost, base_pages, _)) = best[offset] else {
            continue;
        };
        let mut used: i64 = header_reserve(&items[i]).0 as i64;
        let mut stretch: i64 = 0;
        let mut shrink: i64 = 0;
        let mut cumulative_plus: i64 = 0;
        let mut seen: Vec<usize> = Vec::new();
        let mut margin_anchors: Vec<MarginAnchor> = Vec::new();
        let body = match params.body_height.0 {
            height if height > 0 => height as i64,
            _ => (capacity.0 as i64 / 40).max(1),
        };
        // First band of each table seen on this page. A page that ends a table
        // needs it to count the table's body rows on that page.
        let mut table_first: Option<TableContext> = None;

        for (j, item) in items.iter().enumerate().skip(i).take(end - i) {
            let (line_top, anchor_cum, anchor_plus) = if j > i {
                let before = item.before;
                let top = used + before.width.0 as i64;
                let cum = cumulative_plus;
                let plus = before.plus.0 as i64;
                used += before.width.0 as i64;
                stretch += plus;
                shrink += before.minus.0 as i64;
                cumulative_plus += plus;
                (top, cum, plus)
            } else {
                (used, cumulative_plus, 0)
            };
            used += item.height.0 as i64 + item.after.width.0 as i64;
            stretch += item.after.plus.0 as i64;
            shrink += item.after.minus.0 as i64;
            cumulative_plus += item.after.plus.0 as i64;
            if let Some(table) = item.table {
                if table_first.map(|first| first.id) != Some(table.id) {
                    table_first = Some(table);
                }
            }
            for note in &item.notes {
                if !seen.contains(note) {
                    seen.push(*note);
                    if margin {
                        margin_anchors.push(MarginAnchor {
                            note: *note,
                            top: line_top,
                            cum: anchor_cum,
                            plus: anchor_plus,
                        });
                    }
                }
            }
            let total =
                used + items[j].end_reserve.0 as i64 + note_height_of(&seen, notes).0 as i64;
            let capacity_units = capacity.0 as i64;
            let excess = total - capacity_units;
            let single = j == i;

            if excess > 0 && !single && excess > shrink {
                break;
            }

            if single && excess > 0 && excess > shrink {
                // An atomic box taller than the page owns the page.
                let cost = params.page_weight + params.overflow_penalty + item.penalty;
                relax(
                    &mut best,
                    j + 1 - start,
                    (base_cost + cost, base_pages + 1, i),
                );
                break;
            }

            let can_break = j + 1 == end || item.can_break;
            let margin_ok = if margin && !single {
                let free = (capacity_units - used - items[j].end_reserve.0 as i64).max(0);
                let delta = free.min(stretch);
                margin_fits(&margin_anchors, delta, stretch, notes, capacity_units)
            } else {
                true
            };
            if can_break && margin_ok {
                let last = j + 1 == end;
                let mut cost = params.page_weight + item.penalty;
                // Every segment ends where the next one already starts a new
                // page (a chapter opening or an explicit break). Only that
                // final page may be short: filling every earlier page is what
                // keeps a chapter from ending in two half-empty leaves.
                if !last {
                    // A page that ends a table ends a run of content: the
                    // leftover is the table's own ragged end, not a hole to
                    // balance against earlier pages. Charging badness here is
                    // what made a long table break a few rows early while the
                    // following page stayed equally short. Pages that end
                    // *inside* a table still pay, so each continuation page
                    // fills before it breaks (longtable behaviour).
                    let ends_table = match items[j].table {
                        Some(here) => items
                            .get(j + 1)
                            .and_then(|next| next.table)
                            .is_none_or(|next| next.id != here.id),
                        None => false,
                    };
                    // The exemption is for a table that *continues* from an
                    // earlier page: its last band ends where the page ran
                    // out, so the leftover is the table's own ragged end,
                    // not a hole to balance. A table that starts and ends on
                    // this page with room left gets the ordinary badness, so
                    // the DP fills the page instead of leaving a hole.
                    let table_continued = ends_table
                        && matches!(
                            (items[j].table, table_first),
                            (Some(here), Some(first)) if here.id == first.id && first.row > 0
                        );
                    if !table_continued {
                        cost += page_badness(
                            total,
                            capacity_units,
                            stretch,
                            shrink,
                            body,
                            params.badness_scale,
                        );
                    } else if let (Some(here), Some(first)) = (items[j].table, table_first) {
                        // A table's last page may be short, but it must carry
                        // at least two body rows; one row plus a repeated
                        // header is a widow.
                        if here.id == first.id {
                            let body_start = first.row.max(here.header_rows);
                            if here.row_count.saturating_sub(body_start) < 2 {
                                cost += params.club_penalty;
                            }
                        }
                    }
                }
                relax(
                    &mut best,
                    j + 1 - start,
                    (base_cost + cost, base_pages + 1, i),
                );
            }

            if excess > 0 && !single {
                break;
            }
        }
    }

    best[n]?;
    let mut ends = Vec::new();
    let mut at = n;
    while at > 0 {
        let (_, _, previous) = best[at].expect("reachable");
        ends.push(start + at);
        at = previous - start;
    }
    ends.reverse();
    Some(ends)
}

fn relax(best: &mut [Option<(i64, u32, usize)>], to: usize, candidate: (i64, u32, usize)) {
    let replace = match best[to] {
        None => true,
        Some(existing) => candidate < existing,
    };
    if replace {
        best[to] = Some(candidate);
    }
}

/// First reference to a margin note on one candidate page, with the natural
/// geometry needed to apply that page's final glue stretch.
#[derive(Clone, Copy)]
struct MarginAnchor {
    note: usize,
    top: i64,
    cum: i64,
    plus: i64,
}

/// Whether every margin note on a page stays inside the content box after
/// stacking in reference order. This is the page-breaking feasibility rule for
/// `footnote.placement: margin` (ADR-0163).
fn margin_fits(
    anchors: &[MarginAnchor],
    delta: i64,
    total_stretch: i64,
    notes: &NoteMap,
    capacity: i64,
) -> bool {
    let mut previous_bottom: Option<i64> = None;
    for anchor in anchors {
        let Some(note_blocks) = notes.blocks.get(anchor.note) else {
            continue;
        };
        let note_height: i64 = note_blocks.iter().map(|block| block.height.0 as i64).sum();
        let mut y =
            anchor.top + stretch_share(delta, total_stretch, anchor.cum, anchor.plus) as i64;
        if let Some(previous) = previous_bottom {
            let floor = previous + notes.margin_gap.0 as i64;
            if y < floor {
                y = floor;
            }
        }
        let bottom = y + note_height;
        if bottom > capacity {
            return false;
        }
        previous_bottom = Some(bottom);
    }
    true
}

/// Greedy fill over the same items. Used as an explicit strategy and as the
/// fallback when the page DP finds no feasible break sequence.
pub(crate) fn place_greedy(
    items: &[VItem],
    segments: &[(usize, usize)],
    capacity: Width,
    reserved: &[Width],
) -> Vec<usize> {
    let mut ends = Vec::new();
    let mut page_index = 0usize;

    for &(start, end) in segments {
        if start == end {
            continue;
        }
        let mut page_start = start;
        let mut used = header_reserve(&items[start]).0 as i64
            + items[start].height.0 as i64
            + items[start].after.width.0 as i64;
        for (i, item) in items
            .iter()
            .enumerate()
            .skip(start + 1)
            .take(end - start - 1)
        {
            let limit =
                (capacity.0 - reserved.get(page_index).copied().unwrap_or(Width::ZERO).0) as i64;
            let next = used
                + item.before.width.0 as i64
                + item.height.0 as i64
                + item.after.width.0 as i64;
            if next + item.end_reserve.0 as i64 > limit {
                ends.push(i);
                page_index += 1;
                page_start = i;
                used = header_reserve(item).0 as i64
                    + item.height.0 as i64
                    + item.after.width.0 as i64;
            } else {
                used = next;
            }
        }
        if page_start < end {
            ends.push(end);
            page_index += 1;
        }
    }

    // `keep-with-next` may not be the last item on a page. Pull the boundary
    // back while it is safe to do so.
    for index in 0..ends.len().saturating_sub(1) {
        let floor = if index == 0 { 0 } else { ends[index - 1] };
        while ends[index] > floor + 1 {
            let last = ends[index] - 1;
            if items[last].can_break {
                break;
            }
            ends[index] -= 1;
        }
    }
    ends
}

/// Page badness. Leftover space is normalized by the body line height, so
/// "one line short" costs a noticeable amount instead of rounding to zero.
pub(crate) fn page_badness(
    natural: i64,
    capacity: i64,
    stretch: i64,
    shrink: i64,
    body: i64,
    scale: i64,
) -> i64 {
    if natural > capacity {
        let excess = natural - capacity;
        if shrink > 0 && excess <= shrink {
            let ratio = excess * 1000 / shrink;
            return scale * ratio * ratio * ratio / 1_000_000_000;
        }
        return 1_000_000;
    }
    let free = capacity - natural;
    if free <= 0 {
        return 0;
    }
    if stretch > 0 && free <= stretch {
        let ratio = free * 1000 / stretch;
        return scale * ratio * ratio * ratio / 1_000_000_000;
    }
    let remaining = if stretch > 0 { free - stretch } else { free };
    let milli = remaining * 1000 / body.max(1);
    scale * milli * milli * milli / 1_000_000_000
}

pub(crate) fn note_height_of(notes_seen: &[usize], notes: &NoteMap) -> Width {
    if notes.is_margin() {
        return Width::ZERO;
    }
    let mut height = if notes_seen.is_empty() {
        Width::ZERO
    } else {
        crate::FOOTNOTE_RULE_THICKNESS + crate::FOOTNOTE_RULE_GAP
    };
    for note in notes_seen {
        if let Some(blocks) = notes.blocks.get(*note) {
            for block in blocks {
                height = height + block.height;
            }
        }
    }
    height
}

/// Footnote indices used by one page, in first-appearance order.
pub(crate) fn page_note_indices(start: usize, end: usize, items: &[VItem]) -> Vec<usize> {
    let mut seen: Vec<usize> = Vec::new();
    for item in &items[start..end] {
        for note in &item.notes {
            if !seen.contains(note) {
                seen.push(*note);
            }
        }
    }
    seen
}

pub(crate) fn page_note_height(
    start: usize,
    end: usize,
    items: &[VItem],
    notes: &NoteMap,
) -> Width {
    note_height_of(&page_note_indices(start, end, items), notes)
}

pub(crate) fn footnote_heights(ends: &[usize], items: &[VItem], notes: &NoteMap) -> Vec<Width> {
    let mut out = Vec::with_capacity(ends.len());
    let mut previous = 0usize;
    for &end in ends {
        out.push(page_note_height(previous, end, items, notes));
        previous = end;
    }
    out
}

/// Margin notes for one page, positioned in the right-hand column. Blocks use
/// absolute content-origin coordinates: `x` includes the column offset, `y`
/// starts at the first reference line (ADR-0163). Returns the blocks, the
/// definition index for each block, and whether the stack overflowed the
/// content bottom.
pub(crate) fn assemble_margin_notes(
    blocks: &[PlacedBlock],
    vertical: &[VItem],
    start: usize,
    end: usize,
    capacity: Width,
    notes: &NoteMap,
    margin_x: Width,
) -> (Vec<PlacedBlock>, Vec<usize>, bool) {
    let used = page_note_indices(start, end, vertical);
    if used.is_empty() {
        return (Vec::new(), Vec::new(), false);
    }
    // The reference line of a note is the first mark for it on the page. The
    // block list already carries the page's glue stretch, so the anchor is the
    // exact line top that the reader sees.
    let mut anchors: Vec<(usize, Width)> = Vec::new();
    for block in blocks {
        for mark in &block.marks {
            let Some(note) = mark.note else {
                continue;
            };
            if anchors.iter().any(|(seen, _)| *seen == note) {
                continue;
            }
            let local = mark.line.saturating_sub(block.line_offset) as usize;
            let line_y = block
                .lines
                .get(local)
                .map(|line| line.y)
                .unwrap_or(Width::ZERO);
            anchors.push((note, block.y + line_y));
        }
    }

    let gap = notes.margin_gap;
    let mut out = Vec::new();
    let mut ids = Vec::new();
    let mut overflow = false;
    let mut previous_bottom: Option<Width> = None;
    for note in used {
        let Some(note_blocks) = notes.blocks.get(note) else {
            continue;
        };
        if note_blocks.is_empty() {
            continue;
        }
        let anchor = anchors
            .iter()
            .find(|(seen, _)| *seen == note)
            .map(|(_, y)| *y)
            .unwrap_or_else(|| {
                previous_bottom
                    .map(|bottom| bottom + gap)
                    .unwrap_or(Width::ZERO)
            });
        let mut top = anchor;
        if let Some(previous) = previous_bottom {
            let floor = previous + gap;
            if top < floor {
                top = floor;
            }
        }
        let mut cursor = top;
        for block in note_blocks {
            let mut placed = block.clone();
            placed.x = placed.x + margin_x;
            placed.y = cursor;
            cursor = cursor + block.height;
            out.push(placed);
            ids.push(note);
        }
        if cursor > capacity {
            overflow = true;
        }
        previous_bottom = Some(cursor);
    }
    (out, ids, overflow)
}

/// Footnotes for one page, plus the definition index of each returned block.
/// The separator rule is drawn by the renderer at `y = 0`; the text starts
/// below it, so the reservation and the placed geometry agree.
pub(crate) fn assemble_footnotes(
    start: usize,
    end: usize,
    items: &[VItem],
    notes: &NoteMap,
) -> (Vec<PlacedBlock>, Vec<usize>) {
    let used = page_note_indices(start, end, items);
    let mut out = Vec::new();
    let mut ids = Vec::new();
    if used.is_empty() {
        return (out, ids);
    }
    let mut y = crate::FOOTNOTE_RULE_THICKNESS + crate::FOOTNOTE_RULE_GAP;
    for note in used {
        if let Some(blocks) = notes.blocks.get(note) {
            for block in blocks {
                let mut placed = block.clone();
                placed.y = y;
                y = y + placed.height;
                out.push(placed);
                ids.push(note);
            }
        }
    }
    (out, ids)
}

/// Greedy fill with the footnote reservation fixed point: paginate, measure
/// the footnote areas, paginate again until the reservation stops changing.
pub(crate) fn greedy_with_notes(
    items: &[VItem],
    segments: &[(usize, usize)],
    capacity: Width,
    notes: &NoteMap,
    passes: &mut u32,
) -> Vec<usize> {
    if notes.is_margin() {
        return greedy_margin(items, segments, capacity, notes);
    }
    let mut reserved: Vec<Width> = Vec::new();
    let mut ends = place_greedy(items, segments, capacity, &reserved);
    for _ in 0..8 {
        let heights = footnote_heights(&ends, items, notes);
        if heights == reserved {
            break;
        }
        reserved = heights;
        ends = place_greedy(items, segments, capacity, &reserved);
        *passes += 1;
    }
    ends
}

/// Greedy fill for margin notes: the same capacity rule as `place_greedy`,
/// plus the margin-column fit test (ADR-0163). A single item always opens its
/// own page, so an oversized note does not loop or disappear.
fn greedy_margin(
    items: &[VItem],
    segments: &[(usize, usize)],
    capacity: Width,
    notes: &NoteMap,
) -> Vec<usize> {
    let mut ends = Vec::new();
    let limit = capacity.0 as i64;
    for &(start, end) in segments {
        if start == end {
            continue;
        }
        let mut page_start = start;
        let mut used = header_reserve(&items[start]).0 as i64
            + items[start].height.0 as i64
            + items[start].after.width.0 as i64;
        for (index, item) in items
            .iter()
            .enumerate()
            .skip(start + 1)
            .take(end - start - 1)
        {
            let next = used
                + item.before.width.0 as i64
                + item.height.0 as i64
                + item.after.width.0 as i64;
            if next + item.end_reserve.0 as i64 > limit
                || !margin_fits_slice(items, page_start, index + 1, capacity, notes)
            {
                ends.push(index);
                page_start = index;
                used = header_reserve(item).0 as i64
                    + item.height.0 as i64
                    + item.after.width.0 as i64;
            } else {
                used = next;
            }
        }
        if page_start < end {
            ends.push(end);
        }
    }
    ends
}

/// Margin-column fit for one candidate page slice `start..end`, using the same
/// natural-height and glue-stretch geometry as `place_segment`.
fn margin_fits_slice(
    items: &[VItem],
    start: usize,
    end: usize,
    capacity: Width,
    notes: &NoteMap,
) -> bool {
    if !notes.is_margin() {
        return true;
    }
    let capacity_units = capacity.0 as i64;
    let mut used = header_reserve(&items[start]).0 as i64;
    let mut stretch: i64 = 0;
    let mut cumulative_plus: i64 = 0;
    let mut seen: Vec<usize> = Vec::new();
    let mut anchors: Vec<MarginAnchor> = Vec::new();
    for j in start..end {
        let item = &items[j];
        let (line_top, anchor_cum, anchor_plus) = if j > start {
            let top = used + item.before.width.0 as i64;
            let cum = cumulative_plus;
            let plus = item.before.plus.0 as i64;
            used += item.before.width.0 as i64;
            stretch += plus;
            cumulative_plus += plus;
            (top, cum, plus)
        } else {
            (used, cumulative_plus, 0)
        };
        used += item.height.0 as i64 + item.after.width.0 as i64;
        stretch += item.after.plus.0 as i64;
        cumulative_plus += item.after.plus.0 as i64;
        for note in &item.notes {
            if !seen.contains(note) {
                seen.push(*note);
                anchors.push(MarginAnchor {
                    note: *note,
                    top: line_top,
                    cum: anchor_cum,
                    plus: anchor_plus,
                });
            }
        }
    }
    let free = (capacity_units - used - items[end.saturating_sub(1)].end_reserve.0 as i64).max(0);
    let delta = free.min(stretch);
    margin_fits(&anchors, delta, stretch, notes, capacity_units)
}

/// Cost of a finished pagination, for reporting and for the optimality test.
pub(crate) fn score_pages(
    ends: &[usize],
    items: &[VItem],
    notes: &NoteMap,
    capacity: Width,
    params: VerticalParams,
) -> i64 {
    let last = ends.len().saturating_sub(1);
    let mut total = 0i64;
    let mut previous = 0usize;
    for (index, &end) in ends.iter().enumerate() {
        let mut used: i64 = header_reserve(&items[previous]).0 as i64;
        let mut stretch: i64 = 0;
        let mut shrink: i64 = 0;
        for (offset, item) in items[previous..end].iter().enumerate() {
            if offset > 0 {
                used += item.before.width.0 as i64;
                stretch += item.before.plus.0 as i64;
                shrink += item.before.minus.0 as i64;
            }
            used += item.height.0 as i64 + item.after.width.0 as i64;
            stretch += item.after.plus.0 as i64;
            shrink += item.after.minus.0 as i64;
        }
        // Use the same denominator the DP scored with. Zero is a
        // page-relative body line, never the height of the block that opens
        // the page (D92).
        let body = match params.body_height.0 {
            height if height > 0 => height as i64,
            _ => (capacity.0 as i64 / 40).max(1),
        };
        let natural = used
            + items[end.saturating_sub(1)].end_reserve.0 as i64
            + page_note_height(previous, end, items, notes).0 as i64;
        let mut cost = params.page_weight;
        if index != last {
            let ends_table = match items.get(end.saturating_sub(1)).and_then(|item| item.table) {
                Some(here) => items
                    .get(end)
                    .and_then(|item| item.table)
                    .is_none_or(|next| next.id != here.id),
                None => false,
            };
            let here = items.get(end.saturating_sub(1)).and_then(|item| item.table);
            let first = here.and_then(|here| {
                items[previous..end]
                    .iter()
                    .find_map(|item| item.table.filter(|table| table.id == here.id))
            });
            // Only a table that continues from an earlier page may end a page
            // short for free; see the DP above.
            let table_continued =
                ends_table && matches!((here, first), (Some(_), Some(first)) if first.row > 0);
            if !table_continued {
                cost += page_badness(
                    natural,
                    capacity.0 as i64,
                    stretch,
                    shrink,
                    body,
                    params.badness_scale,
                );
            } else if let (Some(here), Some(first)) = (here, first) {
                let body_start = first.row.max(here.header_rows);
                if here.row_count.saturating_sub(body_start) < 2 {
                    cost += params.club_penalty;
                }
            }
            cost += items[previous..end]
                .iter()
                .filter(|item| item.penalty > 0)
                .map(|item| item.penalty)
                .sum::<i64>();
        }
        total += cost;
        previous = end;
    }
    total
}

/// Build the placed blocks for one page, slicing split paragraphs by line.
///
/// Stretchable glue is distributed into the free space of the page (never more
/// than `plus`), so a page with room to spare widens its block spacing instead
/// of leaving the slack at the bottom.
pub(crate) fn assemble_page_blocks(
    items: &[FlowItem],
    vertical: &[VItem],
    start: usize,
    end: usize,
    capacity: Width,
    note_height: Width,
    tables: &[TableHeader],
) -> (Vec<PlacedBlock>, Width) {
    let mut blocks: Vec<PlacedBlock> = Vec::new();
    let reserve = header_reserve(&vertical[start]);
    let mut used = Width::ZERO;
    if reserve.0 > 0 {
        if let Some(table) = vertical[start].table {
            if let Some(header) = tables.get(table.id as usize) {
                for block in &header.continuation {
                    blocks.push(block.clone());
                }
                for block in &header.blocks {
                    let mut placed = block.clone();
                    placed.y = placed.y + header.continuation_height;
                    blocks.push(placed);
                }
                used = Width(header.height.0 + header.continuation_height.0);
            }
        }
    }
    let mut index = start;

    let (natural, stretch) = page_fill(&vertical[start..end]);
    // A repeated header sits above the block stream, so it is not part of the
    // natural fill; a code fragment cut before its last line also needs the
    // closed-frame footer at the page bottom. Subtract both here or the
    // stretch would overshoot the box.
    let footer_reserve = vertical[end - 1].end_reserve;
    let free =
        (capacity.0 - note_height.0 - reserve.0 - footer_reserve.0 - natural.0).max(0) as i64;
    let delta = free.min(stretch);
    let mut cumulative = 0i64;

    while index < end {
        let item_index = vertical[index].item;
        let item = &items[item_index];
        if !blocks.is_empty() {
            let plus = vertical[index].before.plus.0 as i64;
            used = used + vertical[index].before.width;
            used = used + Width(stretch_share(delta, stretch, cumulative, plus));
            cumulative += plus;
        }
        let y = used;

        if item.parts.is_empty() {
            // A thematic break pushed to the top of a page would sit right
            // under the running-head rule and read as a double line. The
            // break is already attached to the following block with
            // keep-with-next; at a page top it has nothing to separate and is
            // dropped (ADR-0164).
            if index == start
                && item.keep_with_next
                && item
                    .blocks
                    .first()
                    .is_some_and(|block| block.kind == BoxKind::Rule)
            {
                index += 1;
                continue;
            }
            for block in &item.blocks {
                let mut placed = block.clone();
                placed.y = placed.y + y;
                blocks.push(placed);
            }
            used = used + vertical[index].height;
            let plus = vertical[index].after.plus.0 as i64;
            used = used + Width(stretch_share(delta, stretch, cumulative, plus));
            cumulative += plus;
            used = used + vertical[index].after.width;
            index += 1;
            continue;
        }

        // A table is one flow item split into row bands. Every break falls on
        // a row boundary that no cell spans, so the continuation can be built
        // by shifting whole cell blocks instead of clipping lines.
        if item.table.is_some() {
            let first_part = vertical[index].part;
            let cut = item
                .parts
                .iter()
                .take(first_part)
                .fold(Width::ZERO, |sum, part| sum + part.height);
            let top = used;
            let mut run = index;
            while run < end && vertical[run].item == item_index {
                if run > index {
                    let plus = vertical[run].before.plus.0 as i64;
                    used = used + vertical[run].before.width;
                    used = used + Width(stretch_share(delta, stretch, cumulative, plus));
                    cumulative += plus;
                }
                used = used + vertical[run].height;
                let plus = vertical[run].after.plus.0 as i64;
                used = used + Width(stretch_share(delta, stretch, cumulative, plus));
                cumulative += plus;
                used = used + vertical[run].after.width;
                run += 1;
            }
            let cut_end = cut + Width((used.0 - top.0).max(0));
            for block in &item.blocks {
                if block.y.0 + block.height.0 <= cut.0 {
                    continue;
                }
                if block.y.0 >= cut_end.0 {
                    continue;
                }
                let mut placed = block.clone();
                placed.y = placed.y - cut + top;
                blocks.push(placed);
            }
            // The table continues on the next page: close this band with the
            // table's outer rule, so the last line on the page is not a bare
            // row hanging at the margin.
            if vertical
                .get(run)
                .map(|next| next.item == item_index)
                .unwrap_or(false)
            {
                if let Some(table) = item.table {
                    if let Some(header) = tables.get(table.id as usize) {
                        let rule_y = Width(top.0 + (cut_end.0 - cut.0).max(0));
                        for block in &header.end_rule {
                            let mut placed = block.clone();
                            placed.y = placed.y + rule_y;
                            blocks.push(placed);
                        }
                    }
                }
            }
            index = run;
            continue;
        }

        // A code listing is a sequence of visual line parts with its frame
        // and padding rebuilt around each page fragment. Every fragment is a
        // closed panel: top rule, bottom rule and gutter, with the language
        // label on the first fragment and the `（续）` badge on later ones. The
        // template block keeps the original line geometry; only y positions
        // and the slice of lines change (ADR-0164).
        if let Some(code) = item.code.as_ref() {
            let template = &item.blocks[0];
            let first_part = vertical[index].part;
            let fragment_top = y;
            // A continuation fragment that opens a page begins below the top
            // rule, padding and badge reserved by `header_reserve`. The top
            // rule itself is drawn at the fragment top, so only the page-fill
            // accounting takes the reserve here.
            if index == start && first_part > 0 && reserve.0 > 0 {
                used = used + reserve;
            }
            let mut run = index;
            while run < end && vertical[run].item == item_index {
                if run > index {
                    let plus = vertical[run].before.plus.0 as i64;
                    used = used + vertical[run].before.width;
                    used = used + Width(stretch_share(delta, stretch, cumulative, plus));
                    cumulative += plus;
                }
                used = used + vertical[run].height;
                let plus = vertical[run].after.plus.0 as i64;
                used = used + Width(stretch_share(delta, stretch, cumulative, plus));
                cumulative += plus;
                used = used + vertical[run].after.width;
                run += 1;
            }
            let last_part = vertical[run - 1].part;
            let is_continuation = first_part > 0;
            let label_lines = code.label_lines as usize;
            let badge_overhead = code
                .badge
                .as_ref()
                .map(|badge| Width(badge.height.0 + badge.gap.0))
                .unwrap_or(Width::ZERO);
            let mut lines = Vec::new();
            if is_continuation {
                if let Some(badge) = &code.badge {
                    let mut line = badge.line.clone();
                    line.y = code.pad_top;
                    lines.push(line);
                }
            } else {
                for line_index in 0..label_lines.min(template.lines.len()) {
                    let mut line = template.lines[line_index].clone();
                    line.y = code.pad_top;
                    lines.push(line);
                }
            }
            let mut content_y = code.pad_top
                + if is_continuation {
                    badge_overhead
                } else {
                    code.label_overhead
                };
            for part in first_part..=last_part {
                let Some(placed) = template.lines.get(label_lines + part) else {
                    continue;
                };
                let mut line = placed.clone();
                line.y = content_y;
                content_y = content_y
                    + code
                        .line_heights
                        .get(part)
                        .copied()
                        .unwrap_or(placed.line.height);
                lines.push(line);
            }
            let block_height = content_y + code.pad_bottom;
            let mut block = template.clone();
            block.y = fragment_top + code.frame.code_y;
            block.height = block_height;
            block.lines = lines;
            block.marks = Vec::new();
            block.line_offset = first_part as u32;
            block.lines_total = code.line_heights.len() as u32;
            blocks.push(block);
            if code.frame.width.0 > 0 {
                let node = template.node;
                let frame = code.frame;
                let mut top = table_rule(
                    node,
                    frame.style,
                    frame.inset_left,
                    Width::ZERO,
                    frame.panel_width,
                    frame.width,
                );
                top.y = top.y + fragment_top;
                blocks.push(top);
                let mut bottom = table_rule(
                    node,
                    frame.style,
                    frame.inset_left,
                    Width(frame.code_y.0 + block_height.0),
                    frame.panel_width,
                    frame.width,
                );
                bottom.y = bottom.y + fragment_top;
                blocks.push(bottom);
                if let Some(x) = frame.gutter_x {
                    let mut gutter = table_rule(
                        node,
                        frame.style,
                        x,
                        frame.code_y,
                        frame.width,
                        block_height,
                    );
                    gutter.y = gutter.y + fragment_top;
                    blocks.push(gutter);
                }
            }
            // A fragment cut before the listing ends needs its bottom padding
            // and rule, which the page DP already charged as `end_reserve`.
            if vertical[run - 1].end_reserve.0 > 0 {
                used = used + vertical[run - 1].end_reserve;
            }
            index = run;
            continue;
        }

        let template = &item.blocks[0];
        let lines_total = template.lines.len() as u32;
        let first_part = vertical[index].part;
        let mut lines: Vec<PlacedLine> = Vec::new();
        let mut marks: Vec<Mark> = Vec::new();
        let mut line_y = Width::ZERO;
        let mut run = index;

        while run < end && vertical[run].item == item_index {
            let part = vertical[run].part;
            let line = &template.lines[part];
            lines.push(PlacedLine {
                y: line_y,
                hang: line.hang,
                line: line.line.clone(),
            });
            line_y = line_y + vertical[run].height;
            for mark in &template.marks {
                if mark.line as usize == part {
                    marks.push(*mark);
                }
            }
            if run > index {
                let plus = vertical[run].before.plus.0 as i64;
                used = used + vertical[run].before.width;
                used = used + Width(stretch_share(delta, stretch, cumulative, plus));
                cumulative += plus;
            }
            used = used + vertical[run].height;
            let plus = vertical[run].after.plus.0 as i64;
            used = used + Width(stretch_share(delta, stretch, cumulative, plus));
            cumulative += plus;
            used = used + vertical[run].after.width;
            run += 1;
        }

        let mut block = template.clone();
        block.y = y;
        block.height = line_y;
        block.lines = lines;
        block.marks = marks;
        block.line_offset = first_part as u32;
        block.lines_total = lines_total;
        blocks.push(block);
        index = run;
    }

    (blocks, used)
}

/// Natural page fill and total stretch of one page slice.
fn page_fill(items: &[VItem]) -> (Width, i64) {
    let mut natural: i64 = 0;
    let mut stretch: i64 = 0;
    for (offset, item) in items.iter().enumerate() {
        if offset > 0 {
            natural += item.before.width.0 as i64;
            stretch += item.before.plus.0 as i64;
        }
        natural += item.height.0 as i64;
        natural += item.after.width.0 as i64;
        stretch += item.after.plus.0 as i64;
    }
    let width = if natural > i32::MAX as i64 {
        i32::MAX
    } else {
        natural as i32
    };
    (Width(width), stretch)
}

fn stretch_share(delta: i64, total: i64, cumulative: i64, plus: i64) -> i32 {
    if total <= 0 || delta <= 0 || plus <= 0 {
        return 0;
    }
    let before = delta * cumulative / total;
    let after = delta * (cumulative + plus) / total;
    (after - before) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(height: i32, keep: bool) -> VItem {
        VItem {
            item: 0,
            part: 0,
            height: Width(height),
            before: Glue::ZERO,
            after: Glue::ZERO,
            notes: Vec::new(),
            penalty: 0,
            can_break: !keep,
            master: 0,
            table: None,
            start_reserve: Width::ZERO,
            end_reserve: Width::ZERO,
        }
    }

    fn table_row(height: i32, row: u32, row_count: u32) -> VItem {
        let mut item = item(height, false);
        item.table = Some(crate::TableContext {
            id: 0,
            row,
            row_count,
            header_rows: 1,
            header_height: Width::ZERO,
            continuation_height: Width::ZERO,
        });
        item
    }

    #[test]
    fn a_short_table_does_not_excuse_a_short_page() {
        // Header + three body rows (70 units), then fourteen paragraph lines.
        // Ending the page at the table is only free when the table continues
        // from an earlier page; here three more lines fit, so the DP must
        // fill the page instead of leaving a hole after the table.
        let mut items = vec![
            table_row(10, 0, 4),
            table_row(20, 1, 4),
            table_row(20, 2, 4),
            table_row(20, 3, 4),
        ];
        items.extend((0..14).map(|_| item(10, false)));
        let ends = place_kp(
            &items,
            &[(0, items.len())],
            Width(100),
            &notes(),
            VerticalParams::default_v1(),
        )
        .expect("feasible");
        assert!(
            ends[0] > 4,
            "the page must not break right after a table with room left: {ends:?}"
        );
    }

    fn notes() -> crate::NoteMap {
        crate::NoteMap {
            labels: Vec::new(),
            blocks: Vec::new(),
            placement: soma_template::FootnotePlacement::Footer,
            margin_width: Width::ZERO,
            margin_gap: Width::ZERO,
        }
    }

    #[test]
    fn page_badness_uses_the_given_body_height_not_the_first_item() {
        // A tall first item followed by three short ones. Breaking before the
        // second item leaves 5 units free; breaking after it leaves 2 units
        // free but pays a 400 penalty.
        let mut items = vec![
            item(15, false),
            item(3, false),
            item(3, false),
            item(3, false),
        ];
        items[1].penalty = 400;

        // Old behavior with a zero body height used the 15-unit first item
        // as the denominator, so the cheap first page won. The fallback is
        // now a page-relative body line (capacity/40), never the first item
        // (D92), so the 400 penalty is the cheaper choice.
        let first_item = place_kp(
            &items,
            &[(0, items.len())],
            Width(20),
            &notes(),
            VerticalParams::default_v1(),
        )
        .expect("feasible");
        assert_eq!(first_item, vec![2, 4]);

        // D92: a 3-unit body line makes the same gap costly enough that the
        // 400 penalty is the cheaper choice.
        let mut params = VerticalParams::default_v1();
        params.body_height = Width(3);
        let body_height =
            place_kp(&items, &[(0, items.len())], Width(20), &notes(), params).expect("feasible");
        assert_eq!(body_height, vec![2, 4]);
    }

    #[test]
    fn a_figure_and_its_caption_stay_together() {
        // figure + caption + figure + caption + paragraph. The first four fit
        // on a page; the paragraph does not, and no break may fall between a
        // figure and its caption.
        let items = vec![
            item(85_514, true),
            item(4_914, false),
            item(85_514, true),
            item(4_914, false),
            item(13_926, false),
        ];
        let ends = place_kp(
            &items,
            &[(0, items.len())],
            Width(194_600),
            &notes(),
            VerticalParams::default_v1(),
        )
        .expect("feasible");
        assert_eq!(ends, vec![4, 5]);

        // With room for everything, one page holds the whole run.
        let one = place_kp(
            &items,
            &[(0, items.len())],
            Width(200_000),
            &notes(),
            VerticalParams::default_v1(),
        )
        .expect("feasible");
        assert_eq!(one, vec![items.len()]);
    }

    #[test]
    fn debug_two_figures_with_paragraphs() {
        let items = vec![
            item(85_514, true),
            item(4_914, false),
            item(13_926, false),
            item(85_514, true),
            item(4_914, false),
            item(13_926, false),
        ];
        let ends = place_kp(
            &items,
            &[(0, items.len())],
            Width(194_600),
            &notes(),
            VerticalParams::default_v1(),
        )
        .expect("feasible");
        println!("ends={ends:?}");
    }

    #[test]
    fn a_page_never_ends_between_a_figure_and_its_caption() {
        // A page that can hold the figure but not the caption must move the
        // pair, not leave a lone figure at the foot.
        let items = vec![item(60_000, false), item(85_514, true), item(4_914, false)];
        let ends = place_kp(
            &items,
            &[(0, items.len())],
            Width(150_000),
            &notes(),
            VerticalParams::default_v1(),
        )
        .expect("feasible");
        assert_eq!(ends, vec![1, 3]);
    }
}
