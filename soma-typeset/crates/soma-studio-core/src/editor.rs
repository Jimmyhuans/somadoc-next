//! Editor-side syntax spans for the Studio source pane.
//!
//! The editor has a single input surface (a textarea) and a mirror layer that
//! paints over it. Spans are byte ranges into the source; colors are mapped to
//! theme tokens by the UI, never stored in DocIR.
//!
//! Fenced code content is classified by `soma-highlight`, the same lexer the
//! layout uses for code panels, so the editor and the proof share one token
//! vocabulary. Markdown structure is scanned with the same fence rules the
//! Markdown frontend uses. Anything the scanner does not recognise stays the
//! editor's normal text color.

use soma_core::SyntaxClass;

use crate::SourceFormat;

/// Semantic class of an editor span. The UI maps each class to a CSS rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorClass {
    /// Punctuation and structural markers: heading hashes, list markers,
    /// blockquote arrows, emphasis delimiters, link brackets.
    Marker,
    Heading,
    Strong,
    Emphasis,
    Strike,
    /// Inline code span, including its backticks.
    Code,
    /// Unclassified text inside a fenced code block.
    CodeBlock,
    /// Fence line (backticks or tildes).
    CodeFence,
    /// Fence info string / language tag.
    CodeInfo,
    Quote,
    Link,
    Url,
    Math,
    Rule,
    Table,
    /// A code token classified by `soma-highlight`.
    Syntax(SyntaxClass),
}

impl EditorClass {
    /// CSS class used by the editor mirror.
    pub const fn css(self) -> &'static str {
        match self {
            Self::Marker => "md-marker",
            Self::Heading => "md-heading",
            Self::Strong => "md-strong",
            Self::Emphasis => "md-em",
            Self::Strike => "md-strike",
            Self::Code => "md-code",
            Self::CodeBlock => "md-code-block",
            Self::CodeFence => "md-fence",
            Self::CodeInfo => "md-fence-info",
            Self::Quote => "md-quote",
            Self::Link => "md-link",
            Self::Url => "md-url",
            Self::Math => "md-math",
            Self::Rule => "md-rule",
            Self::Table => "md-table",
            Self::Syntax(SyntaxClass::Comment) => "syn-comment",
            Self::Syntax(SyntaxClass::Keyword) => "syn-keyword",
            Self::Syntax(SyntaxClass::String) => "syn-string",
            Self::Syntax(SyntaxClass::Number) => "syn-number",
            Self::Syntax(SyntaxClass::Type) => "syn-type",
            Self::Syntax(SyntaxClass::Function) => "syn-function",
            Self::Syntax(SyntaxClass::Variable) => "syn-variable",
            Self::Syntax(SyntaxClass::Meta) => "syn-meta",
            Self::Syntax(SyntaxClass::Literal) => "syn-literal",
        }
    }
}

/// One styled byte range of the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorSpan {
    pub start: usize,
    pub end: usize,
    pub class: EditorClass,
}

/// Highlight `source` for the editor. Currently Markdown only; other formats
/// keep their plain editor color until a scanner exists for them.
pub fn highlight_source(source: &str, format: SourceFormat) -> Vec<EditorSpan> {
    if format != SourceFormat::Markdown {
        return Vec::new();
    }
    markdown_spans(source)
}

#[derive(Default)]
struct Builder {
    spans: Vec<EditorSpan>,
}

impl Builder {
    fn push(&mut self, start: usize, end: usize, class: EditorClass) {
        if end <= start {
            return;
        }
        if let Some(last) = self.spans.last_mut() {
            if last.end == start && last.class == class {
                last.end = end;
                return;
            }
        }
        self.spans.push(EditorSpan { start, end, class });
    }

    fn plain(&mut self, start: usize, end: usize, class: Option<EditorClass>) {
        if let Some(class) = class {
            self.push(start, end, class);
        }
    }
}

struct Fence {
    marker: char,
    lexer: soma_highlight::Lexer,
}

