//! Pandoc JSON AST front end.
//!
//! Pandoc is the interchange hub for Markdown, LaTeX, Org, Word and HTML. This
//! front end reads `pandoc -t json` output and produces DocIR, so SOMA can sit
//! after Pandoc in an existing toolchain instead of asking the author to
//! rewrite the source.
//!
//! Supported: paragraphs, headings, block quotes, code blocks (including
//! diagram fences), lists (bullet, ordered, definition), horizontal rules,
//! line blocks, figures, tables in both the modern (Pandoc >= 2.10) and the
//! legacy shape, Math, footnotes, links, images, all standard inline
//! containers, raw inline/block HTML and LaTeX (parsed by the SOMA front ends
//! when they understand the fragment, otherwise preserved as `Raw`), and the
//! usual metadata keys.
//!
//! Not supported: citations are rendered from their display inlines (no
//! bibliography), Span attributes beyond `anchor`/`lang` are dropped, and
//! ordered-list numbering styles collapse to "ordered" because DocIR keeps
//! only the start number.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

mod json;

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use soma_doc::block::{
    Block, BlockQuote, Cell, CellAlign, CodeBlock, Column, DiagramBlock, DiagramDialect, Figure,
    Heading, List, ListItem, MathBlock, Paragraph, RawBlock, Row, Table, ThematicBreak,
};
use soma_doc::inline::{
    Code, Container, FootnoteRef, Image, Inline, LineBreak, LineBreakKind, Link, MathInline,
    RawInline, Text,
};
use soma_doc::meta::{Author, CoverData, Date, DocumentMeta, ImageRef, MetaField};
use soma_doc::node::NodeMeta;
use soma_doc::raw::RawContent;
use soma_doc::{Document, FootnoteDef, SourceId, SourceInfo, SourceKind, SourceMap};

use json::Json;

pub const SYNTAX_ID: &str = "pandoc-json";
pub const SYNTAX_VERSION: u16 = 1;

/// A malformed or unsupported Pandoc document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PandocError {
    pub reason: String,
}

impl core::fmt::Display for PandocError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(&self.reason)
    }
}

/// Parse `pandoc -t json` output into DocIR.
pub fn parse_pandoc_json(source: &str) -> Result<Document, PandocError> {
    let root = Json::parse(source).map_err(|reason| PandocError {
        reason: format!("Pandoc JSON: {reason}"),
    })?;
    if root.get("pandoc-api-version").is_none() {
        return Err(PandocError {
            reason: String::from(
                "Pandoc JSON: missing `pandoc-api-version`; generate the input with `pandoc -t json`",
            ),
        });
    }
    let mut builder = Builder::default();
    let meta = builder.document_meta(root.get("meta"));
    let blocks = root
        .get("blocks")
        .map(|value| builder.blocks(value))
        .unwrap_or_default();

    let mut document = Document::new(meta);
    let mut source_map = SourceMap::new();
    source_map.push(SourceInfo::new(
        SourceId(1),
        "input.json",
        SourceKind::Unknown,
    ));
    document.source_map = source_map;
    document.blocks = blocks;
    document.footnotes = builder.footnotes;
    document.mark_title_heading();
    document.renumber();
    Ok(document)
}

/// True when the text looks like Pandoc JSON. The CLI uses this to give a
/// useful error for a `.json` file that is not a Pandoc AST.
pub fn looks_like_pandoc_json(source: &str) -> bool {
    source.contains("\"pandoc-api-version\"")
}

#[derive(Default)]
struct Builder {
    footnotes: Vec<FootnoteDef>,
    note_serial: usize,
}

impl Builder {
    // -----------------------------------------------------------------------
    // Metadata
    // -----------------------------------------------------------------------

    fn document_meta(&mut self, value: Option<&Json>) -> DocumentMeta {
        let mut meta = DocumentMeta::new();
        let mut subtitle: Option<String> = None;
        let Some(fields) = value.and_then(Json::as_object) else {
            return meta;
        };
        for (key, value) in fields {
            match key.as_str() {
                "title" => meta.title = Some(self.meta_inlines(value)),
                "subtitle" => {
                    let text = meta_text(value);
                    if !text.is_empty() {
                        meta.fields.push(MetaField::new("subtitle", text.clone()));
                        subtitle = Some(text);
                    }
                }
                "author" | "authors" => {
                    let values = match tag(value) {
                        Some("MetaList") => content(value)
                            .and_then(Json::as_array)
                            .map(|items| items.iter().collect::<Vec<_>>())
                            .unwrap_or_default(),
                        _ => vec![value],
                    };
                    for item in values {
                        if let Some(author) = meta_author(item) {
                            meta.authors.push(author);
                        }
                    }
                }
                "date" => {
                    let text = meta_text(value);
                    if let Some(date) = parse_iso_date(&text) {
                        meta.date = Some(date);
                    }
                    if !text.is_empty() {
                        meta.fields.push(MetaField::new("date", text));
                    }
                }
                "lang" | "language" => {
                    let text = meta_text(value);
                    if !text.is_empty() {
                        meta.language = Some(text);
                    }
                }
                "keywords" | "keyword" => {
                    let values = match tag(value) {
                        Some("MetaList") => content(value)
                            .and_then(Json::as_array)
                            .map(|items| items.iter().collect::<Vec<_>>())
                            .unwrap_or_default(),
                        _ => vec![value],
                    };
                    for item in values {
                        for keyword in meta_text(item).split([',', ';', '，', '；']) {
                            let keyword = keyword.trim();
                            if !keyword.is_empty() {
                                meta.keywords.push(String::from(keyword));
                            }
                        }
                    }
                }
                "template" => {
                    // Pandoc's `template` names a Pandoc template file, not a
                    // SOMA template. Keep it as a field rather than asking the
                    // SOMA resolver to load a path it does not own.
                    let text = meta_text(value);
                    if !text.is_empty() {
                        meta.fields.push(MetaField::new("pandoc-template", text));
                    }
                }
                _ => {
                    let text = meta_text(value);
                    if !text.is_empty() {
                        meta.fields.push(MetaField::new(key.clone(), text));
                    }
                }
            }
        }

        let title_text = meta
            .title
            .as_ref()
            .map(|inlines| plain_text(inlines))
            .unwrap_or_default();
        if !title_text.is_empty()
            || subtitle.is_some()
            || !meta.authors.is_empty()
            || meta.date.is_some()
        {
            let mut cover = CoverData::new();
            if !title_text.is_empty() {
                cover.title = Some(title_text);
            }
            cover.subtitle = subtitle;
            cover.authors = meta
                .authors
                .iter()
                .map(|author| author.name.clone())
                .collect();
            if let Some(date) = meta.date {
                cover.date = Some(format!("{}-{:02}-{:02}", date.year, date.month, date.day));
            }
            meta.cover = Some(cover);
        }
        meta
    }

