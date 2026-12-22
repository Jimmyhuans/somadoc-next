//! ADR-0163: footnotes in the right margin column.

mod common;

use common::{document, engine, metrics, paragraph, paragraph_with, styled, text};

use soma_doc::block::Paragraph;
use soma_doc::inline::FootnoteRef;
use soma_doc::node::NodeMeta;
use soma_doc::{Block, Document, FootnoteDef};
use soma_layout::{
    footnote_number_column, layout_with, BoxKind, PaginationStrategy, VerticalParams,
};
use soma_template::FootnotePlacement;

const MARGIN: &str = r#"
name: margin-notes
page:
  size: custom
  width: 120mm
  height: 40mm
  margin: 4mm
footnote:
  numbering: document
  placement: margin
  margin-width: 30mm
styles:
  - selector:
      element: document
    declarations:
      font-size: 10pt
      line-height: 1.5
      align: justify
  - selector:
      element: paragraph
    declarations:
      first-indent: 0
      indent-right: 32mm
      space-before: 0
      space-after: 0
  - selector:
      element: footnote
    declarations:
      font-size: 8pt
      line-height: 1.4
  - selector:
      element: paragraph
      within: footnote
    declarations:
      first-indent: 0
      indent-left: 0
      indent-right: 0
      space-before: 0
      space-after: 0
"#;

fn note_document(paragraphs: Vec<Block>, label: &str, note: &str) -> Document {
    let mut doc = document(paragraphs);
    doc.push_footnote(FootnoteDef::new(
        NodeMeta::synthesized(),
        label,
        vec![Block::Paragraph(Paragraph::new(
            NodeMeta::synthesized(),
            vec![text(note)],
        ))],
    ));
    doc.renumber();
    doc
}

fn layout_margin(doc: &Document) -> soma_layout::PagedLayout {
    let styled = styled(doc, MARGIN);
    layout_with(
        doc,
        &styled,
        &metrics(),
        &engine(),
        PaginationStrategy::VerticalKp,
        VerticalParams::default_v1(),
    )
    .expect("margin layout")
}

#[test]
fn a_margin_note_sits_in_the_right_column_at_its_reference_line() {
    let doc = note_document(
        vec![paragraph_with(vec![
            text("正文"),
            FootnoteRef::new(NodeMeta::synthesized(), "n").into(),
            text("继续。"),
        ])],
        "n",
        "边注内容。",
    );
    let styled = styled(&doc, MARGIN);
    let layout = layout_with(
        &doc,
        &styled,
        &metrics(),
        &engine(),
        PaginationStrategy::VerticalKp,
        VerticalParams::default_v1(),
    )
    .expect("layout");
    assert_eq!(layout.footnote_placement, FootnotePlacement::Margin);

    let page = &layout.pages[0];
    assert_eq!(page.footnote_height.0, 0, "no bottom footnote reservation");
    assert_eq!(page.footnote_numbers, vec![Some(1)]);
    assert_eq!(page.footnotes.len(), 1);
    let block = &page.footnotes[0];
    assert_eq!(block.kind, BoxKind::Footnote);

    let content_width = layout.page.content_width().0;
    let margin_width = styled.footnote_margin_width().0;
    let font_size = styled
        .style(block.style)
        .expect("the footnote style")
        .font_size;
    let column = footnote_number_column(font_size);
    let margin_x = content_width - margin_width;

    assert_eq!(
        block.x.0,
        margin_x + column.0,
        "the note text starts after the number gutter inside the margin column"
    );
    assert!(block.x.0 + block.width.0 <= content_width);
    assert_eq!(block.y.0, page.blocks[0].y.0, "top-aligned with the line");
    assert!(block.y.0 + block.height.0 <= layout.page.content_height().0);
    assert_eq!(page.blocks[0].marks[0].number, 1);
}

