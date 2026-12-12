//! Rowspan grids and repeated table headers.

mod common;

use common::{document, engine, metrics, styled, text, TIGHT};
use soma_doc::block::{Cell, Column, Paragraph, Row, Table};
use soma_doc::node::NodeMeta;
use soma_doc::{Block, CellAlign};
use soma_layout::{layout, BoxKind, TextSource};

fn cell(value: &str, colspan: u16, rowspan: u16) -> Cell {
    cell_with_id(value, colspan, rowspan).0
}

/// The placed block's node is the paragraph inside the cell, not the cell.
fn cell_with_id(value: &str, colspan: u16, rowspan: u16) -> (Cell, soma_doc::NodeId) {
    let paragraph = Paragraph::new(NodeMeta::synthesized(), vec![text(value)]);
    let id = paragraph.meta.id;
    (
        Cell::new(NodeMeta::synthesized(), vec![Block::Paragraph(paragraph)])
            .with_spans(colspan, rowspan),
        id,
    )
}

fn columns(count: usize) -> Vec<Column> {
    (0..count)
        .map(|_| Column::new(NodeMeta::synthesized(), CellAlign::Default))
        .collect()
}

fn block_text(layout: &soma_layout::PagedLayout, block: &soma_layout::PlacedBlock) -> String {
    let mut out = String::new();
    for placed in &block.lines {
        for atom in &placed.line.boxes {
            out.push_str(layout.text.atom_text(block.node, atom.atom));
        }
    }
    out
}

const CELL_GAP: &str = r#"
name: cell-gap
page:
  size: custom
  width: 100mm
  height: 80mm
  margin: 4mm
styles:
  - selector:
      element: document
    declarations:
      font-size: 10.5pt
      line-height: 1.6
  - selector:
      element: paragraph
      within: cell
    declarations:
      first-indent: 0
      space-before: 0.5em
      space-after: 0.5em
"#;

#[test]
fn cell_vertical_margins_reach_the_row_height() {
    let table = Table::new(
        NodeMeta::synthesized(),
        columns(1),
        vec![
            Row::new(NodeMeta::synthesized(), false, vec![cell("甲", 1, 1)]),
            Row::new(NodeMeta::synthesized(), false, vec![cell("乙", 1, 1)]),
        ],
    );
    let doc = document(vec![Block::Table(table)]);
    let styled = styled(&doc, CELL_GAP);
    let layout = layout(&doc, &styled, &metrics(), &engine()).expect("layout");
    let blocks: Vec<&soma_layout::PlacedBlock> = layout.pages[0]
        .blocks
        .iter()
        .filter(|block| block.kind == BoxKind::TableCell)
        .collect();
    let first = blocks
        .iter()
        .find(|block| block_text(&layout, block) == "甲")
        .expect("first row");
    let second = blocks
        .iter()
        .find(|block| block_text(&layout, block) == "乙")
        .expect("second row");
    assert!(
        second.y.0 > first.y.0 + first.height.0,
        "a one-line row must leave room below the text: {} vs {} + {}",
        second.y.0,
        first.y.0,
        first.height.0
    );
}

#[test]
fn cell_lines_centre_their_leading() {
    // A one-line cell has no next line on the page grid to reach; its extra
    // leading is split above and below the glyphs so the text sits between
    // the rules (ADR-0156).
    let table = Table::new(
        NodeMeta::synthesized(),
        columns(1),
        vec![Row::new(
            NodeMeta::synthesized(),
            false,
            vec![cell("甲", 1, 1)],
        )],
    );
    let doc = document(vec![Block::Table(table)]);
    let styled = styled(&doc, TIGHT);
    let layout = layout(&doc, &styled, &metrics(), &engine()).expect("layout");
    let block = layout.pages[0]
        .blocks
        .iter()
        .find(|block| block.kind == BoxKind::TableCell)
        .expect("cell block");
    let line = &block.lines[0];
    let extra = line.line.height.0 - line.line.ascent.0 - line.line.descent.0;
    assert!(extra > 0, "the test font must have leading to split");
    assert_eq!(
        line.y.0,
        extra / 2,
        "half the line-box leading sits above the glyphs"
    );
}

