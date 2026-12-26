//! Tall code panels split; short ones stay one panel.

mod common;

use common::{document, engine, metrics, paragraph, styled, TIGHT};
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

const NUMBERS: &str = r##"
name: numbers
page:
  size: custom
  width: 100mm
  height: 100mm
  margin: 4mm
styles:
  - selector:
      element: document
    declarations:
      font-size: 10.5pt
      line-height: 1.6
      align: left
  - selector:
      element: codeBlock
    declarations:
      family: mono
      font-size: 8.75pt
      line-height: 1.4
      align: left
      line-numbers: true
      code-rules: true
  - selector:
      element: codeLineNumber
    declarations:
      family: mono
      font-size: 7.5pt
  - selector:
      element: codeRule
    declarations:
      rule-width: 0.5pt
      color: "#999999"
"##;

#[test]
fn a_code_panel_numbers_each_source_line() {
    let doc = document(vec![dense_code(3)]);
    let styled = styled(&doc, NUMBERS);
    let code_style = styled
        .style_of(doc.blocks[0].meta().id)
        .and_then(|id| styled.style(id))
        .expect("code style");
    assert!(code_style.line_numbers, "the template turns numbering on");
    let page = layout(&doc, &styled, &metrics(), &engine()).expect("layout");
    let panel = page
        .pages
        .iter()
        .flat_map(|page| page.blocks.iter())
        .find(|block| block.kind == BoxKind::Code)
        .expect("a code panel");
    let text = |placed: &soma_layout::PlacedLine| {
        let mut out = String::new();
        for atom in &placed.line.boxes {
            out.push_str(page.text.atom_text(panel.node, atom.atom));
        }
        out
    };
    let lines: Vec<String> = panel.lines.iter().map(text).collect();
    assert_eq!(lines.len(), 3, "one source line per line");
    assert!(lines[0].starts_with('1'), "first number: {}", lines[0]);
    assert!(lines[1].starts_with('2'), "second number: {}", lines[1]);
    assert!(lines[2].starts_with('3'), "third number: {}", lines[2]);
}

#[test]
fn a_wrapped_source_line_gets_one_number() {
    let words = "alpha ".repeat(40);
    let value = format!("let value = \"{words}\";");
    let doc = document(vec![Block::CodeBlock(CodeBlock::new(
        NodeMeta::synthesized(),
        Some(String::from("rust")),
        value,
    ))]);
    let styled = styled(&doc, NUMBERS);
    let page = layout(&doc, &styled, &metrics(), &engine()).expect("layout");
    let panel = page
        .pages
        .iter()
        .flat_map(|page| page.blocks.iter())
        .find(|block| block.kind == BoxKind::Code)
        .expect("a code panel");
    assert!(panel.lines.len() > 1, "the source line wraps");
    let text = |placed: &soma_layout::PlacedLine| {
        let mut out = String::new();
        for atom in &placed.line.boxes {
            out.push_str(page.text.atom_text(panel.node, atom.atom));
        }
        out
    };
    assert!(text(&panel.lines[0]).starts_with('1'));
    for line in &panel.lines[1..] {
        assert!(
            !text(line).starts_with('2'),
            "a wrapped continuation line has no number: {}",
            text(line)
        );
    }
}

#[test]
fn a_framed_code_panel_draws_top_bottom_and_gutter_rules() {
    let doc = document(vec![dense_code(3)]);
    let styled = styled(&doc, NUMBERS);
    let paged = layout(&doc, &styled, &metrics(), &engine()).expect("layout");
    let page = &paged.pages[0];
    let code = page
        .blocks
        .iter()
        .find(|block| block.kind == BoxKind::Code)
        .expect("a code panel");
    let rules: Vec<_> = page
        .blocks
        .iter()
        .filter(|block| block.kind == BoxKind::TableRule)
        .collect();
    assert_eq!(rules.len(), 3, "top, bottom and gutter rules");
    let top = rules.iter().find(|rule| rule.y.0 == 0).expect("top rule");
    assert_eq!(top.width.0, code.width.0);
    let bottom = rules
        .iter()
        .find(|rule| rule.y.0 == code.y.0 + code.height.0)
        .expect("bottom rule");
    assert_eq!(bottom.width.0, code.width.0);
    let gutter = rules
        .iter()
        .find(|rule| rule.height.0 == code.height.0)
        .expect("gutter rule");
    assert!(gutter.x.0 > 0 && gutter.x.0 < code.x.0 + code.width.0);
    let number = &code.lines[0].line.boxes[0];
    assert!(
        gutter.x.0 >= number.x.0 + number.advance.0,
        "the gutter rule sits after the numbers"
    );
}

