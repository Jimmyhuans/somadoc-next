//! ADR-0163: renderers draw margin notes in the right column.

use soma_core::{BreakConfig, SyntheticMetrics};
use soma_layout::layout;
use soma_md::parse_markdown;
use soma_render_svg::render;
use soma_template::{parse_template, resolve};

const TEMPLATE: &str = r#"
name: margin-render
page:
  size: custom
  width: 120mm
  height: 40mm
  margin: 4mm
footnote:
  placement: margin
  margin-width: 30mm
styles:
  - selector:
      element: document
    declarations:
      font-size: 10pt
      line-height: 1.5
  - selector:
      element: paragraph
    declarations:
      first-indent: 0
      indent-right: 32mm
  - selector:
      element: footnote
    declarations:
      font-size: 8pt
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

const MARKDOWN: &str = r#"# 标题

正文带边注[^n]。

[^n]: 边注内容。
"#;

#[test]
fn margin_notes_are_painted_at_the_margin_column() {
    let doc = parse_markdown(MARKDOWN);
    let styled = resolve(&doc, &parse_template(TEMPLATE).expect("template")).expect("styles");
    let pages = layout(
        &doc,
        &styled,
        &SyntheticMetrics::default(),
        &BreakConfig::default(),
    )
    .expect("layout");
    let page = &pages.pages[0];
    assert_eq!(page.footnotes.len(), 1);
    assert_eq!(page.footnote_height.0, 0);

    let svg = render(&pages, styled.table(), &pages.text);
    let margin_x = pages.page.content_width().0 - pages.footnote_margin_width.0;
    let expected = pages.page.margin_left.0 + margin_x;
    assert!(
        svg.contains(&format!("data-footnote-number=\"1\" x=\"{expected}\"")),
        "the note number sits at the margin column left edge: {svg}"
    );
    assert!(
        svg.contains(">边</text>") && svg.contains(">注</text>"),
        "the margin note text is rendered"
    );

    let html = soma_render_html::render(&pages, styled.table(), &pages.text);
    assert!(html.contains("data-footnote-number=\"1\""));
    assert!(html.contains(">边</span>") && html.contains(">注</span>"));
}