fn markdown_spans(source: &str) -> Vec<EditorSpan> {
    let mut builder = Builder::default();
    let mut fence: Option<Fence> = None;
    let mut offset = 0usize;

    for line in source.split_inclusive('\n') {
        let raw = line.strip_suffix('\n').unwrap_or(line);
        let content = raw.strip_suffix('\r').unwrap_or(raw);
        let line_start = offset;

        if let Some(marker) = fence.as_ref().map(|fence| fence.marker) {
            if closing_fence(content.trim_start(), marker) {
                builder.push(
                    line_start,
                    line_start + content.len(),
                    EditorClass::CodeFence,
                );
                fence = None;
            } else if let Some(state) = fence.as_mut() {
                highlight_code_line(&mut builder, content, line_start, &mut state.lexer);
            }
            offset += line.len();
            continue;
        }

        let leading = content.len() - content.trim_start().len();
        let trimmed = &content[leading..];
        if let Some((lang, marker)) = opening_fence(trimmed) {
            let marker_len = trimmed.chars().take_while(|c| *c == marker).count();
            let marker_end = leading + marker_len;
            builder.push(
                line_start + leading,
                line_start + marker_end,
                EditorClass::CodeFence,
            );
            let rest = &content[marker_end..];
            if !rest.trim().is_empty() {
                let info_start = marker_end + (rest.len() - rest.trim_start().len());
                builder.push(
                    line_start + info_start,
                    line_start + content.len(),
                    EditorClass::CodeInfo,
                );
            }
            fence = Some(Fence {
                marker,
                lexer: soma_highlight::Lexer::new(lang.as_deref()),
            });
        } else {
            highlight_markdown_line(&mut builder, content, line_start);
        }
        offset += line.len();
    }
    builder.spans
}

fn opening_fence(text: &str) -> Option<(Option<String>, char)> {
    let marker = text.chars().next()?;
    if marker != '`' && marker != '~' {
        return None;
    }
    let count = text.chars().take_while(|c| *c == marker).count();
    if count < 3 {
        return None;
    }
    let info = text[count..].trim();
    Some((
        if info.is_empty() {
            None
        } else {
            Some(String::from(info.split_whitespace().next().unwrap_or(info)))
        },
        marker,
    ))
}

fn closing_fence(text: &str, marker: char) -> bool {
    let count = text.chars().take_while(|c| *c == marker).count();
    count >= 3 && text[count..].trim().is_empty()
}

fn highlight_code_line(
    builder: &mut Builder,
    text: &str,
    line_start: usize,
    lexer: &mut soma_highlight::Lexer,
) {
    if text.is_empty() {
        return;
    }
    let classes = lexer.line(text);
    let mut byte_at: Vec<usize> = text.char_indices().map(|(byte, _)| byte).collect();
    byte_at.push(text.len());
    let count = byte_at.len() - 1;
    let mut cursor = 0usize;
    for span in classes {
        let start = span.start.min(count);
        let end = span.end.min(count);
        if start > cursor {
            emit_code(
                builder,
                text,
                line_start,
                &byte_at,
                cursor,
                start,
                EditorClass::CodeBlock,
            );
        }
        if end > start {
            emit_code(
                builder,
                text,
                line_start,
                &byte_at,
                start,
                end,
                EditorClass::Syntax(span.class),
            );
            cursor = cursor.max(end);
        }
    }
    if cursor < count {
        emit_code(
            builder,
            text,
            line_start,
            &byte_at,
            cursor,
            count,
            EditorClass::CodeBlock,
        );
    }
}

fn emit_code(
    builder: &mut Builder,
    _text: &str,
    line_start: usize,
    byte_at: &[usize],
    from: usize,
    to: usize,
    class: EditorClass,
) {
    if to > from && to < byte_at.len() {
        builder.push(line_start + byte_at[from], line_start + byte_at[to], class);
    }
}

