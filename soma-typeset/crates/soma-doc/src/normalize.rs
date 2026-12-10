//! Source-independent text normalisation.
//!
//! A Chinese manuscript frequently arrives with ASCII `, . : ; ! ?` around
//! Han characters (typed in a code editor, exported from a web form, or mixed
//! with Latin prose). Those marks have the wrong side bearing and the wrong
//! width in a Chinese line: the compositor sees a Latin mark, not a full-width
//! one, so justification opens a hole after the character.
//!
//! This pass folds the six marks to their full-width forms **only when the
//! mark follows a Han character**, and leaves digits, URLs, code, math, raw
//! payloads and Latin-only runs untouched. It is idempotent: a second pass
//! sees no ASCII mark after Han and changes nothing.
//!
//! The pass changes the text, not the source spans, so diagnostics still point
//! at the bytes the author typed.

use alloc::string::String;
use alloc::vec::Vec;

use crate::block::Block;
use crate::doc::Document;
use crate::inline::Inline;

/// Fold ASCII punctuation after Han in every prose node.
pub fn fold_cjk_punctuation(document: &mut Document) {
    fold_blocks(&mut document.blocks);
    for footnote in &mut document.footnotes {
        fold_blocks(&mut footnote.blocks);
    }
}

/// Fold punctuation in a block list (used by fragment parsers too).
pub fn fold_blocks(blocks: &mut [Block]) {
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => fold_inlines(&mut paragraph.inlines),
            Block::Heading(heading) => fold_inlines(&mut heading.inlines),
            Block::List(list) => {
                for item in &mut list.items {
                    fold_blocks(&mut item.blocks);
                }
            }
            Block::BlockQuote(quote) => fold_blocks(&mut quote.blocks),
            Block::Figure(figure) => fold_inlines(&mut figure.caption),
            Block::Table(table) => {
                fold_inlines(&mut table.caption);
                for row in &mut table.rows {
                    for cell in &mut row.cells {
                        fold_blocks(&mut cell.blocks);
                    }
                }
            }
            Block::Section(section) => {
                if let Some(title) = &mut section.title {
                    fold_inlines(title);
                }
            }
            Block::Generated(generated) => fold_blocks(&mut generated.blocks),
            // Verbatim and semantic payloads keep their source text:
            // code blocks, math, diagrams and raw HTML/LaTeX.
            Block::CodeBlock(_)
            | Block::MathBlock(_)
            | Block::Diagram(_)
            | Block::ThematicBreak(_)
            | Block::PageBreak(_)
            | Block::Raw(_) => {}
        }
    }
}

/// Fold punctuation in an inline run. Code, math, links' hrefs, raw inlines and
/// ruby annotations are intentionally skipped; containers and link labels are
/// prose and are folded.
pub fn fold_inlines(inlines: &mut [Inline]) {
    for inline in inlines {
        match inline {
            Inline::Text(text) => fold_text(&mut text.value),
            Inline::Strong(container)
            | Inline::Emphasis(container)
            | Inline::Underline(container)
            | Inline::Strikethrough(container)
            | Inline::SmallCaps(container)
            | Inline::Superscript(container)
            | Inline::Subscript(container) => fold_inlines(&mut container.children),
            Inline::Link(link) => fold_inlines(&mut link.children),
            Inline::Code(_)
            | Inline::Image(_)
            | Inline::Math(_)
            | Inline::FootnoteRef(_)
            | Inline::Index(_)
            | Inline::Ruby(_)
            | Inline::LineBreak(_)
            | Inline::Raw(_) => {}
        }
    }
}

