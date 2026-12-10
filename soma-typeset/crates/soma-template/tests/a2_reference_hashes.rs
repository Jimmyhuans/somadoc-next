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
//! the Plex H1 and list-item rhythm moved with the title/item spacing.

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
    assert_eq!(plex.template_hash().0, 2_628_607_406_088_521_644);
    assert_eq!(plex.canonical_json().len(), 16_011);

    let book = parse_template(BOOK).expect("book reference template");
    assert_eq!(book.template_hash().0, 7_030_938_944_742_483_205);
    assert_eq!(book.canonical_json().len(), 9_538);
}