fn highlight_markdown_line(builder: &mut Builder, line: &str, line_start: usize) {
    if line.trim().is_empty() {
        return;
    }
    let leading = line.len() - line.trim_start().len();
    let trimmed = &line[leading..];

    // ATX heading: 1-6 `#` followed by a space.
    let hashes = trimmed.bytes().take_while(|b| *b == b'#').count();
    if (1..=6).contains(&hashes) {
        let after = &trimmed[hashes..];
        if after.starts_with(' ') || after.starts_with('\t') {
            builder.push(
                line_start + leading,
                line_start + leading + hashes,
                EditorClass::Marker,
            );
            let body = &after[1..];
            let skip = body.len() - body.trim_start().len();
            let body_start = leading + hashes + 1 + skip;
            if body_start < line.len() {
                scan_inline(
                    builder,
                    &line[body_start..],
                    line_start + body_start,
                    Some(EditorClass::Heading),
                    0,
                );
            }
            return;
        }
    }

    if is_thematic_break(trimmed) {
        builder.push(
            line_start + leading,
            line_start + line.len(),
            EditorClass::Rule,
        );
        return;
    }

    if trimmed.starts_with('>') {
        let mut pos = leading;
        loop {
            let rest = &line[pos..];
            let trimmed_rest = rest.trim_start();
            if !trimmed_rest.starts_with('>') {
                break;
            }
            let arrow = pos + (rest.len() - trimmed_rest.len());
            builder.push(
                line_start + arrow,
                line_start + arrow + 1,
                EditorClass::Marker,
            );
            pos = arrow + 1;
            if line[pos..].starts_with(' ') || line[pos..].starts_with('\t') {
                pos += 1;
            }
        }
        if pos < line.len() {
            scan_inline(
                builder,
                &line[pos..],
                line_start + pos,
                Some(EditorClass::Quote),
                0,
            );
        }
        return;
    }

    if let Some(marker_end) = list_marker_end(trimmed) {
        let end = leading + marker_end;
        builder.push(line_start + leading, line_start + end, EditorClass::Marker);
        let rest = &line[end..];
        let skip = rest.len() - rest.trim_start().len();
        let pos = end + skip;
        if pos < line.len() {
            scan_inline(builder, &line[pos..], line_start + pos, None, 0);
        }
        return;
    }

    if is_table_delimiter(trimmed) {
        builder.push(
            line_start + leading,
            line_start + line.len(),
            EditorClass::Table,
        );
        return;
    }

    if trimmed.contains('|') && (trimmed.starts_with('|') || trimmed.ends_with('|')) {
        let mut pos = leading;
        for (index, ch) in line[leading..].char_indices() {
            if ch == '|' {
                let pipe = leading + index;
                scan_inline(builder, &line[pos..pipe], line_start + pos, None, 0);
                builder.push(line_start + pipe, line_start + pipe + 1, EditorClass::Table);
                pos = pipe + 1;
            }
        }
        if pos < line.len() {
            scan_inline(builder, &line[pos..], line_start + pos, None, 0);
        }
        return;
    }

    scan_inline(builder, trimmed, line_start + leading, None, 0);
}

fn is_thematic_break(text: &str) -> bool {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.chars().count() < 3 {
        return false;
    }
    let first = compact.chars().next().unwrap_or(' ');
    matches!(first, '-' | '*' | '_') && compact.chars().all(|c| c == first)
}

fn is_table_delimiter(text: &str) -> bool {
    let trimmed = text.trim();
    trimmed.contains('|')
        && trimmed.contains('-')
        && trimmed
            .chars()
            .all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
}

fn list_marker_end(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes.len() >= 2 && matches!(bytes[0], b'-' | b'*' | b'+') && bytes[1].is_ascii_whitespace()
    {
        return Some(1);
    }
    let mut digits = 0usize;
    while digits < bytes.len() && digits < 9 && bytes[digits].is_ascii_digit() {
        digits += 1;
    }
    if digits > 0
        && digits + 1 < bytes.len()
        && matches!(bytes[digits], b'.' | b')')
        && bytes[digits + 1].is_ascii_whitespace()
    {
        return Some(digits + 1);
    }
    None
}

