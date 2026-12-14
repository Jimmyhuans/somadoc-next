//! The automation command registry: one table behind `soma commands`,
//! `engine.commands`, the MCP `command_list` tool and `soma://commands`.
//!
//! Every entry maps to a real capability of the pipeline. Parameter validation
//! is strict: `params` must be a JSON object (or absent/null), unknown keys are
//! errors naming the key, required keys are enforced and choice values are
//! checked before any work starts.

use serde_json::{json, Value};

use crate::automation::{AutomationError, Result};

/// What a parameter accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamKind {
    /// Any string.
    Text,
    /// A path beneath the automation read or write root (validated by the workspace).
    Path,
    /// One of a fixed set of names.
    Choice(&'static [&'static str]),
}

impl ParamKind {
    fn type_name(self) -> String {
        match self {
            Self::Text => String::from("string"),
            Self::Path => String::from("path"),
            Self::Choice(choices) => choices.join("|"),
        }
    }
}

/// One command parameter.
pub struct ParamSpec {
    pub name: &'static str,
    pub required: bool,
    pub kind: ParamKind,
    pub doc: &'static str,
}

/// One command.
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub summary: &'static str,
    /// True when the command needs an open document (`doc.open` first).
    pub needs_document: bool,
    /// True when the command never writes to the filesystem.
    pub read_only: bool,
    pub params: &'static [ParamSpec],
}

const FORMATS: &[&str] = &["html", "svg", "json", "pdf"];
const DIALECTS: &[&str] = &["mermaid", "dot", "xmind"];

/// The registry. Ids are `<noun>.<verb>` and stable.
pub const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: "doc.check",
        label: "Check document",
        summary: "Lay out the open document and report pages, blocks, lines, overflow pages, non-normal blocks and the canonical hash.",
        needs_document: true,
        read_only: true,
        params: &[],
    },
    CommandSpec {
        id: "doc.render",
        label: "Render document",
        summary: "Render the open document as html, svg, canonical json or pdf; returned inline, or written beneath the write root with `out`.",
        needs_document: true,
        read_only: false,
        params: &[
            ParamSpec {
                name: "format",
                required: false,
                kind: ParamKind::Choice(FORMATS),
                doc: "output format (default html)",
            },
            ParamSpec {
                name: "out",
                required: false,
                kind: ParamKind::Path,
                doc: "write the output to this path beneath the write root instead of returning it",
            },
        ],
    },
    CommandSpec {
        id: "doc.pages",
        label: "Canonical page layout",
        summary: "The canonical page result (same JSON as `--format json`): pages, blocks and line boxes.",
        needs_document: true,
        read_only: true,
        params: &[],
    },
    CommandSpec {
        id: "doc.outline",
        label: "Document outline",
        summary: "Headings with level and text in document order.",
        needs_document: true,
        read_only: true,
        params: &[],
    },
    CommandSpec {
        id: "text.extract",
        label: "Extract text",
        summary: "Plain-text projection of the parsed document.",
        needs_document: true,
        read_only: true,
        params: &[],
    },
    CommandSpec {
        id: "diagram.tikz",
        label: "Compile diagram to TikZ",
        summary: "Compile a Mermaid, Graphviz DOT or XMind source to the TikZ subset.",
        needs_document: false,
        read_only: true,
        params: &[
            ParamSpec {
                name: "source",
                required: true,
                kind: ParamKind::Text,
                doc: "diagram source text",
            },
            ParamSpec {
                name: "dialect",
                required: false,
                kind: ParamKind::Choice(DIALECTS),
                doc: "diagram dialect (default mermaid)",
            },
            ParamSpec {
                name: "template",
                required: false,
                kind: ParamKind::Text,
                doc: "template YAML for diagram metrics (default built-in Plex)",
            },
        ],
    },
];

/// Find one command by id.
pub fn find(id: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|command| command.id == id)
}

/// Validate `params` against a command's declared parameters.
pub fn validate_params(spec: &CommandSpec, params: &Value) -> Result<()> {
    let empty = serde_json::Map::new();
    let map = match params {
        Value::Null => &empty,
        Value::Object(map) => map,
        _ => {
            return Err(AutomationError::BadRequest(format!(
                "`params` for `{}` must be a JSON object",
                spec.id
            )));
        }
    };
    if let Some(key) = map
        .keys()
        .find(|key| !spec.params.iter().any(|param| param.name == key.as_str()))
    {
        return Err(AutomationError::BadRequest(format!(
            "unknown parameter `{key}` for `{}` (see command_list)",
            spec.id
        )));
    }
    for param in spec.params {
        match map.get(param.name) {
            None | Some(Value::Null) => {
                if param.required {
                    return Err(AutomationError::BadRequest(format!(
                        "`{}` needs `{}`: {}",
                        spec.id, param.name, param.doc
                    )));
                }
            }
            Some(value) => {
                let Some(text) = value.as_str() else {
                    return Err(AutomationError::BadRequest(format!(
                        "`{}` parameter `{}` must be a string",
                        spec.id, param.name
                    )));
                };
                if let ParamKind::Choice(choices) = param.kind {
                    if !choices.contains(&text) {
                        return Err(AutomationError::BadRequest(format!(
                            "`{}` parameter `{}` must be one of {} (got `{text}`)",
                            spec.id,
                            param.name,
                            choices.join(", ")
                        )));
                    }
                }
            }
        }
    }
    Ok(())
}

