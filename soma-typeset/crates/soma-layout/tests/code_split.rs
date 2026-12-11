//! Tall code panels split; short ones stay one panel.

mod common;

use common::{document, engine, metrics, styled, TIGHT};
use soma_doc::block::{CodeBlock, Heading};
use soma_doc::node::NodeMeta;
use soma_doc::Block;
use soma_layout::{layout, BoxKind, TextSource};

fn dense_code(lines: usize) -> Block {
    let mut value = String::new();
    for index in 0..lines {
        if index > 0 {
            value.push('\n');
        }
        value.push_str(&format!("let value_{index} = {index};"));
    }
    Block::CodeBlock(CodeBlock::new(
        NodeMeta::synthesized(),
        Some(String::from("rust")),
        value,
    ))
}

#[test]
fn a_short_code_panel_stays_one_panel() {
    let doc = document(vec![dense_code(3)]);
    let styled = styled(&doc, TIGHT);
    let page = layout(&doc, &styled, &metrics(), &engine()).expect("layout");
    let panels: Vec<_> = page
        .pages
        .iter()
        .flat_map(|page| page.blocks.iter())
        .filter(|block| block.kind == BoxKind::Code)
        .collect();
    assert_eq!(panels.len(), 1, "a panel that fits is not cut");
}

#[test]
fn a_heading_does_not_orphan_before_a_tall_code_panel() {
    let heading = Block::Heading(Heading::new(
        NodeMeta::synthesized(),
        2,
        vec![soma_doc::Text::new(NodeMeta::synthesized(), "长代码框").into()],
    ));
    let doc = document(vec![heading, dense_code(80)]);
    let styled = styled(&doc, TIGHT);
    let heading_style = styled
        .style_of(doc.blocks[0].meta().id)
        .and_then(|id| styled.style(id))
        .expect("heading style");
    assert!(
        heading_style.keep_with_next,
        "fixture heading keeps with next"
    );
    let page = layout(&doc, &styled, &metrics(), &engine()).expect("layout");
    for page in &page.pages {
        let last = page.blocks.last().expect("page has blocks");
        assert_ne!(
            last.kind,
            BoxKind::Heading,
            "page {} ends with a heading whose code panel starts on the next page",
            page.number
        );
    }
}

#[test]
fn a_continued_code_panel_carries_a_badge() {
    let doc = document(vec![dense_code(160)]);
    let styled = styled(&doc, TIGHT);
    let page = layout(&doc, &styled, &metrics(), &engine()).expect("layout");
    let panels: Vec<_> = page
        .pages
        .iter()
        .flat_map(|page| page.blocks.iter())
        .filter(|block| block.kind == BoxKind::Code)
        .collect();
    assert!(panels.len() >= 2, "the tall panel continues");
    let text = |block: &soma_layout::PlacedBlock| {
        let mut out = String::new();
        for placed in &block.lines {
            for atom in &placed.line.boxes {
                out.push_str(page.text.atom_text(block.node, atom.atom));
            }
        }
        out
    };
    assert!(
        !text(panels[0]).contains("（续）"),
        "the first fragment is not a continuation"
    );
    for panel in &panels[1..] {
        assert!(
            text(panel).contains("（续）"),
            "every continuation fragment repeats the badge"
        );
    }
}

#[test]
fn a_tall_code_panel_splits_and_never_overflows() {
    let doc = document(vec![dense_code(160)]);
    let styled = styled(&doc, TIGHT);
    let page = layout(&doc, &styled, &metrics(), &engine()).expect("layout");
    let content_height = page.page.content_height();
    assert!(page.page_count() >= 2, "the panel must continue");
    let mut panels = 0;
    for page in &page.pages {
        assert!(!page.overflow, "page {} overflows", page.number);
        for block in &page.blocks {
            if block.kind == BoxKind::Code {
                panels += 1;
                assert!(
                    block.height.0 <= content_height.0,
                    "a split panel fits the page"
                );
                assert!(block.y.0 + block.height.0 <= content_height.0);
            }
        }
    }
    assert!(panels >= 2, "the tall panel becomes several panels");
}
