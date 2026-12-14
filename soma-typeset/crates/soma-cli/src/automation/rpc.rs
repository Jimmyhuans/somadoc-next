//! Headless JSON-lines control server: the envelope
//! (`{"id","method","params"}` → `{"id","ok","result"|"error"}`) over one
//! [`Headless`] session, so scripts and agents can keep one typesetting session
//! open without MCP or a UI. `soma serve` runs it on stdio or a loopback TCP
//! port.
//!
//! Methods (snake_case params):
//! - `engine.commands {filter?, enabled_only?}` / `engine.execute {command, params?}`
//! - `doc.open {path|source, from?, template|template_path, engine|engine_path,
//!   metrics?, hyphenation?, font*?}` / `doc.inspect {}` / `doc.render {format?, out?}`
//!   / `doc.save {path, format?}` / `doc.close {}`
//! - `session.list {}`, `batch {steps, stop_on_error?}`, `methods {}`
//!
//! A batch step is `{command, params?}` (a registry command) or
//! `{method, params?}` (any method except `batch`). Earlier successful steps
//! stay applied; there is no rollback.

use std::io::Write;
use std::sync::{Mutex, PoisonError};

use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::automation::budgets::{write_reply, BatchReplyBudget};
use crate::automation::commands;
use crate::automation::headless::Headless;
use crate::automation::params::{ListParams, OpenParams, RenderParams, SaveParams};
use crate::automation::security::{read_bounded_line, LineRead, MAX_REQUEST_BYTES};
use crate::automation::{bad, AutomationError, Result};

/// Method names served by [`Headless::handle_rpc`].
pub const METHODS: &[&str] = &[
    "engine.commands",
    "engine.execute",
    "session.list",
    "doc.open",
    "doc.inspect",
    "doc.render",
    "doc.save",
    "doc.close",
    "batch",
    "methods",
];

/// Deserialize request parameters strictly (`deny_unknown_fields` on every
/// params struct turns a typo into an error naming the field).
pub(crate) fn from_params<T: DeserializeOwned>(params: &Value) -> Result<T> {
    serde_json::from_value(params.clone()).map_err(|error| bad(error.to_string()))
}

fn reject_extra(params: &Value, method: &str, allowed: &[&str]) -> Result<()> {
    let Some(object) = params.as_object() else {
        if params.is_null() {
            return Ok(());
        }
        return Err(bad(format!("{method} params must be a JSON object")));
    };
    if let Some(key) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(bad(format!("unknown parameter `{key}` for {method}")));
    }
    Ok(())
}

impl Headless {
    /// Dispatch one JSON-lines request. Unknown methods and bad params are
    /// errors, never panics.
    pub fn handle_rpc(&mut self, method: &str, params: Value) -> Result<Value> {
        let params = if params.is_null() { json!({}) } else { params };
        match method {
            "engine.execute" => {
                reject_extra(&params, method, &["command", "params"])?;
                let id = params
                    .get("command")
                    .and_then(Value::as_str)
                    .ok_or_else(|| bad("engine.execute needs `command`"))?;
                let command_params = params.get("params").cloned().unwrap_or(Value::Null);
                self.command_run(id, command_params)
            }
            "engine.commands" => {
                reject_extra(&params, method, &["filter", "enabled_only"])?;
                let p: ListParams = from_params(&params)?;
                let all = self.command_list();
                Ok(match p.filter.map(|filter| filter.to_lowercase()) {
                    None => Value::Array(all),
                    Some(needle) => Value::Array(
                        all.into_iter()
                            .filter(|entry| commands::entry_matches(entry, &needle))
                            .collect(),
                    ),
                })
            }
            "doc.open" => self.open(from_params::<OpenParams>(&params)?),
            "doc.inspect" => {
                reject_extra(&params, method, &[])?;
                self.inspect()
            }
            "doc.render" => {
                let p: RenderParams = from_params(&params)?;
                self.render(p.format.as_deref(), p.out.as_deref())
            }
            "doc.save" => {
                let p: SaveParams = from_params(&params)?;
                self.save(&p.path, p.format.as_deref())
            }
            "doc.close" => {
                reject_extra(&params, method, &[])?;
                self.close()
            }
            "session.list" => {
                reject_extra(&params, method, &[])?;
                self.session_list()
            }
            "batch" => {
                reject_extra(&params, method, &["steps", "stop_on_error"])?;
                self.batch(&params, BatchReplyBudget::default())
            }
            "methods" => {
                reject_extra(&params, method, &[])?;
                Ok(json!(METHODS))
            }
            other => Err(bad(format!("unknown method `{other}` (try `methods`)"))),
        }
    }
}

/// Answer one request line. Malformed JSON gets an error reply with `id: null`.
/// A panic in a command answers that request with an error instead of taking
/// down the connection; the session holds no partial edit state, so it stays
/// usable.
pub fn respond(headless: &Mutex<Headless>, line: &str) -> Value {
    let request: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(error) => {
            return json!({"id": null, "ok": false, "error": format!("bad JSON: {error}")})
        }
    };
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let Some(method) = request.get("method").and_then(Value::as_str) else {
        return json!({"id": id, "ok": false, "error": "missing `method`"});
    };
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        headless
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .handle_rpc(method, params)
    }))
    .unwrap_or_else(|_| {
        Err(AutomationError::Other(format!(
            "internal error: `{method}` panicked"
        )))
    });
    match result {
        Ok(value) => json!({"id": id, "ok": true, "result": value}),
        Err(error) => json!({"id": id, "ok": false, "error": error.to_string()}),
    }
}

