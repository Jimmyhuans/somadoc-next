//! The fixture is real `pandoc -t json` output, so the test covers the shape
//! Pandoc 3 emits rather than a hand-written approximation.

use soma_doc::block::{Block, CellAlign};
use soma_doc::inline::{Inline, LineBreakKind};
use soma_doc::meta::Date;
use soma_pandoc::parse_pandoc_json;

const SAMPLE: &str = include_str!("fixtures/sample.json");

#[test]
fn metadata_reaches_the_cover_and_the_language_field() {
    let document = parse_pandoc_json(SAMPLE).expect("parse");
    assert_eq!(document.meta.language.as_deref(), Some("zh-CN"));
    assert_eq!(document.meta.date, Some(Date::new(2026, 12, 10)));
    assert_eq!(document.meta.authors.len(), 1);
    assert_eq!(document.meta.authors[0].name, "测试作者");
    assert_eq!(
        document.meta.authors[0].affiliation.as_deref(),
        Some("SOMA")
    );
    assert_eq!(document.meta.keywords, vec!["排版", "Pandoc", "中文"]);
    let cover = document.meta.cover.as_ref().expect("cover");
    assert_eq!(cover.title.as_deref(), Some("Pandoc 桥接样张"));
    assert_eq!(cover.subtitle.as_deref(), Some("从 Pandoc AST 到 DocIR"));
    assert_eq!(cover.authors, vec!["测试作者"]);
}

#[test]
fn the_sample_keeps_every_major_block_kind() {
    let document = parse_pandoc_json(SAMPLE).expect("parse");
    assert!(document
        .blocks
        .iter()
        .any(|block| matches!(block, Block::Heading(_))));
    assert!(document
        .blocks
        .iter()
        .any(|block| matches!(block, Block::Paragraph(_))));
    assert!(document
        .blocks
        .iter()
        .any(|block| matches!(block, Block::List(_))));
    assert!(document
        .blocks
        .iter()
        .any(|block| matches!(block, Block::Table(_))));
    assert!(document
        .blocks
        .iter()
        .any(|block| matches!(block, Block::CodeBlock(_))));
    assert!(document
        .blocks
        .iter()
        .any(|block| matches!(block, Block::MathBlock(_))));

    let table = document
        .blocks
        .iter()
        .find_map(|block| match block {
            Block::Table(table) => Some(table),
            _ => None,
        })
        .expect("table");
    assert_eq!(table.columns.len(), 3);
    assert_eq!(table.columns[0].align, CellAlign::Left);
    assert_eq!(table.columns[2].align, CellAlign::Right);
    assert_eq!(table.rows.len(), 3);
    assert!(table.rows[0].header);
}

#[test]
fn footnotes_and_nested_lists_survive() {
    let document = parse_pandoc_json(SAMPLE).expect("parse");
    assert_eq!(document.footnotes.len(), 1);
    assert_eq!(document.footnotes[0].label, "pandoc-note-1");
    let has_note_ref = document.blocks.iter().any(|block| match block {
        Block::Paragraph(paragraph) => paragraph
            .inlines
            .iter()
            .any(|inline| matches!(inline, Inline::FootnoteRef(_))),
        _ => false,
    });
    assert!(has_note_ref);

    let list = document
        .blocks
        .iter()
        .find_map(|block| match block {
            Block::List(list) => Some(list),
            _ => None,
        })
        .expect("list");
    assert!(list.items.iter().any(|item| item
        .blocks
        .iter()
        .any(|block| matches!(block, Block::List(_)))));
}

#[test]
fn definition_lists_are_run_in_items() {
    let document = parse_pandoc_json(SAMPLE).expect("parse");
    let list = document
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::List(list) => Some(list),
            _ => None,
        })
        .find(|list| {
            list.items
                .first()
                .is_some_and(|item| item.meta.attrs.role.as_deref() == Some("description"))
        })
        .expect("definition list");
    let Block::Paragraph(paragraph) = &list.items[0].blocks[0] else {
        panic!("paragraph");
    };
    assert!(matches!(paragraph.inlines[0], Inline::Strong(_)));
}

#[test]
fn inline_html_and_latex_are_semantic_not_visible_tags() {
    let document = parse_pandoc_json(SAMPLE).expect("parse");
    let paragraph = document
        .blocks
        .iter()
        .find_map(|block| match block {
            Block::Paragraph(paragraph)
                if paragraph
                    .inlines
                    .iter()
                    .any(|inline| matches!(inline, Inline::Strong(_))) =>
            {
                Some(paragraph)
            }
            _ => None,
        })
        .expect("paragraph");
    // The opening and closing `<strong>` tags Pandoc leaves in RawInline are
    // paired into one container, so neither tag is visible as text.
    assert!(!paragraph.inlines.iter().any(|inline| match inline {
        Inline::Text(text) => text.value.contains("<strong>") || text.value.contains("</strong>"),
        _ => false,
    }));
}

#[test]
fn line_blocks_keep_their_hard_breaks() {
    let source = r#"{
        "pandoc-api-version": [1, 23, 1],
        "meta": {},
        "blocks": [{"t": "LineBlock", "c": [
            [{"t": "Str", "c": "第一行"}],
            [{"t": "Str", "c": "第二行"}]
        ]}]
    }"#;
    let document = parse_pandoc_json(source).expect("parse");
    let Block::Paragraph(paragraph) = &document.blocks[0] else {
        panic!("paragraph");
    };
    assert!(paragraph.inlines.iter().any(|inline| matches!(
        inline,
        Inline::LineBreak(line) if line.kind == LineBreakKind::Hard
    )));
}

#[test]
fn the_document_validates_and_reloads_from_canonical_json() {
    let document = parse_pandoc_json(SAMPLE).expect("parse");
    document.validate().expect("valid DocIR");
    let canonical = document.canonical_json();
    let reloaded = soma_doc::Document::from_canonical_json(&canonical).expect("canonical");
    assert_eq!(reloaded.blocks.len(), document.blocks.len());
    assert_eq!(reloaded.footnotes.len(), document.footnotes.len());
}