#[test]
fn line_numbers_continue_across_a_page_split() {
    let doc = document(vec![dense_code(60)]);
    let styled = styled(&doc, NUMBERS);
    let paged = layout(&doc, &styled, &metrics(), &engine()).expect("layout");
    assert!(paged.page_count() >= 2, "the panel continues");
    let mut numbers = Vec::new();
    for sheet in &paged.pages {
        for block in sheet
            .blocks
            .iter()
            .filter(|block| block.kind == BoxKind::Code)
        {
            for placed in &block.lines {
                let mut text = String::new();
                for atom in &placed.line.boxes {
                    text.push_str(paged.text.atom_text(block.node, atom.atom));
                }
                let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
                if let Ok(number) = digits.parse::<u32>() {
                    numbers.push(number);
                }
            }
        }
        assert_eq!(
            sheet
                .blocks
                .iter()
                .filter(|block| block.kind == BoxKind::TableRule)
                .count(),
            3,
            "each fragment keeps its own frame"
        );
    }
    assert_eq!(
        numbers,
        (1..=60).collect::<Vec<u32>>(),
        "every source line keeps its number across the split"
    );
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

#[test]
fn a_code_panel_splits_mid_page_at_a_source_boundary() {
    let doc = document(vec![paragraph(&"中".repeat(180)), dense_code(20)]);
    let styled = styled(&doc, NUMBERS);
    let paged = layout(&doc, &styled, &metrics(), &engine()).expect("layout");
    assert!(
        paged.page_count() >= 2,
        "the listing continues on the next page"
    );

    let panels: Vec<_> = paged
        .pages
        .iter()
        .flat_map(|page| page.blocks.iter())
        .filter(|block| block.kind == BoxKind::Code)
        .collect();
    assert!(
        panels.len() >= 2,
        "a panel too tall for the rest of the page splits"
    );
    assert_eq!(panels[0].line_offset, 0);
    assert!(panels[0].y.0 > 0, "the listing starts below the paragraph");
    assert!(
        panels[1].line_offset > 0,
        "the next fragment is a continuation"
    );

    let first_page = &paged.pages[0];
    let rules: Vec<_> = first_page
        .blocks
        .iter()
        .filter(|block| block.kind == BoxKind::TableRule)
        .collect();
    assert_eq!(rules.len(), 3, "the first fragment keeps its closed frame");
    assert!(
        rules
            .iter()
            .any(|rule| rule.y.0 == panels[0].y.0 + panels[0].height.0),
        "the fragment closes with a bottom rule before the page ends"
    );

    let second_page = &paged.pages[1];
    let second_rules: Vec<_> = second_page
        .blocks
        .iter()
        .filter(|block| block.kind == BoxKind::TableRule)
        .collect();
    assert_eq!(second_rules.len(), 3, "the continuation has its own frame");
    assert!(
        second_rules.iter().any(|rule| rule.y.0 == 0),
        "the continuation opens with a top rule at the page top"
    );
}

#[test]
fn a_code_fragment_keeps_at_least_two_code_lines() {
    let doc = document(vec![dense_code(80)]);
    let styled = styled(&doc, NUMBERS);
    let paged = layout(&doc, &styled, &metrics(), &engine()).expect("layout");
    let panels: Vec<_> = paged
        .pages
        .iter()
        .flat_map(|page| page.blocks.iter())
        .filter(|block| block.kind == BoxKind::Code)
        .collect();
    assert!(panels.len() >= 2);
    for (index, panel) in panels.iter().enumerate() {
        if panel.lines_total < 3 {
            continue;
        }
        let next_offset = panels
            .get(index + 1)
            .map(|next| next.line_offset)
            .filter(|offset| *offset > panel.line_offset)
            .unwrap_or(panel.lines_total);
        let lines = next_offset - panel.line_offset;
        assert!(
            lines >= 2,
            "fragment {} of {} has only {lines} code line(s)",
            index,
            panels.len()
        );
    }
}

#[test]
fn an_oversized_bracketed_function_falls_back_to_line_breaks() {
    let mut value = String::from("fn giant() {\n");
    for index in 0..60 {
        value.push_str(&format!("    let value_{index} = {index};\n"));
    }
    value.push('}');
    let doc = document(vec![Block::CodeBlock(CodeBlock::new(
        NodeMeta::synthesized(),
        Some(String::from("rust")),
        value,
    ))]);
    let styled = styled(&doc, TIGHT);
    let paged = layout(&doc, &styled, &metrics(), &engine()).expect("layout");
    assert!(paged.page_count() >= 2, "the function spans pages");
    assert!(
        paged.pages.iter().all(|page| !page.overflow),
        "the fallback splits the oversized block instead of overflowing"
    );
    let mut found = 0usize;
    for page in &paged.pages {
        for block in page
            .blocks
            .iter()
            .filter(|block| block.kind == BoxKind::Code)
        {
            for placed in &block.lines {
                let mut text = String::new();
                for atom in &placed.line.boxes {
                    text.push_str(paged.text.atom_text(block.node, atom.atom));
                }
                if text.contains("value_") {
                    found += 1;
                }
            }
        }
    }
    assert_eq!(found, 60, "every source line survives the fallback split");
}
