//! Mermaid `stateDiagram` / `stateDiagram-v2` frontend.
//!
//! The accepted subset is the transition graph models actually emit:
//! `State --> State`, optional `: label`, `[*]` start/end pseudo-states, and
//! `direction LR|RL|TB|BT`. Composite states and notes are rejected instead of
//! being drawn as something else.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::ir::{Diagram, Direction, Edge, LineStyle, Node, Shape, Style, Tip};
use crate::mermaid::{decode_label, split_lines};
use crate::DiagramError;

const MAX_NODES: usize = 2000;
const MAX_EDGES: usize = 8000;
const START_ID: &str = "__soma_start__";
const END_ID: &str = "__soma_end__";

pub(crate) fn parse(source: &str) -> Result<Diagram, DiagramError> {
    let mut builder = Builder::new();
    let mut seen_header = false;

    for (index, raw) in source.lines().enumerate() {
        let line = index as u32 + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with("%%") || trimmed == "---" {
            continue;
        }
        if !seen_header {
            if trimmed == "stateDiagram" || trimmed == "stateDiagram-v2" {
                seen_header = true;
                continue;
            }
            return Err(DiagramError::at(line, "expected `stateDiagram-v2`"));
        }
        if let Some(rest) = keyword(trimmed, "direction") {
            builder.diagram.direction = Some(parse_direction(rest).unwrap_or(Direction::TopBottom));
            continue;
        }
        if keyword(trimmed, "note").is_some() {
            return Err(DiagramError::at(line, "state notes are not supported"));
        }
        if keyword(trimmed, "hide").is_some()
            || keyword(trimmed, "classDef").is_some()
            || keyword(trimmed, "class").is_some()
            || keyword(trimmed, "style").is_some()
            || keyword(trimmed, "scale").is_some()
        {
            continue;
        }
        if let Some(rest) = keyword(trimmed, "state") {
            builder.declaration(rest.trim(), line)?;
            continue;
        }
        builder.transition(trimmed, line)?;
    }

    if !seen_header {
        return Err(DiagramError::at(0, "expected `stateDiagram-v2`"));
    }
    Ok(builder.diagram)
}

fn keyword<'a>(statement: &'a str, word: &str) -> Option<&'a str> {
    let rest = statement.strip_prefix(word)?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest.trim_start())
    } else {
        None
    }
}

fn parse_direction(text: &str) -> Option<Direction> {
    let token = text.split_whitespace().next()?.to_ascii_uppercase();
    Some(match token.as_str() {
        "TD" | "TB" => Direction::TopBottom,
        "BT" => Direction::BottomTop,
        "LR" => Direction::LeftRight,
        "RL" => Direction::RightLeft,
        _ => return None,
    })
}

struct Builder {
    diagram: Diagram,
    index: BTreeMap<String, usize>,
    start: Option<usize>,
    end: Option<usize>,
}

impl Builder {
    fn new() -> Self {
        Self {
            diagram: Diagram::default(),
            index: BTreeMap::new(),
            start: None,
            end: None,
        }
    }

    fn node(
        &mut self,
        id: &str,
        label: Option<Vec<String>>,
        line: u32,
    ) -> Result<usize, DiagramError> {
        if let Some(index) = self.index.get(id) {
            if let Some(lines) = label {
                self.diagram.nodes[*index].lines = lines;
            }
            return Ok(*index);
        }
        if self.diagram.nodes.len() >= MAX_NODES {
            return Err(DiagramError::at(line, "too many diagram nodes"));
        }
        let index = self.diagram.nodes.len();
        self.diagram.nodes.push(Node {
            id: id.to_string(),
            lines: label.unwrap_or_default(),
            shape: Shape::Round,
            class: None,
            style: Style::default(),
            order: index,
        });
        self.index.insert(id.to_string(), index);
        Ok(index)
    }

    fn start(&mut self, line: u32) -> Result<usize, DiagramError> {
        if let Some(index) = self.start {
            return Ok(index);
        }
        let index = self.node(START_ID, Some(vec![String::new()]), line)?;
        self.diagram.nodes[index].shape = Shape::Circle;
        self.diagram.nodes[index].style.fill = Some(0x000000);
        self.diagram.nodes[index].style.stroke = Some(0x000000);
        self.start = Some(index);
        Ok(index)
    }