#[test]
fn a_note_that_would_overflow_the_page_moves_its_line_to_the_next_page() {
    let mut blocks = Vec::new();
    for _ in 0..4 {
        blocks.push(paragraph("普通段落。"));
    }
    blocks.push(paragraph_with(vec![
        text("带边注的段落"),
        FootnoteRef::new(NodeMeta::synthesized(), "long").into(),
        text("。"),
    ]));
    let note = "边注".repeat(10);
    let doc = note_document(blocks, "long", &note);
    let styled = styled(&doc, MARGIN);

    for strategy in [PaginationStrategy::VerticalKp, PaginationStrategy::Greedy] {
        let layout = layout_with(
            &doc,
            &styled,
            &metrics(),
            &engine(),
            strategy,
            VerticalParams::default_v1(),
        )
        .expect("layout");
        assert!(
            layout.pages.len() >= 2,
            "the margin note must push the last paragraph to page 2 ({strategy:?})"
        );
        assert!(
            layout.pages[0].footnotes.is_empty(),
            "page 1 must not start the long note ({strategy:?})"
        );
        for page in &layout.pages {
            for block in &page.footnotes {
                assert!(
                    block.y.0 + block.height.0 <= layout.page.content_height().0,
                    "note stays inside the content box ({strategy:?}, page {}, y={}, h={}, cap={}, notes={})",
                    page.number,
                    block.y.0,
                    block.height.0,
                    layout.page.content_height().0,
                    page.footnotes.len()
                );
            }
            assert!(!page.overflow);
        }
        assert!(
            layout.pages.iter().any(|page| !page.footnotes.is_empty()),
            "the note is placed on a later page ({strategy:?})"
        );
    }
}

#[test]
fn notes_on_the_same_line_stack_with_a_gap() {
    let doc = note_document(
        vec![paragraph_with(vec![
            text("一句"),
            FootnoteRef::new(NodeMeta::synthesized(), "a").into(),
            FootnoteRef::new(NodeMeta::synthesized(), "b").into(),
            text("话。"),
        ])],
        "a",
        "第一条。",
    );
    let mut doc = doc;
    doc.push_footnote(FootnoteDef::new(
        NodeMeta::synthesized(),
        "b",
        vec![Block::Paragraph(Paragraph::new(
            NodeMeta::synthesized(),
            vec![text("第二条。")],
        ))],
    ));
    doc.renumber();
    let layout = layout_margin(&doc);
    let page = &layout.pages[0];
    assert_eq!(page.footnotes.len(), 2);
    let first = &page.footnotes[0];
    let second = &page.footnotes[1];
    assert!(
        second.y.0 >= first.y.0 + first.height.0,
        "the second note starts below the first: {} vs {}",
        second.y.0,
        first.y.0 + first.height.0
    );
    assert_eq!(page.footnote_numbers, vec![Some(1), Some(2)]);
}

#[test]
fn footer_templates_keep_the_bottom_area() {
    let source = MARGIN.replace(
        "  placement: margin\n  margin-width: 30mm",
        "  placement: footer",
    );
    let doc = note_document(
        vec![paragraph_with(vec![
            text("正文"),
            FootnoteRef::new(NodeMeta::synthesized(), "n").into(),
        ])],
        "n",
        "脚注。",
    );
    let styled = styled(&doc, &source);
    let layout = layout_with(
        &doc,
        &styled,
        &metrics(),
        &engine(),
        PaginationStrategy::VerticalKp,
        VerticalParams::default_v1(),
    )
    .expect("layout");
    assert_eq!(layout.footnote_placement, FootnotePlacement::Footer);
    let page = &layout.pages[0];
    assert!(page.footnote_height.0 > 0);
    assert_eq!(page.footnotes.len(), 1);
    assert_eq!(page.footnotes[0].x.0, {
        let font_size = styled
            .style(page.footnotes[0].style)
            .expect("style")
            .font_size;
        footnote_number_column(font_size).0
    });
}

#[test]
fn an_overlong_single_note_marks_the_page_overflow() {
    let doc = note_document(
        vec![paragraph_with(vec![
            text("正文"),
            FootnoteRef::new(NodeMeta::synthesized(), "huge").into(),
        ])],
        "huge",
        &"很长的边注。".repeat(80),
    );
    let layout = layout_margin(&doc);
    assert_eq!(layout.pages.len(), 1);
    assert!(layout.pages[0].overflow);
    assert!(!layout.pages[0].footnotes.is_empty());
}
