//! Reference templates keep their canonical bytes and hashes.
//!
//! These values pin the shipped reference templates. Update them when a design
//! change is intentional: template v2 (ADR-0114) finished the Plex design for
//! proposals, so its hash and length moved with it; ADR-0126 tightened the
//! Plex paragraph/list rhythm and raised H3/H4; ADR-0127 dropped the default
//! contents page and centred H1; ADR-0128 moved the heading and display-block
//! rhythm to explicit points; the book template's natural table width keeps
//! the cell gutter at A5; the book list styles add the outer/item/nested steps;
//! ADR-0135 added the Plex cell padding and moved the table allocation;
//! the Plex H1 and list-item rhythm moved with the title/item spacing;
//! ADR-0138 moved body leading to 1.5 and table cells to 1.45;
//! ADR-0143 added 0.03 em body tracking and zeroed it in table cells;
//! ADR-0144 centred the code panel and its block quotes; ADR-0151 turned the
//! Plex listing into a textbook one (line numbers, no fill, no padding), so its
//! hash and length moved again; ADR-0156 removed the table cell paragraph pad
//! and set booktabs' light rule, so the Plex hash moved once more; ADR-0161
//! added the running head, opening master and page/total folio, so it moved
//! again. ADR-0164 darkened the code comment, string, line-number and label
//! colours and bound thematic breaks to the next block.

use soma_template::parse_template;

const PLEX: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/templates/plex.yaml"
));
const BOOK: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/book/book.yaml"
));

#[test]
fn reference_templates_keep_their_canonical_hashes() {
    let plex = parse_template(PLEX).expect("plex reference template");
    assert_eq!(plex.template_hash().0, 1_720_960_287_153_607_172);
    assert_eq!(plex.canonical_json().len(), 20_126);

    let book = parse_template(BOOK).expect("book reference template");
    assert_eq!(book.template_hash().0, 9_056_451_775_663_513_041);
    assert_eq!(book.canonical_json().len(), 9_556);
}