/// The registry as JSON entries. When `open` is false and `enabled` is Some,
/// commands that need a document are reported disabled with a reason.
pub fn list_entries(open: Option<bool>) -> Vec<Value> {
    COMMANDS
        .iter()
        .map(|command| {
            let enabled = match open {
                Some(true) => true,
                Some(false) => !command.needs_document,
                None => true,
            };
            let params = command
                .params
                .iter()
                .map(|param| {
                    let name = if param.required {
                        param.name.to_string()
                    } else {
                        format!("{}?", param.name)
                    };
                    format!("{name} {} — {}", param.kind.type_name(), param.doc)
                })
                .collect::<Vec<_>>()
                .join("; ");
            let param_specs: Vec<Value> = command
                .params
                .iter()
                .map(|param| {
                    let mut entry = json!({
                        "name": param.name,
                        "required": param.required,
                        "type": param.kind.type_name(),
                        "doc": param.doc,
                    });
                    if let ParamKind::Choice(choices) = param.kind {
                        entry["choices"] = json!(choices);
                    }
                    entry
                })
                .collect();
            let mut entry = json!({
                "id": command.id,
                "label": command.label,
                "summary": command.summary,
                "params": params,
                "paramSpecs": param_specs,
                "needsDocument": command.needs_document,
                "readOnly": command.read_only,
            });
            if open.is_some() {
                entry["enabled"] = json!(enabled);
                entry["disabledReason"] = if enabled {
                    Value::Null
                } else {
                    json!("no document is open: call doc.open first")
                };
            }
            entry
        })
        .collect()
}

/// Whether a registry entry matches a lower-case filter needle.
pub fn entry_matches(entry: &Value, needle: &str) -> bool {
    let field = |key: &str| {
        entry
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase()
    };
    field("id").contains(needle)
        || field("label").contains(needle)
        || field("summary").contains(needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_ids_are_unique_and_documented() {
        let mut ids: Vec<&str> = COMMANDS.iter().map(|command| command.id).collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(before, ids.len(), "duplicate command id");
        for command in COMMANDS {
            assert!(!command.summary.is_empty(), "{} has no summary", command.id);
            for param in command.params {
                assert!(!param.doc.is_empty(), "{} param {}", command.id, param.name);
            }
        }
    }

    #[test]
    fn params_must_be_an_object_with_known_keys_and_valid_choices() {
        let render = find("doc.render").unwrap();
        assert!(validate_params(render, &json!(null)).is_ok());
        assert!(validate_params(render, &json!({})).is_ok());
        assert!(validate_params(render, &json!({"format": "svg"})).is_ok());
        let error = validate_params(render, &json!({"format": "docx"})).unwrap_err();
        assert!(
            error.to_string().contains("html, svg, json, pdf"),
            "{error}"
        );
        let error = validate_params(render, &json!({"fromat": "svg"})).unwrap_err();
        assert!(
            error.to_string().contains("unknown parameter `fromat`"),
            "{error}"
        );
        let error = validate_params(render, &json!(["svg"])).unwrap_err();
        assert!(error.to_string().contains("JSON object"), "{error}");
        let error = validate_params(render, &json!({"format": 1})).unwrap_err();
        assert!(error.to_string().contains("must be a string"), "{error}");

        let diagram = find("diagram.tikz").unwrap();
        let error = validate_params(diagram, &json!({})).unwrap_err();
        assert!(error.to_string().contains("needs `source`"), "{error}");
        assert!(validate_params(diagram, &json!({"source": "flowchart LR\nA-->B"})).is_ok());
        assert!(validate_params(diagram, &json!({"source": "x"})).is_ok());
    }

    #[test]
    fn list_entries_reports_enabled_state_only_when_a_session_state_is_given() {
        let all = list_entries(None);
        assert!(all.iter().all(|entry| entry.get("enabled").is_none()));
        let closed = list_entries(Some(false));
        let render = closed
            .iter()
            .find(|entry| entry["id"] == "doc.render")
            .unwrap();
        assert_eq!(render["enabled"], false);
        assert!(render["disabledReason"]
            .as_str()
            .unwrap()
            .contains("doc.open"));
        let diagram = closed
            .iter()
            .find(|entry| entry["id"] == "diagram.tikz")
            .unwrap();
        assert_eq!(diagram["enabled"], true);
        let opened = list_entries(Some(true));
        assert!(opened.iter().all(|entry| entry["enabled"] == true));
    }
}
