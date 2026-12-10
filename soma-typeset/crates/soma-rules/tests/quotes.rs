//! Straight ASCII quotes get an orientation so Chinese line-start rules work.

use soma_core::{Breakability, PunctClass, StyleId, Width};
use soma_rules::{justified_style, paragraph_from_text};

#[test]
fn straight_chinese_quotes_orient_and_keep_close_quotes_off_a_line_start() {
    let paragraph = paragraph_from_text(
        "他说'子建'，然后'千'。",
        justified_style(Width::from_em(10)),
        StyleId(0),
    )
    .expect("paragraph");

    let quotes: Vec<_> = paragraph
        .atoms
        .iter()
        .enumerate()
        .filter(|(_, atom)| atom.text == "'")
        .collect();
    assert_eq!(quotes.len(), 4, "two straight quote pairs");
    assert_eq!(quotes[0].1.class, PunctClass::Open);
    assert_eq!(quotes[1].1.class, PunctClass::Close);
    assert_eq!(quotes[2].1.class, PunctClass::Open);
    assert_eq!(quotes[3].1.class, PunctClass::Close);

    for (index, atom) in &quotes {
        if atom.class == PunctClass::Close {
            assert_eq!(
                paragraph.boundaries[*index - 1].breakable,
                Breakability::Forbidden,
                "a closing quote must stay with the character before it"
            );
        }
    }
}

#[test]
fn straight_double_quotes_follow_the_same_state_machine() {
    let paragraph = paragraph_from_text(
        "标题\"子建\"，正文\"千\"。",
        justified_style(Width::from_em(10)),
        StyleId(0),
    )
    .expect("paragraph");

    let quotes: Vec<_> = paragraph
        .atoms
        .iter()
        .filter(|atom| atom.text == "\"")
        .collect();
    assert_eq!(quotes.len(), 4);
    assert_eq!(quotes[0].class, PunctClass::Open);
    assert_eq!(quotes[1].class, PunctClass::Close);
    assert_eq!(quotes[2].class, PunctClass::Open);
    assert_eq!(quotes[3].class, PunctClass::Close);
}

#[test]
fn apostrophes_inside_latin_words_stay_in_the_word() {
    let paragraph = paragraph_from_text(
        "don't split O'Reilly",
        justified_style(Width::from_em(10)),
        StyleId(0),
    )
    .expect("paragraph");

    let words: Vec<&str> = paragraph
        .atoms
        .iter()
        .filter(|atom| atom.text.contains('\''))
        .map(|atom| atom.text.as_str())
        .collect();
    assert_eq!(words, ["don't", "O'Reilly"]);
    assert!(
        paragraph.atoms.iter().all(|atom| atom.text != "'"),
        "a word-internal apostrophe is not a standalone quote atom"
    );
}

#[test]
fn a_straight_quote_pair_after_a_colon_keeps_its_orientation() {
    let text =
        "却说甄士隐俱听得明白，遂不禁上前施礼，笑问道：\"二位仙师请了。\"那甄士隐听了，也便起身。";
    let paragraph = paragraph_from_text(text, justified_style(Width::from_em(10)), StyleId(0))
        .expect("paragraph");
    let classes: Vec<_> = paragraph
        .atoms
        .iter()
        .filter(|atom| atom.text == "\"")
        .map(|atom| atom.class)
        .collect();
    assert_eq!(classes, [PunctClass::Open, PunctClass::Close]);
}