fn fold_text(value: &mut String) {
    if !value
        .bytes()
        .any(|byte| matches!(byte, b',' | b'.' | b':' | b';' | b'!' | b'?'))
    {
        return;
    }
    let chars: Vec<char> = value.chars().collect();
    let mut out = String::with_capacity(value.len());
    for (index, character) in chars.iter().copied().enumerate() {
        let previous = index.checked_sub(1).and_then(|index| chars.get(index));
        let next = chars.get(index + 1);
        let after_han = previous.map(|value| is_han(*value)).unwrap_or(false);
        let folded = match character {
            // A comma directly after Han is the Chinese comma even when the
            // following run is Latin: `中文,English`.
            ',' if after_han => '，',
            // A period after Han is a full stop unless it is a decimal point.
            '.' if after_han
                && !next.map(|value| value.is_ascii_digit()).unwrap_or(false)
                && !previous.map(|value| *value == '.').unwrap_or(false) =>
            {
                '。'
            }
            ':' if after_han
                && !next
                    .map(|value| *value == '/' || value.is_ascii_digit())
                    .unwrap_or(false) =>
            {
                '：'
            }
            ';' if after_han => '；',
            '!' if after_han => '！',
            '?' if after_han => '？',
            _ => character,
        };
        out.push(folded);
    }
    *value = out;
}

fn is_han(character: char) -> bool {
    matches!(
        character,
        '\u{3400}'..='\u{4dbf}'
            | '\u{4e00}'..='\u{9fff}'
            | '\u{f900}'..='\u{faff}'
            | '\u{20000}'..='\u{2fa1f}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Paragraph;
    use crate::inline::Text;
    use crate::node::NodeMeta;
    use crate::DocumentMeta;

    fn document(source: &str) -> Document {
        let mut document = Document::new(DocumentMeta::new());
        document.blocks = vec![Block::Paragraph(Paragraph::new(
            NodeMeta::synthesized(),
            vec![Text::new(NodeMeta::synthesized(), source).into()],
        ))];
        document.renumber();
        document
    }

    fn text(document: &Document) -> String {
        let Block::Paragraph(paragraph) = &document.blocks[0] else {
            unreachable!()
        };
        let Inline::Text(text) = &paragraph.inlines[0] else {
            unreachable!()
        };
        text.value.clone()
    }

    #[test]
    fn folds_ascii_marks_after_han() {
        let mut document = document("中文,排版.结束:好;是吗!对吗?");
        fold_cjk_punctuation(&mut document);
        assert_eq!(text(&document), "中文，排版。结束：好；是吗！对吗？");
    }

    #[test]
    fn leaves_numbers_urls_and_latin_alone() {
        let mut document = document("版本 3.14, 见 https://a.b/c:80 与 English, text.");
        fold_cjk_punctuation(&mut document);
        assert_eq!(
            text(&document),
            "版本 3.14, 见 https://a.b/c:80 与 English, text."
        );
    }

    #[test]
    fn is_idempotent() {
        let mut document = document("中文,排版.");
        fold_cjk_punctuation(&mut document);
        let once = text(&document);
        fold_cjk_punctuation(&mut document);
        assert_eq!(text(&document), once);
    }

    #[test]
    fn skips_code_and_math() {
        use crate::inline::{Code, MathInline};
        let mut document = Document::new(DocumentMeta::new());
        document.blocks = vec![Block::Paragraph(Paragraph::new(
            NodeMeta::synthesized(),
            vec![
                Text::new(NodeMeta::synthesized(), "看,").into(),
                Code::new(NodeMeta::synthesized(), "a,b").into(),
                MathInline::new(NodeMeta::synthesized(), "a,b").into(),
            ],
        ))];
        fold_cjk_punctuation(&mut document);
        let Block::Paragraph(paragraph) = &document.blocks[0] else {
            unreachable!()
        };
        let Inline::Text(text) = &paragraph.inlines[0] else {
            unreachable!()
        };
        assert_eq!(text.value, "看，");
        let Inline::Code(code) = &paragraph.inlines[1] else {
            unreachable!()
        };
        assert_eq!(code.value, "a,b");
        let Inline::Math(math) = &paragraph.inlines[2] else {
            unreachable!()
        };
        assert_eq!(math.source, "a,b");
    }
}