fn scan_inline(
    builder: &mut Builder,
    text: &str,
    absolute: usize,
    base: Option<EditorClass>,
    depth: u8,
) {
    if text.is_empty() {
        return;
    }
    if depth > 8 {
        builder.plain(absolute, absolute + text.len(), base);
        return;
    }
    let mut index = 0usize;
    let mut plain_start = 0usize;

    while index < text.len() {
        let rest = &text[index..];

        // A backslash escapes the next character; keep both as plain text.
        if rest.starts_with('\\') {
            index += 1;
            if index < text.len() {
                let ch = text[index..].chars().next().unwrap_or('\\');
                index += ch.len_utf8();
            }
            continue;
        }

        // Inline code: a run of backticks closes at the same-length run.
        if rest.starts_with('`') {
            let run = rest.bytes().take_while(|b| *b == b'`').count();
            let needle = "`".repeat(run);
            if let Some(found) = text[index + run..].find(&needle) {
                let end = index + run + found + run;
                flush_plain(builder, text, absolute, base, plain_start, index);
                builder.push(absolute + index, absolute + end, EditorClass::Code);
                index = end;
                plain_start = index;
                continue;
            }
        }

        // Strong, strike and emphasis.
        if rest.starts_with("**") || rest.starts_with("__") {
            let delim = if rest.starts_with("**") { "**" } else { "__" };
            if let Some(close) = find_delimiter(text, index, delim) {
                if close > index + 2 {
                    flush_plain(builder, text, absolute, base, plain_start, index);
                    builder.push(absolute + index, absolute + index + 2, EditorClass::Marker);
                    scan_inline(
                        builder,
                        &text[index + 2..close],
                        absolute + index + 2,
                        Some(EditorClass::Strong),
                        depth + 1,
                    );
                    builder.push(absolute + close, absolute + close + 2, EditorClass::Marker);
                    index = close + 2;
                    plain_start = index;
                    continue;
                }
            }
        }
        if rest.starts_with("~~") {
            if let Some(close) = find_delimiter(text, index, "~~") {
                if close > index + 2 {
                    flush_plain(builder, text, absolute, base, plain_start, index);
                    builder.push(absolute + index, absolute + index + 2, EditorClass::Marker);
                    scan_inline(
                        builder,
                        &text[index + 2..close],
                        absolute + index + 2,
                        Some(EditorClass::Strike),
                        depth + 1,
                    );
                    builder.push(absolute + close, absolute + close + 2, EditorClass::Marker);
                    index = close + 2;
                    plain_start = index;
                    continue;
                }
            }
        }
        if rest.starts_with('*') || rest.starts_with('_') {
            let marker = rest.as_bytes()[0];
            let single = !rest.as_bytes().get(1).is_some_and(|next| *next == marker);
            if single {
                if let Some(close) = find_single_delimiter(text, index, marker as char) {
                    if close > index + 1 {
                        flush_plain(builder, text, absolute, base, plain_start, index);
                        builder.push(absolute + index, absolute + index + 1, EditorClass::Marker);
                        scan_inline(
                            builder,
                            &text[index + 1..close],
                            absolute + index + 1,
                            Some(EditorClass::Emphasis),
                            depth + 1,
                        );
                        builder.push(absolute + close, absolute + close + 1, EditorClass::Marker);
                        index = close + 1;
                        plain_start = index;
                        continue;
                    }
                }
            }
        }

        // Inline math: $...$ or $$...$$.
        if rest.starts_with('$') {
            let run = rest.bytes().take_while(|b| *b == b'$').count().min(2);
            let needle = "$".repeat(run);
            if let Some(found) = text[index + run..].find(&needle) {
                let close = index + run + found;
                if close > index + run {
                    let end = close + run;
                    flush_plain(builder, text, absolute, base, plain_start, index);
                    builder.push(absolute + index, absolute + end, EditorClass::Math);
                    index = end;
                    plain_start = index;
                    continue;
                }
            }
        }

        // Links and images: [label](url) / ![alt](url).
        let image = rest.starts_with("![");
        if rest.starts_with('[') || image {
            let open = index + usize::from(image);
            if let Some(close_bracket) = text[open + 1..].find(']') {
                let close_bracket = open + 1 + close_bracket;
                if text[close_bracket + 1..].starts_with('(') {
                    if let Some(close_paren) = text[close_bracket + 2..].find(')') {
                        let close_paren = close_bracket + 2 + close_paren;
                        let label_start = open + 1;
                        let url_start = close_bracket + 2;
                        flush_plain(builder, text, absolute, base, plain_start, index);
                        if image {
                            builder.push(
                                absolute + index,
                                absolute + index + 1,
                                EditorClass::Marker,
                            );
                        }
                        builder.push(absolute + open, absolute + open + 1, EditorClass::Marker);
                        scan_inline(
                            builder,
                            &text[label_start..close_bracket],
                            absolute + label_start,
                            Some(EditorClass::Link),
                            depth + 1,
                        );
                        builder.push(
                            absolute + close_bracket,
                            absolute + close_bracket + 2,
                            EditorClass::Marker,
                        );
                        builder.push(
                            absolute + url_start,
                            absolute + close_paren,
                            EditorClass::Url,
                        );
                        builder.push(
                            absolute + close_paren,
                            absolute + close_paren + 1,
                            EditorClass::Marker,
                        );
                        index = close_paren + 1;
                        plain_start = index;
                        continue;
                    }
                }
            }
        }

        index += rest.chars().next().map(char::len_utf8).unwrap_or(1);
    }

    flush_plain(builder, text, absolute, base, plain_start, text.len());
}

fn flush_plain(
    builder: &mut Builder,
    _text: &str,
    absolute: usize,
    base: Option<EditorClass>,
    from: usize,
    to: usize,
) {
    if to > from {
        builder.plain(absolute + from, absolute + to, base);
    }
}