/// Serve JSON lines from `r` to `w` until EOF. Blank lines are ignored. An
/// over-long or non-UTF-8 line gets an error reply and is skipped; the session
/// keeps serving.
pub fn serve_lines(
    headless: &Mutex<Headless>,
    mut reader: impl std::io::BufRead,
    mut writer: impl Write,
) -> std::io::Result<()> {
    let mut line = Vec::new();
    loop {
        let reply = match read_bounded_line(&mut reader, &mut line) {
            Ok(LineRead::Eof) => return Ok(()),
            Ok(LineRead::TooLong) => {
                json!({"id": null, "ok": false, "error": format!("request exceeds {MAX_REQUEST_BYTES} bytes")})
            }
            Ok(LineRead::Line) => {
                if line.iter().all(|byte| byte.is_ascii_whitespace()) {
                    continue;
                }
                match std::str::from_utf8(&line) {
                    Ok(text) => respond(headless, text),
                    Err(_) => {
                        json!({"id": null, "ok": false, "error": "request is not valid UTF-8"})
                    }
                }
            }
            Err(error) => return Err(error),
        };
        write_reply(&mut writer, &reply)?;
        writer.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stdio_round_trip_handles_commands_open_render_and_errors() {
        let headless = Mutex::new(Headless::new());
        let input = concat!(
            "{\"id\":1,\"method\":\"methods\"}\n",
            "{\"id\":2,\"method\":\"engine.commands\",\"params\":{\"filter\":\"render\"}}\n",
            "{\"id\":3,\"method\":\"doc.open\",\"params\":{\"source\":\"# 标题\\n\\n正文。\",\"from\":\"md\"}}\n",
            "{\"id\":4,\"method\":\"engine.execute\",\"params\":{\"command\":\"doc.check\"}}\n",
            "{\"id\":5,\"method\":\"engine.execute\",\"params\":{\"command\":\"doc.render\",\"params\":{\"format\":\"svg\"}}}\n",
            "{\"id\":6,\"method\":\"nope\"}\n",
            "not json\n",
            "{\"id\":7,\"method\":\"doc.close\"}\n",
        );
        let mut output = Vec::new();
        serve_lines(&headless, input.as_bytes(), &mut output).unwrap();
        let replies: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(replies.len(), 8, "{replies:#?}");
        assert_eq!(replies[0]["result"], json!(METHODS));
        let listed = replies[1]["result"].as_array().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0]["id"], "doc.render");
        assert_eq!(replies[2]["result"]["open"], true);
        assert_eq!(replies[2]["result"]["document"]["pages"], 1);
        assert_eq!(replies[3]["result"]["pages"], 1);
        assert_eq!(replies[4]["result"]["format"], "svg");
        assert!(replies[4]["result"]["content"]
            .as_str()
            .unwrap()
            .contains("<svg"));
        assert_eq!(replies[5]["ok"], false);
        assert!(replies[5]["error"]
            .as_str()
            .unwrap()
            .contains("unknown method"));
        assert_eq!(replies[6]["id"], Value::Null);
        assert!(replies[6]["error"].as_str().unwrap().contains("bad JSON"));
        assert_eq!(replies[7]["result"]["closed"], true);
    }

    #[test]
    fn batch_stops_at_the_first_error_and_keeps_earlier_results() {
        let headless = Mutex::new(Headless::new());
        let request = json!({
            "id": 1,
            "method": "batch",
            "params": {
                "steps": [
                    {"method": "doc.open", "params": {"source": "一段。", "from": "md"}},
                    {"command": "doc.check"},
                    {"command": "doc.render", "params": {"format": "docx"}},
                    {"command": "doc.render"},
                ]
            }
        });
        let reply = respond(&headless, &request.to_string());
        assert_eq!(reply["ok"], true, "{reply}");
        let result = &reply["result"];
        assert_eq!(result["completed"], 2);
        assert_eq!(result["failed"], 1);
        assert_eq!(result["results"].as_array().unwrap().len(), 3);
        assert_eq!(result["results"][2]["ok"], false);
    }

    #[test]
    fn strict_params_reject_unknown_keys() {
        let headless = Mutex::new(Headless::new());
        let reply = respond(
            &headless,
            r#"{"id":1,"method":"doc.inspect","params":{"extra":true}}"#,
        );
        assert_eq!(reply["ok"], false);
        assert!(reply["error"]
            .as_str()
            .unwrap()
            .contains("unknown parameter `extra`"));
        let reply = respond(
            &headless,
            r#"{"id":2,"method":"doc.open","params":{"source":"x","from":"md","bogus":1}}"#,
        );
        assert_eq!(reply["ok"], false);
        assert!(reply["error"].as_str().unwrap().contains("bogus"));
    }
}