#[test]
fn a_rowspan_cell_covers_its_rows_without_overlap() {
    let tall_text = "跨行内容".repeat(12);
    let (tall, _) = cell_with_id(&tall_text, 1, 2);
    let (top, _) = cell_with_id("右上", 1, 1);
    let (bottom, _) = cell_with_id("右下", 1, 1);

    let table = Table::new(
        NodeMeta::synthesized(),
        columns(2),
        vec![
            Row::new(NodeMeta::synthesized(), false, vec![tall, top]),
            Row::new(NodeMeta::synthesized(), false, vec![bottom]),
        ],
    );
    let doc = document(vec![Block::Table(table)]);
    let styled = styled(&doc, TIGHT);
    let layout = layout(&doc, &styled, &metrics(), &engine()).expect("layout");

    let blocks = &layout.pages[0].blocks;
    let find = |value: &str| {
        blocks
            .iter()
            .find(|block| block.kind == BoxKind::TableCell && block_text(&layout, block) == value)
            .unwrap_or_else(|| panic!("cell block {value}"))
    };
    let tall = find(&tall_text);
    let top = find("右上");
    let bottom = find("右下");

    assert_eq!(block_text(&layout, tall), tall_text);
    assert_eq!(tall.x.0, 0);
    // A long first column takes most of the measure (D90), so the second
    // column starts where the first ends.
    assert_eq!(top.x.0, tall.width.0);
    assert_eq!(bottom.x.0, top.x.0);
    assert_eq!(
        top.x.0 + top.width.0,
        layout.page.content_width().0,
        "the table fills the measure"
    );
    assert!(
        bottom.y.0 >= top.y.0 + top.height.0,
        "row 1 must start below row 0"
    );
    assert!(
        tall.y.0 + tall.height.0 >= bottom.y.0 + bottom.height.0,
        "the spanning cell must cover the rows it spans"
    );
    let spanning_blocks = layout
        .pages
        .iter()
        .flat_map(|page| page.blocks.iter())
        .filter(|block| block.kind == BoxKind::TableCell)
        .filter(|block| block_text(&layout, block) == tall_text)
        .count();
    assert_eq!(
        spanning_blocks, 1,
        "the spanning cell is emitted once, not once per row"
    );
}

#[test]
fn a_repeated_header_appears_on_every_table_page() {
    let (header, _) = cell_with_id("表头", 1, 1);
    let mut rows = vec![Row::new(NodeMeta::synthesized(), true, vec![header])];
    for index in 0..40 {
        rows.push(Row::new(
            NodeMeta::synthesized(),
            false,
            vec![cell(&format!("第{index}行"), 1, 1)],
        ));
    }
    let table = Table::new(NodeMeta::synthesized(), columns(1), rows);
    let doc = document(vec![Block::Table(table)]);
    let styled = styled(&doc, TIGHT);
    let layout = layout(&doc, &styled, &metrics(), &engine()).expect("layout");

    assert!(layout.page_count() >= 3, "the table must span pages");
    for page in &layout.pages {
        let cells: Vec<_> = page
            .blocks
            .iter()
            .filter(|block| block.kind == BoxKind::TableCell)
            .collect();
        assert!(!cells.is_empty(), "page {} has no table cells", page.number);
        let header = cells
            .iter()
            .find(|block| block_text(&layout, block) == "表头")
            .unwrap_or_else(|| panic!("page {} has no repeated header", page.number));
        let label = page
            .blocks
            .iter()
            .find(|block| block_text(&layout, block) == "续表");
        let offset = if page.number == 1 {
            0
        } else {
            let label = label.unwrap_or_else(|| panic!("page {} has no 续表", page.number));
            assert_eq!(label.y.0, 0, "续表 sits at the page's top-left");
            label.height.0
        };
        assert_eq!(
            header.y.0, offset,
            "the repeated header starts below the 续表 marker"
        );
        assert_eq!(block_text(&layout, header), "表头");
        let first_content = cells
            .iter()
            .find(|block| block_text(&layout, block) != "表头")
            .expect("content row");
        assert!(
            first_content.y.0 >= header.height.0,
            "content must start below the repeated header"
        );
    }

    assert!(layout.pages.iter().all(|page| !page.overflow));
    assert!(layout
        .pages
        .iter()
        .all(|page| page.used_height.0 <= layout.page.content_height().0));
}

