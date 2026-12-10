use soma_core::{Breakability, StyleId, Width};
use soma_rules::{justified_style, paragraph_from_code_line};

#[test]
fn code_lines_have_breakable_spaces() {
    let line = "fn main() { let value = compute_something_with_a_very_long_name(value, other); }";
    let paragraph = paragraph_from_code_line(line, justified_style(Width::from_em(20)), StyleId(0))
        .expect("paragraph");
    assert!(paragraph
        .boundaries
        .iter()
        .any(|boundary| boundary.breakable == Breakability::Allowed));
}