    fn meta_inlines(&mut self, value: &Json) -> Vec<Inline> {
        match tag(value) {
            Some("MetaInlines") => content(value)
                .map(|inlines| self.inlines(inlines))
                .unwrap_or_default(),
            Some("MetaBlocks") => {
                let blocks = content(value)
                    .map(|blocks| self.blocks(blocks))
                    .unwrap_or_default();
                blocks_to_inlines(blocks)
            }
            Some("MetaString") => content(value)
                .and_then(Json::as_str)
                .map(|text| vec![Inline::Text(Text::new(node(), text))])
                .unwrap_or_default(),
            _ => {
                let text = meta_text(value);
                if text.is_empty() {
                    Vec::new()
                } else {
                    vec![Inline::Text(Text::new(node(), text))]
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Blocks
    // -----------------------------------------------------------------------

    fn blocks(&mut self, value: &Json) -> Vec<Block> {
        let mut out = Vec::new();
        if let Some(items) = value.as_array() {
            for item in items {
                self.block(item, &mut out);
            }
        }
        out
    }

    fn block(&mut self, value: &Json, out: &mut Vec<Block>) {
        let Some(kind) = tag(value) else {
            return;
        };
        let c = content(value);
        match kind {
            "Plain" | "Para" => {
                let Some(inlines) = c else { return };
                if let Some(source) = display_math(inlines) {
                    out.push(Block::MathBlock(MathBlock::new(node(), source)));
                    return;
                }
                let parsed = self.inlines(inlines);
                out.push(Block::Paragraph(Paragraph::new(node(), parsed)));
            }
            "Header" => {
                let parts = c.and_then(Json::as_array).unwrap_or(&[]);
                let level = parts
                    .first()
                    .and_then(Json::as_u32)
                    .unwrap_or(1)
                    .clamp(1, 6) as u8;
                let attr = parts.get(1).map(parse_attr).unwrap_or_default();
                let inlines = parts
                    .get(2)
                    .map(|value| self.inlines(value))
                    .unwrap_or_default();
                let mut meta = node();
                apply_attr(&mut meta, &attr);
                out.push(Block::Heading(Heading::new(meta, level, inlines)));
            }
            "BlockQuote" => {
                let blocks = c.map(|value| self.blocks(value)).unwrap_or_default();
                out.push(Block::BlockQuote(BlockQuote::new(node(), blocks)));
            }
            "CodeBlock" => {
                let parts = c.and_then(Json::as_array).unwrap_or(&[]);
                let attr = parts.first().map(parse_attr).unwrap_or_default();
                let text = parts.get(1).and_then(Json::as_str).unwrap_or("");
                let lang = attr.classes.first().cloned();
                match DiagramDialect::detect(lang.as_deref(), text) {
                    Some(dialect) => {
                        out.push(Block::Diagram(DiagramBlock::new(node(), dialect, text)))
                    }
                    None => out.push(Block::CodeBlock(CodeBlock::new(node(), lang, text))),
                }
            }
            "RawBlock" => {
                let parts = c.and_then(Json::as_array).unwrap_or(&[]);
                let format = parts.first().and_then(Json::as_str).unwrap_or("");
                let text = parts.get(1).and_then(Json::as_str).unwrap_or("");
                self.raw_block(format, text, out);
            }
            "BulletList" => {
                let items = c
                    .and_then(Json::as_array)
                    .unwrap_or(&[])
                    .iter()
                    .map(|item| ListItem::new(node(), self.blocks(item)))
                    .collect();
                out.push(Block::List(List::new(node(), false, 1, items)));
            }
            "OrderedList" => {
                let parts = c.and_then(Json::as_array).unwrap_or(&[]);
                let attributes = parts.first().and_then(Json::as_array).unwrap_or(&[]);
                let start = attributes
                    .first()
                    .and_then(Json::as_u32)
                    .unwrap_or(1)
                    .max(1);
                let items = parts
                    .get(1)
                    .and_then(Json::as_array)
                    .unwrap_or(&[])
                    .iter()
                    .map(|item| ListItem::new(node(), self.blocks(item)))
                    .collect();
                out.push(Block::List(List::new(node(), true, start, items)));
            }
            "DefinitionList" => self.definition_list(c, out),
            "HorizontalRule" => out.push(Block::ThematicBreak(ThematicBreak::new(node()))),
            "LineBlock" => {
                let mut inlines = Vec::new();
                if let Some(lines) = c.and_then(Json::as_array) {
                    for (index, line) in lines.iter().enumerate() {
                        if index > 0 {
                            inlines.push(Inline::LineBreak(LineBreak::new(
                                node(),
                                LineBreakKind::Hard,
                            )));
                        }
                        inlines.extend(self.inlines(line));
                    }
                }
                out.push(Block::Paragraph(Paragraph::new(node(), inlines)));
            }
            "Table" => self.table(c, out),
            "Figure" => self.figure(c, out),
            "Div" => {
                let parts = c.and_then(Json::as_array).unwrap_or(&[]);
                if let Some(blocks) = parts.get(1) {
                    out.extend(self.blocks(blocks));
                }
            }
            "Null" => {}
            other => {
                // An unknown block should not disappear. If its payload is a
                // block array, keep those blocks; otherwise preserve the JSON.
                if let Some(blocks) = c.filter(|value| value.as_array().is_some()) {
                    let parsed = self.blocks(blocks);
                    if !parsed.is_empty() {
                        out.extend(parsed);
                        return;
                    }
                }
                let value = c.map(Json::to_json).unwrap_or_default();
                out.push(Block::Raw(RawBlock::new(
                    node(),
                    RawContent::new(format!("pandoc-{other}"), value),
                )));
            }
        }
    }

    fn raw_block(&mut self, format: &str, text: &str, out: &mut Vec<Block>) {
        match format {
            "html" | "html4" | "html5" => {
                let blocks = soma_html::parse_html_fragment(text);
                if !blocks.is_empty() {
                    out.extend(blocks);
                    return;
                }
            }
            "latex" | "tex" => {
                let document = soma_latex::parse_latex(text);
                if !document.blocks.is_empty() {
                    let mut footnotes = document.footnotes;
                    let collides = footnotes.iter().any(|definition| {
                        self.footnotes
                            .iter()
                            .any(|existing| existing.label == definition.label)
                    });
                    if !collides {
                        out.extend(document.blocks);
                        self.footnotes.append(&mut footnotes);
                        return;
                    }
                }
            }
            _ => {}
        }
        out.push(Block::Raw(RawBlock::new(
            node(),
            RawContent::new(format, text).with_fallback(text),
        )));
    }

    fn definition_list(&mut self, value: Option<&Json>, out: &mut Vec<Block>) {
        let Some(entries) = value.and_then(Json::as_array) else {
            return;
        };
        let mut items = Vec::new();
        for entry in entries {
            let parts = entry.as_array().unwrap_or(&[]);
            let term = parts
                .first()
                .map(|value| self.inlines(value))
                .unwrap_or_default();
            if term.is_empty() {
                continue;
            }
            let mut blocks = Vec::new();
            if let Some(definitions) = parts.get(1).and_then(Json::as_array) {
                for definition in definitions {
                    blocks.extend(self.blocks(definition));
                }
            }
            let mut prefix = vec![
                Inline::Strong(Container::new(node(), term)),
                Inline::Text(Text::new(node(), "\u{3000}")),
            ];
            match blocks.first_mut() {
                Some(Block::Paragraph(paragraph)) => {
                    let mut inlines = core::mem::take(&mut paragraph.inlines);
                    prefix.append(&mut inlines);
                    paragraph.inlines = prefix;
                }
                _ => blocks.insert(0, Block::Paragraph(Paragraph::new(node(), prefix))),
            }
            let mut meta = node();
            meta.attrs.role = Some(String::from("description"));
            items.push(ListItem::new(meta, blocks));
        }
        if !items.is_empty() {
            out.push(Block::List(List::new(node(), false, 1, items)));
        }
    }

    fn figure(&mut self, value: Option<&Json>, out: &mut Vec<Block>) {
        let Some(parts) = value.and_then(Json::as_array) else {
            return;
        };
        let attr = parts.first().map(parse_attr).unwrap_or_default();
        let caption = self.caption(parts.get(1));
        let blocks = parts
            .get(2)
            .map(|value| self.blocks(value))
            .unwrap_or_default();
        let mut image = None;
        for block in &blocks {
            if let Block::Paragraph(paragraph) = block {
                if let [Inline::Image(node)] = paragraph.inlines.as_slice() {
                    image = Some(node.clone());
                    break;
                }
            }
        }
        match image {
            Some(image) => {
                let mut figure = Figure::new(node(), image);
                figure.caption = caption;
                if !attr.id.is_empty() {
                    figure.label = Some(attr.id);
                }
                out.push(Block::Figure(figure));
            }
            None => out.extend(blocks),
        }
    }

    fn table(&mut self, value: Option<&Json>, out: &mut Vec<Block>) {
        let Some(parts) = value.and_then(Json::as_array) else {
            return;
        };
        // Pandoc >= 2.10: [attr, caption, colspecs, head, bodies, foot].
        if parts.len() >= 6 {
            let (columns, aligns) = modern_columns(parts.get(2));
            let mut rows = Vec::new();
            if let Some(head) = parts.get(3).and_then(Json::as_array) {
                self.append_rows(head.get(1), true, &aligns, &mut rows);
            }
            if let Some(bodies) = parts.get(4).and_then(Json::as_array) {
                for body in bodies {
                    let body = body.as_array().unwrap_or(&[]);
                    self.append_rows(body.get(2), true, &aligns, &mut rows);
                    self.append_rows(body.get(3), false, &aligns, &mut rows);
                }
            }
            if let Some(foot) = parts.get(5).and_then(Json::as_array) {
                self.append_rows(foot.get(1), false, &aligns, &mut rows);
            }
            let caption = self.caption(parts.get(1));
            let mut table = Table::new(node(), columns, rows);
            table.caption = caption;
            out.push(Block::Table(table));
        } else if parts.len() == 5 {
            self.legacy_table(parts, out);
        }
    }

    fn append_rows(
        &mut self,
        value: Option<&Json>,
        header: bool,
        aligns: &[CellAlign],
        out: &mut Vec<Row>,
    ) {
        let Some(rows) = value.and_then(Json::as_array) else {
            return;
        };
        for row in rows {
            let parts = row.as_array().unwrap_or(&[]);
            let cells = parts.get(1).and_then(Json::as_array).unwrap_or(&[]);
            let mut parsed = Vec::with_capacity(cells.len());
            for cell in cells {
                let parts = cell.as_array().unwrap_or(&[]);
                let rowspan = parts
                    .get(2)
                    .and_then(Json::as_u32)
                    .unwrap_or(1)
                    .clamp(1, u16::MAX as u32) as u16;
                let colspan = parts
                    .get(3)
                    .and_then(Json::as_u32)
                    .unwrap_or(1)
                    .clamp(1, u16::MAX as u32) as u16;
                let blocks = parts
                    .get(4)
                    .map(|value| self.blocks(value))
                    .unwrap_or_default();
                parsed.push(Cell::new(node(), blocks).with_spans(colspan, rowspan));
            }
            out.push(Row::new(node(), header, parsed));
        }
        // A table with no explicit colspecs still gets one column per cell.
        let _ = aligns;
    }

    fn legacy_table(&mut self, parts: &[Json], out: &mut Vec<Block>) {
        let caption = parts
            .first()
            .map(|value| self.inlines(value))
            .unwrap_or_default();
        let align_values = parts.get(1).and_then(Json::as_array).unwrap_or(&[]);
        let widths = parts.get(2).and_then(Json::as_array).unwrap_or(&[]);
        let mut columns = Vec::with_capacity(align_values.len());
        for (index, value) in align_values.iter().enumerate() {
            let align = align_of(Some(value));
            let share = widths
                .get(index)
                .filter(|value| !matches!(value, Json::Null))
                .map_or(0, Json::as_per_mille);
            columns.push(Column::new(node(), align).with_share(share));
        }
        let mut rows = Vec::new();
        for (source, header) in [(3usize, true), (4, false)] {
            let Some(source_rows) = parts.get(source).and_then(Json::as_array) else {
                continue;
            };
            for row in source_rows {
                let cells = row
                    .as_array()
                    .unwrap_or(&[])
                    .iter()
                    .map(|cell| Cell::new(node(), self.blocks(cell)))
                    .collect();
                rows.push(Row::new(node(), header, cells));
            }
        }
        if columns.is_empty() {
            let width = rows.iter().map(|row| row.cells.len()).max().unwrap_or(0);
            for _ in 0..width {
                columns.push(Column::new(node(), CellAlign::Default));
            }
        }
        let mut table = Table::new(node(), columns, rows);
        table.caption = caption;
        out.push(Block::Table(table));
    }

    fn caption(&mut self, value: Option<&Json>) -> Vec<Inline> {
        let Some(parts) = value.and_then(Json::as_array) else {
            return Vec::new();
        };
        // Modern caption: [short, blocks]. Legacy callers pass inlines and do
        // not reach this method.
        let blocks = self.blocks(parts.get(1).unwrap_or(&Json::Null));
        blocks_to_inlines(blocks)
    }

    // -----------------------------------------------------------------------
    // Inlines
    // -----------------------------------------------------------------------

    fn inlines(&mut self, value: &Json) -> Vec<Inline> {
        let items: Vec<&Json> = value
            .as_array()
            .map(|items| items.iter().collect())
            .unwrap_or_default();
        let mut out = self.inline_items(&items);
        coalesce_text(&mut out);
        out
    }

    /// Parse a slice of Pandoc inlines, pairing the raw HTML tags Pandoc keeps
    /// when Markdown contains inline HTML. `<strong>…</strong>` becomes a real
    /// `Strong` container instead of two visible tags, which is what a reader
    /// of the mixed source expects.
    fn inline_items(&mut self, items: &[&Json]) -> Vec<Inline> {
        let mut out = Vec::new();
        let mut index = 0usize;
        while index < items.len() {
            if let Some((tag, false)) = raw_html_tag(items[index]) {
                if let Some(kind) = wrapper_kind(&tag) {
                    if let Some(close) = matching_html_close(items, index + 1, &tag) {
                        let children = self.inline_items(&items[index + 1..close]);
                        out.push(wrap_html(kind, children));
                        index = close + 1;
                        continue;
                    }
                }
            }
            self.inline(items[index], &mut out);
            index += 1;
        }
        out
    }

    fn inline(&mut self, value: &Json, out: &mut Vec<Inline>) {
        let Some(kind) = tag(value) else {
            return;
        };
        let c = content(value);
        match kind {
            "Str" => {
                if let Some(text) = c.and_then(Json::as_str) {
                    out.push(Inline::Text(Text::new(node(), text)));
                }
            }
            "Space" | "SoftBreak" => {
                out.push(Inline::Text(Text::new(node(), " ")));
            }
            "LineBreak" => {
                out.push(Inline::LineBreak(LineBreak::new(
                    node(),
                    LineBreakKind::Hard,
                )));
            }
            "Emph" => out.push(Inline::Emphasis(Container::new(
                node(),
                c.map(|value| self.inlines(value)).unwrap_or_default(),
            ))),
            "Underline" => out.push(Inline::Underline(Container::new(
                node(),
                c.map(|value| self.inlines(value)).unwrap_or_default(),
            ))),
            "Strong" => out.push(Inline::Strong(Container::new(
                node(),
                c.map(|value| self.inlines(value)).unwrap_or_default(),
            ))),
            "Strikeout" => out.push(Inline::Strikethrough(Container::new(
                node(),
                c.map(|value| self.inlines(value)).unwrap_or_default(),
            ))),
            "Superscript" => out.push(Inline::Superscript(Container::new(
                node(),
                c.map(|value| self.inlines(value)).unwrap_or_default(),
            ))),
            "Subscript" => out.push(Inline::Subscript(Container::new(
                node(),
                c.map(|value| self.inlines(value)).unwrap_or_default(),
            ))),
            "SmallCaps" => out.push(Inline::SmallCaps(Container::new(
                node(),
                c.map(|value| self.inlines(value)).unwrap_or_default(),
            ))),
            "Quoted" => {
                let parts = c.and_then(Json::as_array).unwrap_or(&[]);
                let single = parts.first().and_then(tag) == Some("SingleQuote");
                let (open, close) = if single {
                    ("‘", "’")
                } else {
                    ("“", "”")
                };
                out.push(Inline::Text(Text::new(node(), open)));
                if let Some(inner) = parts.get(1) {
                    out.extend(self.inlines(inner));
                }
                out.push(Inline::Text(Text::new(node(), close)));
            }
            "Code" => {
                let parts = c.and_then(Json::as_array).unwrap_or(&[]);
                if let Some(text) = parts.get(1).and_then(Json::as_str) {
                    out.push(Inline::Code(Code::new(node(), text)));
                }
            }
            "Math" => {
                let parts = c.and_then(Json::as_array).unwrap_or(&[]);
                if let Some(source) = parts.get(1).and_then(Json::as_str) {
                    out.push(Inline::Math(MathInline::new(node(), source)));
                }
            }
            "RawInline" => {
                let parts = c.and_then(Json::as_array).unwrap_or(&[]);
                let format = parts.first().and_then(Json::as_str).unwrap_or("");
                let text = parts.get(1).and_then(Json::as_str).unwrap_or("");
                self.raw_inline(format, text, out);
            }
            "Link" => {
                let parts = c.and_then(Json::as_array).unwrap_or(&[]);
                let children = parts
                    .get(1)
                    .map(|value| self.inlines(value))
                    .unwrap_or_default();
                let target = parts.get(2).and_then(Json::as_array).unwrap_or(&[]);
                let href = target.first().and_then(Json::as_str).unwrap_or("");
                let mut link = Link::new(node(), href, children);
                if let Some(title) = target.get(1).and_then(Json::as_str) {
                    if !title.is_empty() {
                        link.title = Some(String::from(title));
                    }
                }
                let attr = parts.first().map(parse_attr).unwrap_or_default();
                apply_attr(&mut link.meta, &attr);
                out.push(Inline::Link(link));
            }
            "Image" => {
                let parts = c.and_then(Json::as_array).unwrap_or(&[]);
                let alt = parts
                    .get(1)
                    .map(|value| plain_text(&self.inlines(value)))
                    .unwrap_or_default();
                let target = parts.get(2).and_then(Json::as_array).unwrap_or(&[]);
                let src = target.first().and_then(Json::as_str).unwrap_or("");
                let mut reference = ImageRef::new(src);
                if !alt.is_empty() {
                    reference = reference.with_alt(alt);
                }
                if let Some(title) = target.get(1).and_then(Json::as_str) {
                    if !title.is_empty() {
                        reference = reference.with_title(title);
                    }
                }
                out.push(Inline::Image(Image::new(node(), reference)));
            }
            "Note" => {
                let blocks = c.map(|value| self.blocks(value)).unwrap_or_default();
                self.note_serial += 1;
                let label = format!("pandoc-note-{}", self.note_serial);
                self.footnotes
                    .push(FootnoteDef::new(node(), label.clone(), blocks));
                out.push(Inline::FootnoteRef(FootnoteRef::new(node(), label)));
            }
            "Cite" => {
                // Citations have no bibliography in DocIR yet. The display
                // inlines are what Pandoc would render, so keep them.
                let parts = c.and_then(Json::as_array).unwrap_or(&[]);
                if let Some(display) = parts.get(1) {
                    out.extend(self.inlines(display));
                }
            }
            "Span" => {
                let parts = c.and_then(Json::as_array).unwrap_or(&[]);
                if let Some(inner) = parts.get(1) {
                    out.extend(self.inlines(inner));
                }
            }
            other => {
                if let Some(items) = c.filter(|value| value.as_array().is_some()) {
                    let parsed = self.inlines(items);
                    if !parsed.is_empty() {
                        out.extend(parsed);
                        return;
                    }
                }
                let value = c.map(Json::to_json).unwrap_or_default();
                out.push(Inline::Raw(RawInline::new(
                    node(),
                    RawContent::new(format!("pandoc-{other}"), value),
                )));
            }
        }
    }

    fn raw_inline(&mut self, format: &str, text: &str, out: &mut Vec<Inline>) {
        match format {
            "html" | "html4" | "html5" => {
                let mut blocks = soma_html::parse_html_fragment(text);
                if blocks.len() == 1 {
                    if let Block::Paragraph(paragraph) = blocks.remove(0) {
                        out.extend(paragraph.inlines);
                        return;
                    }
                }
            }
            "latex" | "tex" => {
                let (inlines, footnotes) = soma_latex::parse_latex_inline_fragment(text);
                if !inlines.is_empty() {
                    self.footnotes.extend(footnotes);
                    out.extend(inlines);
                    return;
                }
            }
            _ => {}
        }
        out.push(Inline::Raw(RawInline::new(
            node(),
            RawContent::new(format, text).with_fallback(text),
        )));
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn node() -> NodeMeta {
    NodeMeta::synthesized()
}

fn tag(value: &Json) -> Option<&str> {
    value.get("t").and_then(Json::as_str)
}

fn content(value: &Json) -> Option<&Json> {
    value.get("c")
}

#[derive(Default)]
struct Attr {
    id: String,
    classes: Vec<String>,
    keyvals: Vec<(String, String)>,
}

fn parse_attr(value: &Json) -> Attr {
    let parts = value.as_array().unwrap_or(&[]);
    let id = parts.first().and_then(Json::as_str).unwrap_or("");
    let classes = parts
        .get(1)
        .and_then(Json::as_array)
        .unwrap_or(&[])
        .iter()
        .filter_map(Json::as_str)
        .map(bounded)
        .take(soma_doc::attrs::MAX_CLASSES)
        .collect();
    let keyvals = parts
        .get(2)
        .and_then(Json::as_array)
        .unwrap_or(&[])
        .iter()
        .filter_map(|pair| {
            let pair = pair.as_array()?;
            let key = pair.first()?.as_str()?;
            let value = pair.get(1)?.as_str()?;
            Some((String::from(key), String::from(value)))
        })
        .collect();
    Attr {
        id: bounded(id),
        classes,
        keyvals,
    }
}

#[derive(Clone, Copy)]
enum HtmlWrapper {
    Strong,
    Emphasis,
    Underline,
    Strikethrough,
    Superscript,
    Subscript,
    SmallCaps,
}

/// The Pandoc `RawInline` is one HTML tag naming a wrapper SOMA can model.
/// `None` means the tag is either not HTML or not a semantic container.
fn raw_html_tag(value: &Json) -> Option<(String, bool)> {
    if tag(value)? != "RawInline" {
        return None;
    }
    let parts = content(value)?.as_array()?;
    if parts.first()?.as_str()? != "html" {
        return None;
    }
    let text = parts.get(1)?.as_str()?.trim();
    if !text.starts_with('<') || !text.ends_with('>') {
        return None;
    }
    let body = &text[1..text.len() - 1];
    let (closing, body) = match body.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, body),
    };
    let name: String = body
        .chars()
        .take_while(|ch| ch.is_ascii_alphanumeric())
        .collect();
    if name.is_empty() {
        return None;
    }
    Some((name.to_ascii_lowercase(), closing))
}

fn wrapper_kind(tag: &str) -> Option<HtmlWrapper> {
    match tag {
        "strong" | "b" => Some(HtmlWrapper::Strong),
        "em" | "i" => Some(HtmlWrapper::Emphasis),
        "u" | "ins" => Some(HtmlWrapper::Underline),
        "del" | "s" | "strike" => Some(HtmlWrapper::Strikethrough),
        "sup" => Some(HtmlWrapper::Superscript),
        "sub" => Some(HtmlWrapper::Subscript),
        "small" => Some(HtmlWrapper::SmallCaps),
        _ => None,
    }
}

fn wrap_html(kind: HtmlWrapper, children: Vec<Inline>) -> Inline {
    let container = Container::new(node(), children);
    match kind {
        HtmlWrapper::Strong => Inline::Strong(container),
        HtmlWrapper::Emphasis => Inline::Emphasis(container),
        HtmlWrapper::Underline => Inline::Underline(container),
        HtmlWrapper::Strikethrough => Inline::Strikethrough(container),
        HtmlWrapper::Superscript => Inline::Superscript(container),
        HtmlWrapper::Subscript => Inline::Subscript(container),
        HtmlWrapper::SmallCaps => Inline::SmallCaps(container),
    }
}

fn matching_html_close(items: &[&Json], start: usize, tag: &str) -> Option<usize> {
    let mut depth = 1usize;
    for (offset, item) in items.iter().enumerate().skip(start) {
        let Some((name, closing)) = raw_html_tag(item) else {
            continue;
        };
        if name != tag {
            continue;
        }
        if closing {
            depth -= 1;
            if depth == 0 {
                return Some(offset);
            }
        } else {
            depth += 1;
        }
    }
    None
}

fn apply_attr(meta: &mut NodeMeta, attr: &Attr) {
    if !attr.id.is_empty() {
        meta.attrs.anchor = Some(attr.id.clone());
    }
    if !attr.classes.is_empty() {
        meta.attrs.classes = attr.classes.clone();
    }
    for (key, value) in &attr.keyvals {
        if key == "lang" {
            meta.attrs.lang = Some(bounded(value));
        }
    }
}

/// Trim a source string to the DocIR attribute limit on a character boundary.
fn bounded(value: &str) -> String {
    let limit = soma_doc::attrs::MAX_ATTR_LEN;
    if value.len() <= limit {
        return String::from(value);
    }
    let mut out = String::new();
    for ch in value.chars() {
        if out.len() + ch.len_utf8() > limit {
            break;
        }
        out.push(ch);
    }
    out
}

fn modern_columns(value: Option<&Json>) -> (Vec<Column>, Vec<CellAlign>) {
    let mut columns = Vec::new();
    let mut aligns = Vec::new();
    if let Some(specs) = value.and_then(Json::as_array) {
        for spec in specs {
            let parts = spec.as_array().unwrap_or(&[]);
            let align = align_of(parts.first());
            let share = parts
                .get(1)
                .filter(|width| tag(width) == Some("ColWidth"))
                .and_then(|width| width.get("c"))
                .map_or(0, Json::as_per_mille);
            columns.push(Column::new(node(), align).with_share(share));
            aligns.push(align);
        }
    }
    (columns, aligns)
}

fn align_of(value: Option<&Json>) -> CellAlign {
    match value.and_then(tag) {
        Some("AlignLeft") => CellAlign::Left,
        Some("AlignCenter") => CellAlign::Center,
        Some("AlignRight") => CellAlign::Right,
        _ => CellAlign::Default,
    }
}

fn display_math(value: &Json) -> Option<String> {
    let items = value.as_array()?;
    if items.len() != 1 {
        return None;
    }
    let math = &items[0];
    if tag(math)? != "Math" {
        return None;
    }
    let parts = content(math)?.as_array()?;
    if parts.first().and_then(tag)? != "DisplayMath" {
        return None;
    }
    parts.get(1)?.as_str().map(String::from)
}

fn blocks_to_inlines(blocks: Vec<Block>) -> Vec<Inline> {
    let mut out = Vec::new();
    for block in blocks {
        let inlines = match block {
            Block::Paragraph(paragraph) => paragraph.inlines,
            Block::Heading(heading) => heading.inlines,
            _ => continue,
        };
        if !out.is_empty() {
            out.push(Inline::Text(Text::new(node(), " ")));
        }
        out.extend(inlines);
    }
    coalesce_text(&mut out);
    out
}

fn coalesce_text(inlines: &mut Vec<Inline>) {
    let mut out: Vec<Inline> = Vec::with_capacity(inlines.len());
    for inline in inlines.drain(..) {
        if let (Some(Inline::Text(previous)), Inline::Text(next)) = (out.last_mut(), &inline) {
            previous.value.push_str(&next.value);
        } else {
            out.push(inline);
        }
    }
    *inlines = out;
}

fn plain_text(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            Inline::Text(text) => out.push_str(&text.value),
            Inline::Code(code) => out.push_str(&code.value),
            Inline::Math(math) => out.push_str(&math.source),
            Inline::Strong(container)
            | Inline::Emphasis(container)
            | Inline::Underline(container)
            | Inline::Strikethrough(container)
            | Inline::SmallCaps(container)
            | Inline::Superscript(container)
            | Inline::Subscript(container) => out.push_str(&plain_text(&container.children)),
            Inline::Link(link) => out.push_str(&plain_text(&link.children)),
            Inline::Image(image) => {
                if let Some(alt) = &image.source.alt {
                    out.push_str(alt);
                }
            }
            Inline::LineBreak(_) => out.push(' '),
            Inline::Ruby(ruby) => out.push_str(&ruby.base),
            Inline::Raw(raw) => out.push_str(&raw.content.fallback),
            Inline::FootnoteRef(_) | Inline::Index(_) => {}
        }
    }
    out
}

fn meta_text(value: &Json) -> String {
    match tag(value) {
        Some("MetaString") => content(value)
            .and_then(Json::as_str)
            .map(String::from)
            .unwrap_or_default(),
        Some("MetaInlines") => content(value).map(json_inlines_text).unwrap_or_default(),
        Some("MetaBlocks") => content(value)
            .and_then(Json::as_array)
            .map(|blocks| {
                blocks
                    .iter()
                    .map(json_block_text)
                    .filter(|text| !text.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default(),
        Some("MetaList") => content(value)
            .and_then(Json::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(meta_text)
                    .filter(|text| !text.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default(),
        Some("MetaBool") => content(value)
            .and_then(Json::as_bool)
            .map(|value| String::from(if value { "true" } else { "false" }))
            .unwrap_or_default(),
        Some("MetaMap") => content(value)
            .and_then(Json::as_object)
            .map(|fields| {
                fields
                    .iter()
                    .map(|(key, value)| format!("{key}: {}", meta_text(value)))
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .unwrap_or_default(),
        _ => String::new(),
    }
}

fn json_inlines_text(value: &Json) -> String {
    let mut out = String::new();
    if let Some(items) = value.as_array() {
        for item in items {
            out.push_str(&json_inline_text(item));
        }
    }
    out
}

fn json_inline_text(value: &Json) -> String {
    let Some(kind) = tag(value) else {
        return String::new();
    };
    let c = content(value);
    match kind {
        "Str" => c
            .and_then(Json::as_str)
            .map(String::from)
            .unwrap_or_default(),
        "Space" | "SoftBreak" | "LineBreak" => String::from(" "),
        "Code" | "Math" => c
            .and_then(Json::as_array)
            .and_then(|parts| parts.get(1))
            .and_then(Json::as_str)
            .map(String::from)
            .unwrap_or_default(),
        "Emph" | "Underline" | "Strong" | "Strikeout" | "Superscript" | "Subscript"
        | "SmallCaps" | "Cite" | "Span" => c.map(json_inlines_text).unwrap_or_default(),
        "Quoted" => c
            .and_then(Json::as_array)
            .and_then(|parts| parts.get(1))
            .map(json_inlines_text)
            .unwrap_or_default(),
        "Link" => c
            .and_then(Json::as_array)
            .and_then(|parts| parts.get(1))
            .map(json_inlines_text)
            .unwrap_or_default(),
        "Image" => c
            .and_then(Json::as_array)
            .and_then(|parts| parts.get(1))
            .map(json_inlines_text)
            .unwrap_or_default(),
        "RawInline" => c
            .and_then(Json::as_array)
            .and_then(|parts| parts.get(1))
            .and_then(Json::as_str)
            .map(String::from)
            .unwrap_or_default(),
        _ => String::new(),
    }
}

fn json_block_text(value: &Json) -> String {
    match tag(value) {
        Some("Plain" | "Para" | "Header") => content(value)
            .and_then(Json::as_array)
            .and_then(|parts| {
                if tag(value) == Some("Header") {
                    parts.last()
                } else {
                    parts.first()
                }
            })
            .map(json_inlines_text)
            .unwrap_or_default(),
        Some("CodeBlock") => content(value)
            .and_then(Json::as_array)
            .and_then(|parts| parts.get(1))
            .and_then(Json::as_str)
            .map(String::from)
            .unwrap_or_default(),
        _ => String::new(),
    }
}

fn meta_author(value: &Json) -> Option<Author> {
    match tag(value) {
        Some("MetaMap") => {
            let fields = content(value)?.as_object()?;
            let mut author = Author::new("");
            for (key, value) in fields {
                let text = meta_text(value);
                match key.as_str() {
                    "name" => author.name = text,
                    "affiliation" => author.affiliation = Some(text),
                    "email" => author.email = Some(text),
                    "orcid" => author.orcid = Some(text),
                    _ => {}
                }
            }
            if author.name.is_empty() {
                None
            } else {
                Some(author)
            }
        }
        _ => {
            let name = meta_text(value);
            if name.is_empty() {
                None
            } else {
                Some(Author::new(name))
            }
        }
    }
}

fn parse_iso_date(text: &str) -> Option<Date> {
    let text = text.trim();
    let text = text
        .split_once('T')
        .or_else(|| text.split_once(' '))
        .map_or(text, |(date, _)| date);
    let mut parts = text.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u8 = parts.next()?.parse().ok()?;
    let day: u8 = parts.next()?.parse().ok()?;
    let date = Date::new(year, month, day);
    date.is_in_range().then_some(date)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_minimal_pandoc_document_becomes_docir() {
        let source = r#"{
            "pandoc-api-version": [1, 23, 1],
            "meta": {"title": {"t": "MetaInlines", "c": [
                {"t": "Str", "c": "标题"}
            ]}},
            "blocks": [
                {"t": "Header", "c": [1, ["top", ["cls"], []], [
                    {"t": "Str", "c": "标题"}
                ]]},
                {"t": "Para", "c": [
                    {"t": "Str", "c": "正文"},
                    {"t": "Space"},
                    {"t": "Strong", "c": [{"t": "Str", "c": "粗体"}]},
                    {"t": "Str", "c": "。"}
                ]}
            ]
        }"#;
        let document = parse_pandoc_json(source).expect("parse");
        assert_eq!(document.blocks.len(), 2);
        assert_eq!(document.meta.language, None);
        assert_eq!(
            document.meta.title.as_ref().map(|v| plain_text(v)),
            Some(String::from("标题"))
        );
        assert!(matches!(document.blocks[0], Block::Heading(_)));
        let Block::Paragraph(paragraph) = &document.blocks[1] else {
            panic!("paragraph");
        };
        assert!(paragraph
            .inlines
            .iter()
            .any(|inline| matches!(inline, Inline::Strong(_))));
    }

    #[test]
    fn notes_become_footnote_definitions() {
        let source = r#"{
            "pandoc-api-version": [1, 23, 1],
            "meta": {},
            "blocks": [{"t": "Para", "c": [
                {"t": "Str", "c": "正文"},
                {"t": "Note", "c": [
                    {"t": "Para", "c": [{"t": "Str", "c": "脚注"}]}
                ]}
            ]}]
        }"#;
        let document = parse_pandoc_json(source).expect("parse");
        assert_eq!(document.footnotes.len(), 1);
        assert_eq!(document.footnotes[0].label, "pandoc-note-1");
        assert!(document.blocks.iter().any(|block| match block {
            Block::Paragraph(paragraph) => paragraph
                .inlines
                .iter()
                .any(|inline| matches!(inline, Inline::FootnoteRef(_))),
            _ => false,
        }));
    }

    #[test]
    fn modern_and_legacy_tables_keep_cells() {
        let modern = r#"{
            "pandoc-api-version": [1, 23, 1],
            "meta": {},
            "blocks": [{"t": "Table", "c": [
                ["", [], []],
                [null, [{"t": "Para", "c": [{"t": "Str", "c": "题注"}]}]],
                [[{"t": "AlignLeft"}, {"t": "ColWidth", "c": 0.25}],
                 [{"t": "AlignRight"}, {"t": "ColWidthDefault"}]],
                [["", [], []], [[["", [], []], [
                    [["", [], []], {"t": "AlignDefault"}, 1, 1, [
                        {"t": "Plain", "c": [{"t": "Str", "c": "甲"}]}
                    ]],
                    [["", [], []], {"t": "AlignDefault"}, 1, 1, [
                        {"t": "Plain", "c": [{"t": "Str", "c": "乙"}]}
                    ]]
                ]]]],
                [],
                [["", [], []], []]
            ]}]
        }"#;
        let document = parse_pandoc_json(modern).expect("parse");
        let Block::Table(table) = &document.blocks[0] else {
            panic!("table");
        };
        assert_eq!(table.columns.len(), 2);
        assert_eq!(table.columns[0].share, 250);
        assert_eq!(table.rows.len(), 1);
        assert!(table.rows[0].header);
        assert_eq!(table.rows[0].cells.len(), 2);
        assert_eq!(plain_text(table.caption.as_slice()), "题注");

        let legacy = r#"{
            "pandoc-api-version": [1, 22],
            "meta": {},
            "blocks": [{"t": "Table", "c": [
                [{"t": "Str", "c": "题注"}],
                [{"t": "AlignLeft"}, {"t": "AlignRight"}],
                [0.5, 0.5],
                [[[{"t": "Plain", "c": [{"t": "Str", "c": "甲"}]}],
                  [{"t": "Plain", "c": [{"t": "Str", "c": "乙"}]}]]],
                []
            ]}]
        }"#;
        let document = parse_pandoc_json(legacy).expect("parse");
        let Block::Table(table) = &document.blocks[0] else {
            panic!("table");
        };
        assert_eq!(table.columns.len(), 2);
        assert_eq!(table.columns[1].align, CellAlign::Right);
        assert_eq!(table.rows.len(), 1);
        assert!(table.rows[0].header);
    }

    #[test]
    fn definition_lists_become_run_in_items() {
        let source = r#"{
            "pandoc-api-version": [1, 23, 1],
            "meta": {},
            "blocks": [{"t": "DefinitionList", "c": [
                [[{"t": "Str", "c": "断行"}], [[
                    {"t": "Para", "c": [{"t": "Str", "c": "全局最优。"}]}
                ]]]
            ]}]
        }"#;
        let document = parse_pandoc_json(source).expect("parse");
        let Block::List(list) = &document.blocks[0] else {
            panic!("list");
        };
        assert_eq!(list.items.len(), 1);
        assert_eq!(
            list.items[0].meta.attrs.role.as_deref(),
            Some("description")
        );
        let Block::Paragraph(paragraph) = &list.items[0].blocks[0] else {
            panic!("paragraph");
        };
        assert!(matches!(paragraph.inlines[0], Inline::Strong(_)));
        assert!(matches!(paragraph.inlines[1], Inline::Text(_)));
    }

    #[test]
    fn missing_api_version_is_rejected() {
        let error = parse_pandoc_json("{\"blocks\": []}").expect_err("error");
        assert!(error.reason.contains("pandoc-api-version"));
    }
}