#[test]
fn a_repeated_header_keeps_its_rules_on_continuation_pages() {
    let source = TIGHT.replace(
        "styles:",
        "table:\n  outer-rule-width: 0.8pt\n  header-rule-width: 0.6pt\nstyles:",
    );
    let (header, _) = cell_with_id("表头", 1, 1);
    let mut rows = vec![Row::new(NodeMeta::synthesized(), true, vec![header])];
    for index in 0..40 {
        rows.push(Row::new(
            NodeMeta::synthesized(),
            false,
            vec![cell(&format!("第{index}行"), 1, 1)],
        ));
    }
    let table = Table::new(NodeMeta::synthesized(), columns(1), rows);
    let doc = document(vec![Block::Table(table)]);
    let styled = styled(&doc, &source);
    let layout = layout(&doc, &styled, &metrics(), &engine()).expect("layout");

    assert!(layout.page_count() >= 3, "the table must span pages");
    for page in layout.pages.iter().skip(1) {
        let cells: Vec<_> = page
            .blocks
            .iter()
            .filter(|block| block.kind == BoxKind::TableCell)
            .collect();
        let first = cells
            .iter()
            .min_by_key(|block| block.y.0)
            .unwrap_or_else(|| panic!("page {} has no table cells", page.number));
        let label = page
            .blocks
            .iter()
            .find(|block| block_text(&layout, block) == "续表")
            .unwrap_or_else(|| panic!("page {} has no 续表", page.number));
        assert_eq!(label.y.0, 0, "续表 sits at the page's top-left");
        assert_eq!(
            block_text(&layout, first),
            "表头",
            "page {} must start with the repeated header",
            page.number
        );
        assert!(
            page.blocks
                .iter()
                .any(|block| { block.kind == BoxKind::TableRule && block.y.0 == label.height.0 }),
            "page {} must redraw the table's top rule above the header",
            page.number
        );
        if page.number < layout.page_count() {
            let last_bottom = cells
                .iter()
                .map(|block| block.y.0 + block.height.0)
                .max()
                .unwrap_or(0);
            assert!(
                page.blocks
                    .iter()
                    .any(|block| block.kind == BoxKind::TableRule && block.y.0 >= last_bottom),
                "page {} closes a continued table band with an outer rule",
                page.number
            );
        }
    }
}

#[test]
fn a_width_hint_widens_its_column() {
    let narrow = Table::new(
        NodeMeta::synthesized(),
        columns(2),
        vec![Row::new(
            NodeMeta::synthesized(),
            false,
            vec![cell("甲乙", 1, 1), cell("丙丁", 1, 1)],
        )],
    );
    let hint = Table::new(
        NodeMeta::synthesized(),
        vec![
            Column::new(NodeMeta::synthesized(), CellAlign::Default).with_share(700),
            Column::new(NodeMeta::synthesized(), CellAlign::Default),
        ],
        vec![Row::new(
            NodeMeta::synthesized(),
            false,
            vec![cell("甲乙", 1, 1), cell("丙丁", 1, 1)],
        )],
    );
    let widths = |table: Table| {
        let doc = document(vec![Block::Table(table)]);
        let styled = styled(&doc, TIGHT);
        let layout = layout(&doc, &styled, &metrics(), &engine()).expect("layout");
        let mut starts: Vec<i32> = layout.pages[0]
            .blocks
            .iter()
            .filter(|block| block.kind == BoxKind::TableCell)
            .map(|block| block.x.0)
            .collect();
        starts.sort_unstable();
        starts
    };

    let plain = widths(narrow);
    let shared = widths(hint);
    assert_eq!(plain.len(), 2);
    assert_eq!(shared.len(), 2);
    assert!(
        shared[1] > plain[1],
        "a 700‰ hint makes the second column start further right: {plain:?} vs {shared:?}"
    );
}
