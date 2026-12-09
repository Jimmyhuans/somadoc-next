//! Markdown-outline mind map frontend (the `xmind` fence).
//!
//! Models often describe an XMind tree as headings: `# root`, `## branch`,
//! `### leaf`. This frontend turns that outline into the same layered diagram
//! IR. A real `.xmind` archive is a ZIP container and is not accepted here.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ir::{Diagram, Direction, Edge, LineStyle, Node, Shape, Style, Tip};
use crate::mermaid::split_lines;
use crate::DiagramError;

const MAX_NODES: usize = 2000;
const MAX_EDGES: usize = 8000;

pub(crate) fn parse(source: &str) -> Result<Diagram, DiagramError> {
    let mut diagram = Diagram {
        // A mind map grows from the root to the right.
        direction: Some(Direction::LeftRight),
        ..Diagram::default()
    };
    // `parents[level]` is the most recent node at that level.
    let mut parents: Vec<Option<usize>> = Vec::new();
    let mut has_root = false;

    for (line_index, raw) in source.lines().enumerate() {
        let line = line_index as u32 + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with("%%") {
            continue;
        }
        let level = trimmed.chars().take_while(|ch| *ch == '#').count();
        if level == 0 {
            return Err(DiagramError::at(line, "expected a `#` heading"));
        }
        if level > 6 {
            return Err(DiagramError::at(line, "outline is at most six levels deep"));
        }
        let rest = trimmed[level..].trim_start();
        if rest.is_empty() {
            return Err(DiagramError::at(line, "heading needs text"));
        }
        if level > 1 && parents.get(level - 1).copied().flatten().is_none() {
            return Err(DiagramError::at(line, "outline level skips a parent"));
        }
        if level == 1 && has_root {
            return Err(DiagramError::at(line, "outline needs one root"));
        }
        if diagram.nodes.len() >= MAX_NODES {
            return Err(DiagramError::at(line, "too many diagram nodes"));
        }

        let order = diagram.nodes.len();
        let id = if level == 1 {
            String::from("root")
        } else {
            format!("n{order}")
        };
        diagram.nodes.push(Node {
            id,
            lines: split_lines(rest),
            shape: Shape::Round,
            class: None,
            style: Style::default(),
            order,
        });
        let child = order;

        if level > 1 {
            let parent = parents[level - 1].expect("checked above");
            if diagram.edges.len() >= MAX_EDGES {
                return Err(DiagramError::at(line, "too many diagram edges"));
            }
            let edge_order = diagram.edges.len();
            diagram.edges.push(Edge {
                from: parent,
                to: child,
                lines: Vec::new(),
                line: LineStyle::Solid,
                start_tip: Tip::None,
                end_tip: Tip::Arrow,
                span: 1,
                visible: true,
                constraint: true,
                style: Style::default(),
                order: edge_order,
            });
        } else {
            has_root = true;
        }

        // Deeper siblings from the previous branch must not become parents.
        parents.truncate(level);
        parents.resize(level + 1, None);
        parents[level] = Some(child);
    }

    if !has_root {
        return Err(DiagramError::at(0, "empty outline"));
    }
    Ok(diagram)
}