    fn end(&mut self, line: u32) -> Result<usize, DiagramError> {
        if let Some(index) = self.end {
            return Ok(index);
        }
        let index = self.node(END_ID, Some(vec![String::new()]), line)?;
        self.diagram.nodes[index].shape = Shape::DoubleCircle;
        self.end = Some(index);
        Ok(index)
    }

    fn edge(
        &mut self,
        from: usize,
        to: usize,
        label: Vec<String>,
        line: u32,
    ) -> Result<(), DiagramError> {
        if self.diagram.edges.len() >= MAX_EDGES {
            return Err(DiagramError::at(line, "too many diagram edges"));
        }
        let order = self.diagram.edges.len();
        self.diagram.edges.push(Edge {
            from,
            to,
            lines: label,
            line: LineStyle::Solid,
            start_tip: Tip::None,
            end_tip: Tip::Arrow,
            span: 1,
            visible: true,
            constraint: true,
            style: Style::default(),
            order,
        });
        Ok(())
    }

    /// `state Name` or `state "Display name" as Name`.
    fn declaration(&mut self, rest: &str, line: u32) -> Result<(), DiagramError> {
        let rest = rest.trim();
        if rest.is_empty() {
            return Err(DiagramError::at(line, "`state` needs a name"));
        }
        if rest.contains('{') {
            return Err(DiagramError::at(line, "composite states are not supported"));
        }
        if let Some(rest) = rest.strip_prefix('"') {
            let Some(close) = rest.find('"') else {
                return Err(DiagramError::at(line, "unclosed state description"));
            };
            let label = parse_label(&rest[..close]);
            let tail = rest[close + 1..].trim();
            let Some(id) = keyword(tail, "as") else {
                return Err(DiagramError::at(
                    line,
                    "expected `as <id>` after the description",
                ));
            };
            let id = id.trim();
            if id.is_empty() {
                return Err(DiagramError::at(line, "`as` needs a state id"));
            }
            self.node(id, Some(label), line)?;
            return Ok(());
        }
        let id = rest.split_whitespace().next().unwrap_or(rest);
        if id.is_empty() {
            return Err(DiagramError::at(line, "`state` needs a name"));
        }
        self.node(id, None, line)?;
        Ok(())
    }

    /// `A --> B` or `A --> B : label`. `[*]` is the start or end pseudo-state
    /// depending on which side it appears.
    fn transition(&mut self, statement: &str, line: u32) -> Result<(), DiagramError> {
        let Some(arrow) = statement.find("-->") else {
            return Err(DiagramError::at(line, "expected a state transition"));
        };
        let left = statement[..arrow].trim();
        let right = statement[arrow + 3..].trim();
        if left.is_empty() || right.is_empty() {
            return Err(DiagramError::at(line, "expected a state on both sides"));
        }
        let (target, label) = split_label(right);
        let from = self.state_ref(left, line, true)?;
        let to = self.state_ref(target, line, false)?;
        self.edge(from, to, label, line)
    }

    fn state_ref(&mut self, text: &str, line: u32, source: bool) -> Result<usize, DiagramError> {
        let text = text.trim();
        if text == "[*]" {
            return if source {
                self.start(line)
            } else {
                self.end(line)
            };
        }
        if text.contains(char::is_whitespace) {
            return Err(DiagramError::at(line, "state ids cannot contain spaces"));
        }
        self.node(text, None, line)
    }
}

fn split_label(text: &str) -> (&str, Vec<String>) {
    let mut quoted = false;
    for (index, ch) in text.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            ':' if !quoted => {
                let label = text[index + 1..].trim();
                return (text[..index].trim(), parse_label(label));
            }
            _ => {}
        }
    }
    (text, Vec::new())
}

fn parse_label(text: &str) -> Vec<String> {
    let text = text.trim();
    let text = text
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(text);
    split_lines(&decode_label(text))
}
