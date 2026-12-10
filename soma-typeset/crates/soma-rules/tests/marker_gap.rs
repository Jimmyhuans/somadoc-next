//! The list marker separator is a fixed 0.5 em boundary, not a source space.

use soma_core::{BoundaryKind, StyleId, Width};
use soma_rules::{justified_style, paragraph_from_text, LIST_MARKER_GAP, LIST_MARKER_SEPARATOR};

#[test]
fn marker_separator_is_a_fixed_half_em_boundary() {
    let text = format!("\u{2022}{LIST_MARKER_SEPARATOR}汉");
    let paragraph = paragraph_from_text(&text, justified_style(Width::from_em(10)), StyleId(0))
        .expect("paragraph");

    assert_eq!(paragraph.atoms.len(), 2, "the sentinel is not an atom");
    assert_eq!(paragraph.boundaries.len(), 1);
    assert_eq!(paragraph.boundaries[0].kind, BoundaryKind::MarkerSpace);
    assert_eq!(
        paragraph.boundaries[0].glue.width, LIST_MARKER_GAP,
        "the marker gap is independent of the face's space width"
    );
}
