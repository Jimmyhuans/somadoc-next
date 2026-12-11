//! A table inside an indented quote must lay out (regression for the
//! quote-indent leaking into cell paragraphs).

mod common;

use common::{document, engine, metrics, styled, text};
use soma_doc::block::{BlockQuote, Cell, Column, Paragraph, Row, Table};
use soma_doc::node::NodeMeta;
use soma_doc::{Block, CellAlign};
use soma_layout::layout;

const QUOTED: &str = r#"
name: quoted
page:
  size: A4
  margin: 20mm
table:
  width: natural
styles:
  - selector:
      element: document
    declarations:
      font-size: 10.5pt
      line-height: 1.6
      align: justify
  - selector:
      element: paragraph
    declarations:
      first-indent: 2em
  - selector:
      element: blockQuote
    declarations:
      indent-left: 2em
      indent-right: 2em
      align: center
  - selector:
      element: paragraph
      within: blockQuote
    declarations:
      first-indent: 0
  - selector:
      element: paragraph
      within: cell
    declarations:
      first-indent: 0
      align: left
"#;

fn cell(value: &str) -> Cell {
    Cell::new(
        NodeMeta::synthesized(),
        vec![Block::Paragraph(Paragraph::new(
            NodeMeta::synthesized(),
            vec![text(value)],
        ))],
    )
}

#[test]
fn a_table_inside_an_indented_quote_lays_out() {
    let columns = (0..2)
        .map(|_| Column::new(NodeMeta::synthesized(), CellAlign::Default))
        .collect();
    let table = Table::new(
        NodeMeta::synthesized(),
        columns,
        vec![
            Row::new(
                NodeMeta::synthesized(),
                true,
                vec![cell("参数"), cell("默认")],
            ),
            Row::new(NodeMeta::synthesized(), false, vec![cell("a"), cell("5")]),
        ],
    );
    let quote = Block::BlockQuote(BlockQuote::new(
        NodeMeta::synthesized(),
        vec![Block::Table(table)],
    ));
    let doc = document(vec![quote]);
    let styled = styled(&doc, QUOTED);
    layout(&doc, &styled, &metrics(), &engine()).expect("quote table lays out");
}