fn find_delimiter(text: &str, open: usize, delimiter: &str) -> Option<usize> {
    let mut search = open + delimiter.len();
    while let Some(found) = text[search..].find(delimiter) {
        let close = search + found;
        if !is_escaped(text, close) {
            return Some(close);
        }
        search = close + delimiter.len();
    }
    None
}

fn find_single_delimiter(text: &str, open: usize, marker: char) -> Option<usize> {
    let mut cursor = open + 1;
    while cursor < text.len() {
        let ch = text[cursor..].chars().next()?;
        if ch == marker && !is_escaped(text, cursor) {
            let next_same = text[cursor + 1..].starts_with(marker);
            let prev_same = text[..cursor].ends_with(marker);
            if !next_same && !prev_same {
                return Some(cursor);
            }
        }
        cursor += ch.len_utf8();
    }
    None
}

fn is_escaped(text: &str, at: usize) -> bool {
    let bytes = text.as_bytes();
    let mut backslashes = 0usize;
    let mut cursor = at;
    while cursor > 0 && bytes[cursor - 1] == b'\\' {
        backslashes += 1;
        cursor -= 1;
    }
    backslashes % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classes(source: &str) -> Vec<(&str, EditorClass)> {
        highlight_source(source, SourceFormat::Markdown)
            .into_iter()
            .map(|span| (&source[span.start..span.end], span.class))
            .collect()
    }

    #[test]
    fn scanner_tolerates_partial_and_hostile_markdown() {
        let alphabet = [
            '#', ' ', '\t', '\n', '*', '_', '`', '~', '[', ']', '(', ')', '!', '$', '|', '-', ':',
            '\\', 'a', '中', '文', '，', '。', '\r',
        ];
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        for _ in 0..4000 {
            let mut source = String::new();
            let length = (next(&mut state) % 80) as usize;
            for _ in 0..length {
                let index = (next(&mut state) as usize) % alphabet.len();
                source.push(alphabet[index]);
            }
            let spans = highlight_source(&source, SourceFormat::Markdown);
            let mut last_end = 0usize;
            for span in spans {
                assert!(span.start >= last_end, "overlap in {source:?}");
                assert!(span.end > span.start, "empty span in {source:?}");
                assert!(span.end <= source.len(), "out of range in {source:?}");
                assert!(
                    source.is_char_boundary(span.start),
                    "bad start in {source:?}"
                );
                assert!(source.is_char_boundary(span.end), "bad end in {source:?}");
                last_end = span.end;
            }
        }
    }

    fn next(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    #[test]
    fn markdown_markers_and_inline_spans_stay_on_char_boundaries() {
        let source = "# 标题 **强调** 与 `代码`\n\n- 列表\n> 引用\n";
        let spans = highlight_source(source, SourceFormat::Markdown);
        assert!(spans.windows(2).all(|pair| pair[0].end <= pair[1].start));
        for span in &spans {
            assert!(source.is_char_boundary(span.start));
            assert!(source.is_char_boundary(span.end));
        }
        let found = classes(source);
        assert!(found
            .iter()
            .any(|(text, class)| { text.trim() == "标题" && *class == EditorClass::Heading }));
        assert!(found
            .iter()
            .any(|(text, class)| *text == "强调" && *class == EditorClass::Strong));
        assert!(found
            .iter()
            .any(|(text, class)| *text == "`代码`" && *class == EditorClass::Code));
    }

    #[test]
    fn fenced_code_uses_the_layout_lexer() {
        let source = "```rust\nfn main() {\n    // note\n}\n```\n";
        let found = classes(source);
        assert!(found
            .iter()
            .any(|(text, class)| *text == "fn"
                && *class == EditorClass::Syntax(SyntaxClass::Keyword)));
        assert!(found.iter().any(|(text, class)| *text == "// note"
            && *class == EditorClass::Syntax(SyntaxClass::Comment)));
        assert!(found
            .iter()
            .any(|(text, class)| *text == "rust" && *class == EditorClass::CodeInfo));
        // A UTF-8 line keeps valid byte boundaries after the fence.
        let source = "```rust\nlet s = \"中文\";\n```\n";
        for span in highlight_source(source, SourceFormat::Markdown) {
            assert!(source.is_char_boundary(span.start));
            assert!(source.is_char_boundary(span.end));
        }
    }
}
