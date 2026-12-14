//! Automation surface: the command registry, `run`, `batch`, `serve` (stdio)
//! and `mcp` (stdio), exercised through the real binary.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_soma");

fn temp_dir(name: &str) -> PathBuf {
    let path =
        std::env::temp_dir().join(format!("soma-automation-{}-{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("create fixture directory");
    path
}

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let output = Command::new(BIN).args(args).output().expect("run soma");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn run_with_stdin(args: &[&str], input: &str) -> (Option<i32>, String, String) {
    let mut child = Command::new(BIN)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn soma");
    child
        .stdin
        .take()
        .expect("stdin pipe")
        .write_all(input.as_bytes())
        .expect("write stdin");
    let output = child.wait_with_output().expect("run soma");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn json_lines(text: &str) -> Vec<Value> {
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|error| panic!("{error}: {line}")))
        .collect()
}

#[test]
fn commands_lists_the_registry_and_filters() {
    let (code, stdout, stderr) = run(&["commands", "--json"]);
    assert_eq!(code, Some(0), "stderr: {stderr}");
    let entries: Vec<Value> = serde_json::from_str(&stdout).expect("commands JSON");
    let ids: Vec<&str> = entries
        .iter()
        .map(|entry| entry["id"].as_str().unwrap())
        .collect();
    assert!(ids.contains(&"doc.render"), "{ids:?}");
    assert!(ids.contains(&"doc.check"), "{ids:?}");
    assert!(ids.contains(&"diagram.tikz"), "{ids:?}");
    let render = entries
        .iter()
        .find(|entry| entry["id"] == "doc.render")
        .unwrap();
    assert_eq!(render["needsDocument"], true);
    assert!(render["params"].as_str().unwrap().contains("format?"));
    assert!(render["paramSpecs"].is_array());

    let (code, stdout, stderr) = run(&["commands", "--json", "--filter", "diagram"]);
    assert_eq!(code, Some(0), "stderr: {stderr}");
    let filtered: Vec<Value> = serde_json::from_str(&stdout).unwrap();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0]["id"], "diagram.tikz");

    let (code, stdout, stderr) = run(&["commands", "--filter", "diagram"]);
    assert_eq!(code, Some(0), "stderr: {stderr}");
    assert!(stdout.contains("diagram.tikz"), "{stdout}");
}

#[test]
fn usage_errors_exit_with_code_two_and_runtime_errors_exit_one() {
    for args in [
        vec!["nope"],
        vec!["render", "--fromat", "html"],
        vec!["render"],
        vec![
            "run",
            "--input",
            "x.md",
            "--cmd",
            "doc.check",
            "--params",
            "{bad",
        ],
        vec!["run", "--input", "x.md"],
        vec!["batch", "--in", "a"],
        vec!["commands", "--nope"],
        vec!["mcp", "--nope"],
    ] {
        let (code, _stdout, stderr) = run(&args);
        assert_eq!(code, Some(2), "{args:?} should be a usage error: {stderr}");
    }
    let (code, _stdout, stderr) = run(&["render", "--input", "/nonexistent/nope.md"]);
    assert_eq!(code, Some(1), "{stderr}");
    let (code, _stdout, _stderr) = run(&[
        "render",
        "--input",
        "/nonexistent/nope.md",
        "--format",
        "docx",
    ]);
    assert_eq!(code, Some(2), "an unknown format is a usage error");
}

#[test]
fn run_executes_commands_and_writes_the_rendered_output() {
    let dir = temp_dir("run");
    let input = dir.join("doc.md");
    std::fs::write(&input, "# 标题\n\n一段正文。\n").unwrap();
    let output = dir.join("doc.html");
    let input_text = input.to_string_lossy().into_owned();
    let output_text = output.to_string_lossy().into_owned();
    let (code, stdout, stderr) = run(&[
        "run",
        "--input",
        &input_text,
        "--cmd",
        "doc.check",
        "--cmd",
        "doc.render",
        "--params",
        r#"{"format":"svg"}"#,
        "--cmd",
        "doc.outline",
        "--out",
        &output_text,
    ]);
    assert_eq!(code, Some(0), "stderr: {stderr}");
    let lines = json_lines(&stdout);
    assert_eq!(lines.len(), 3, "{stdout}");
    assert_eq!(lines[0]["command"], "doc.check");
    assert_eq!(lines[0]["result"]["pages"], 1);
    assert_eq!(lines[0]["result"]["blocks"], 2);
    assert_eq!(lines[1]["command"], "doc.render");
    assert_eq!(lines[1]["result"]["format"], "svg");
    assert!(lines[1]["result"]["content"]
        .as_str()
        .unwrap()
        .contains("<svg"));
    assert_eq!(lines[2]["result"]["headings"][0]["level"], 1);
    assert_eq!(lines[2]["result"]["headings"][0]["text"], "标题");
    let written = std::fs::read_to_string(&output).unwrap();
    assert!(written.contains("<!DOCTYPE html>"), "{written}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_supports_pages_text_extract_and_diagram_tikz() {
    let dir = temp_dir("run-more");
    let input = dir.join("doc.md");
    std::fs::write(&input, "## 小节\n\n正文 abc。\n").unwrap();
    let input_text = input.to_string_lossy().into_owned();
    let (code, stdout, stderr) = run(&[
        "run",
        "--input",
        &input_text,
        "--cmd",
        "doc.pages",
        "--cmd",
        "text.extract",
        "--cmd",
        "diagram.tikz",
        "--params",
        r#"{"source":"flowchart LR\nA-->B"}"#,
    ]);
    assert_eq!(code, Some(0), "stderr: {stderr}");
    let lines = json_lines(&stdout);
    assert!(lines[0]["result"]["pages"].is_array(), "{stdout}");
    assert!(lines[1]["result"]["text"].as_str().unwrap().contains("abc"));
    assert!(lines[2]["result"]["tikz"]
        .as_str()
        .unwrap()
        .contains("tikzpicture"));
    // A bad parameter is a runtime error naming the key.
    let (code, _stdout, stderr) = run(&[
        "run",
        "--input",
        &input_text,
        "--cmd",
        "doc.render",
        "--params",
        r#"{"bogus":1}"#,
    ]);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("unknown parameter `bogus`"), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_reads_stdin_when_from_is_given() {
    let (code, stdout, stderr) = run_with_stdin(
        &["run", "--input", "-", "--from", "md", "--cmd", "doc.check"],
        "# 标题\n\n正文。\n",
    );
    assert_eq!(code, Some(0), "stderr: {stderr}");
    let lines = json_lines(&stdout);
    assert_eq!(lines[0]["result"]["pages"], 1);
}

#[test]
fn batch_renders_every_file_and_refuses_the_input_folder() {
    let dir = temp_dir("batch");
    let input = dir.join("in");
    let output = dir.join("out");
    std::fs::create_dir_all(&input).unwrap();
    std::fs::write(input.join("a.md"), "# 甲\n\n一。\n").unwrap();
    std::fs::write(input.join("b.md"), "# 乙\n\n二。\n").unwrap();
    let input_text = input.to_string_lossy().into_owned();
    let output_text = output.to_string_lossy().into_owned();
    let (code, stdout, stderr) = run(&["batch", "--in", &input_text, "--out", &output_text]);
    assert_eq!(code, Some(0), "stderr: {stderr}");
    assert!(stdout.contains("2 succeeded, 0 failed"), "{stdout}");
    assert!(output.join("a.html").is_file());
    assert!(output.join("b.html").is_file());
    // `--out` == `--in` is refused.
    let (code, _stdout, stderr) = run(&["batch", "--in", &input_text, "--out", &input_text]);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("replace the originals"), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn serve_stdio_keeps_a_session_and_answers_json_lines() {
    let dir = temp_dir("serve");
    let open_inline = serde_json::json!({
        "id": 3,
        "method": "doc.open",
        "params": {"source": "# 内联\n\n正文。", "from": "md"}
    })
    .to_string();
    let batch = serde_json::json!({
        "id": 7,
        "method": "batch",
        "params": {"steps": [
            {"method": "doc.open", "params": {"source": "一段。", "from": "md"}},
            {"command": "doc.check"},
            {"command": "doc.render", "params": {"format": "pdfx"}}
        ]}
    })
    .to_string();
    let requests = [
        r#"{"id":1,"method":"methods"}"#.to_string(),
        r#"{"id":2,"method":"engine.commands","params":{"filter":"doc."}}"#.to_string(),
        open_inline,
        r#"{"id":4,"method":"doc.inspect"}"#.to_string(),
        r#"{"id":5,"method":"engine.execute","params":{"command":"doc.render","params":{"format":"html"}}}"#.to_string(),
        r#"{"id":6,"method":"doc.save","params":{"path":"out.html"}}"#.to_string(),
        batch,
        r#"{"id":8,"method":"doc.open","params":{"path":"doc.md"}}"#.to_string(),
        r#"{"id":9,"method":"nope"}"#.to_string(),
    ];
    let input = format!("{}\n", requests.join("\n"));
    let (code, stdout, stderr) = run_with_stdin(&["serve"], &input);
    assert_eq!(code, Some(0), "stderr: {stderr}");
    let replies = json_lines(&stdout);
    assert_eq!(replies.len(), 9, "{stdout}");
    assert!(replies[0]["result"]
        .as_array()
        .unwrap()
        .contains(&Value::from("doc.render")));
    assert!(replies[1]["result"].as_array().unwrap().len() >= 3);
    assert_eq!(replies[2]["result"]["open"], true);
    assert_eq!(replies[2]["result"]["document"]["pages"], 1);
    assert_eq!(replies[3]["result"]["source"]["kind"], "inline");
    assert_eq!(replies[4]["result"]["format"], "html");
    assert!(replies[4]["result"]["content"]
        .as_str()
        .unwrap()
        .contains("<!DOCTYPE html>"));
    // No write root was granted: doc.save fails closed.
    assert_eq!(replies[5]["ok"], false);
    assert!(
        replies[5]["error"]
            .as_str()
            .unwrap()
            .contains("write authority"),
        "{replies:?}"
    );
    // The batch stops at the failing third step.
    assert_eq!(replies[6]["result"]["completed"], 2);
    assert_eq!(replies[6]["result"]["failed"], 1);
    // No read root was granted either.
    assert_eq!(replies[7]["ok"], false);
    assert!(
        replies[7]["error"]
            .as_str()
            .unwrap()
            .contains("read authority"),
        "{replies:?}"
    );
    assert_eq!(replies[8]["ok"], false);
    assert!(replies[8]["error"]
        .as_str()
        .unwrap()
        .contains("unknown method"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn serve_scopes_file_reads_and_writes_to_the_granted_roots() {
    let dir = temp_dir("serve-roots");
    let doc = dir.join("doc.md");
    std::fs::write(&doc, "# 标题\n\n正文。\n").unwrap();
    let dir_text = dir.to_string_lossy().into_owned();
    let requests = [
        r#"{"id":1,"method":"doc.open","params":{"path":"doc.md"}}"#.to_string(),
        r#"{"id":2,"method":"doc.save","params":{"path":"out.svg"}}"#.to_string(),
        format!(
            r#"{{"id":3,"method":"doc.save","params":{{"path":"{}"}}}}"#,
            dir.join("abs.html").display()
        ),
        r#"{"id":4,"method":"doc.open","params":{"path":"../escape.md"}}"#.to_string(),
        r#"{"id":5,"method":"doc.open","params":{"path":"/etc/passwd"}}"#.to_string(),
        r#"{"id":6,"method":"doc.render","params":{"format":"html","out":"sub/x.html"}}"#
            .to_string(),
    ];
    let input = format!("{}\n", requests.join("\n"));
    let (code, stdout, stderr) = run_with_stdin(
        &[
            "serve",
            "--automation-read-root",
            &dir_text,
            "--automation-write-root",
            &dir_text,
        ],
        &input,
    );
    assert_eq!(code, Some(0), "stderr: {stderr}");
    let replies = json_lines(&stdout);
    assert_eq!(replies[0]["result"]["source"]["kind"], "file", "{stdout}");
    assert_eq!(replies[1]["result"]["path"], "out.svg");
    assert!(replies[1]["result"]["format"] == "svg", "{stdout}");
    assert!(dir.join("out.svg").is_file());
    assert_eq!(
        replies[2]["result"]["path"].as_str().unwrap(),
        dir.join("abs.html").to_string_lossy()
    );
    assert!(dir.join("abs.html").is_file());
    assert_eq!(replies[3]["ok"], false);
    assert!(
        replies[3]["error"]
            .as_str()
            .unwrap()
            .contains("parent traversal"),
        "{stdout}"
    );
    assert_eq!(replies[4]["ok"], false);
    assert!(
        replies[4]["error"]
            .as_str()
            .unwrap()
            .contains("absolute paths"),
        "{stdout}"
    );
    // The parent directory of a write must already exist.
    assert_eq!(replies[5]["ok"], false);
    assert!(!dir.join("sub").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A minimal MCP stdio client: requests are sent one at a time so session
/// state from one call is visible to the next (the server handles concurrent
/// requests as they arrive, without ordering guarantees).
struct McpClient {
    child: std::process::Child,
    stdin: std::process::ChildStdin,
    stdout: BufReader<std::process::ChildStdout>,
}

impl McpClient {
    fn start(args: &[&str]) -> Self {
        let mut child = Command::new(BIN)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn soma mcp");
        let stdin = child.stdin.take().expect("stdin pipe");
        let stdout = BufReader::new(child.stdout.take().expect("stdout pipe"));
        Self {
            child,
            stdin,
            stdout,
        }
    }

    fn send_raw(&mut self, text: &str) {
        writeln!(self.stdin, "{text}").expect("write request");
        self.stdin.flush().expect("flush request");
    }

    fn next_message(&mut self) -> Value {
        let mut line = String::new();
        let read = self.stdout.read_line(&mut line).expect("read reply");
        assert!(read > 0, "server closed before replying");
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("{error}: {line}"))
    }

    fn request(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.send_raw(
            &serde_json::json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
                .to_string(),
        );
        loop {
            let message = self.next_message();
            if message.get("id").and_then(Value::as_u64) == Some(id) {
                return message;
            }
        }
    }

    fn handshake(&mut self) {
        let initialized = self.request(
            1,
            "initialize",
            serde_json::json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "soma-test", "version": "1"}
            }),
        );
        assert!(
            initialized["result"]["capabilities"]["tools"].is_object(),
            "{initialized}"
        );
        self.send_raw(
            &serde_json::json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
                .to_string(),
        );
    }

    fn call(&mut self, id: u64, name: &str, arguments: Value) -> Value {
        self.request(
            id,
            "tools/call",
            serde_json::json!({"name": name, "arguments": arguments}),
        )
    }

    fn finish(mut self) -> (Option<i32>, String) {
        drop(self.stdin);
        let mut stderr = String::new();
        if let Some(mut pipe) = self.child.stderr.take() {
            use std::io::Read as _;
            let _ = pipe.read_to_string(&mut stderr);
        }
        let status = self.child.wait().expect("wait for soma mcp");
        (status.code(), stderr)
    }
}

fn tool_text(reply: &Value) -> &str {
    reply["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("no text in {reply}"))
}

#[test]
fn mcp_stdio_lists_tools_and_runs_commands_through_a_scoped_workspace() {
    let dir = temp_dir("mcp");
    let doc = dir.join("doc.md");
    std::fs::write(&doc, "# 标题\n\n正文。\n").unwrap();
    let dir_text = dir.to_string_lossy().into_owned();
    let mut client = McpClient::start(&[
        "mcp",
        "--automation-read-root",
        &dir_text,
        "--automation-write-root",
        &dir_text,
    ]);
    client.handshake();

    let tools = client.request(2, "tools/list", serde_json::json!({}));
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    for expected in [
        "command_list",
        "command_run",
        "command_batch",
        "doc_open",
        "doc_inspect",
        "doc_render",
        "doc_save",
        "doc_close",
    ] {
        assert!(names.contains(&expected), "missing {expected}: {names:?}");
    }
    for tool in tools["result"]["tools"].as_array().unwrap() {
        assert!(tool["title"].is_string(), "{tool}");
        assert_eq!(tool["inputSchema"]["additionalProperties"], false, "{tool}");
    }

    let closed_list = client.call(3, "command_list", serde_json::json!({"filter": "doc."}));
    let closed: Vec<Value> = serde_json::from_str(tool_text(&closed_list)).unwrap();
    assert!(!closed.is_empty());
    assert!(closed
        .iter()
        .all(|entry| entry["id"].as_str().unwrap().starts_with("doc.")));
    assert!(
        closed.iter().all(|entry| entry["enabled"] == false),
        "without a document, doc.* commands are disabled: {closed:?}"
    );

    let opened = client.call(4, "doc_open", serde_json::json!({"path": "doc.md"}));
    assert!(tool_text(&opened).contains("\"pages\":1"), "{opened}");
    assert!(tool_text(&opened).contains("\"kind\":\"file\""), "{opened}");

    let enabled = client.call(5, "command_list", serde_json::json!({"enabled_only": true}));
    let enabled_entries: Vec<Value> = serde_json::from_str(tool_text(&enabled)).unwrap();
    assert!(enabled_entries
        .iter()
        .any(|entry| entry["id"] == "doc.render"));
    assert!(enabled_entries.iter().all(|entry| entry["enabled"] == true));

    let rendered = client.call(6, "doc_render", serde_json::json!({"format": "svg"}));
    assert!(tool_text(&rendered).contains("<svg"), "{rendered}");

    let inspected = client.call(7, "doc_inspect", serde_json::json!({}));
    let inspect_text = tool_text(&inspected);
    assert!(inspect_text.contains("\"open\":true"), "{inspect_text}");
    assert!(inspect_text.contains("\"format\":\"md\""), "{inspect_text}");

    // Saving a PDF without a font is a clear tool error, not a crash.
    let saved = client.call(8, "doc_save", serde_json::json!({"path": "out.pdf"}));
    assert_eq!(saved["result"]["isError"], true, "{saved}");
    assert!(
        tool_text(&saved).contains("--format pdf needs --font"),
        "{saved}"
    );

    // Saving HTML writes beneath the write root and reports bytes only.
    let written = client.call(9, "doc_save", serde_json::json!({"path": "out.html"}));
    let written_text = tool_text(&written);
    assert!(
        written_text.contains("\"format\":\"html\""),
        "{written_text}"
    );
    assert!(
        written_text.contains("\"path\":\"out.html\""),
        "{written_text}"
    );
    assert!(dir.join("out.html").is_file());

    let extracted = client.call(
        10,
        "command_run",
        serde_json::json!({"id": "text.extract", "params": {}}),
    );
    assert!(tool_text(&extracted).contains("正文"), "{extracted}");

    let batched = client.call(
        11,
        "command_batch",
        serde_json::json!({"steps": [
            {"id": "doc.check"},
            {"id": "doc.render", "params": {"format": "nope"}},
            {"id": "doc.pages"}
        ]}),
    );
    let batch_text = tool_text(&batched);
    assert!(batch_text.contains("\"completed\":1"), "{batch_text}");
    assert!(batch_text.contains("\"failed\":1"), "{batch_text}");

    // Unknown tool arguments are JSON-RPC -32602 before execution.
    let unknown = client.call(12, "command_list", serde_json::json!({"bogus": 1}));
    assert_eq!(unknown["error"]["code"], -32602, "{unknown}");
    assert!(unknown["error"]["message"]
        .as_str()
        .unwrap()
        .contains("unknown argument `bogus`"));

    // Unknown top-level arguments are JSON-RPC -32602 for any tool.
    let bad_open = client.call(
        13,
        "doc_open",
        serde_json::json!({"source": "x", "from": "md", "bogus": 1}),
    );
    assert_eq!(bad_open["error"]["code"], -32602, "{bad_open}");
    // Unknown command parameters are a tool error naming the key before execution.
    let bad_params = client.call(
        19,
        "command_run",
        serde_json::json!({"id": "diagram.tikz", "params": {"source": "x", "bogus": 1}}),
    );
    assert_eq!(bad_params["result"]["isError"], true, "{bad_params}");
    assert!(
        tool_text(&bad_params).contains("unknown parameter `bogus`"),
        "{bad_params}"
    );

    // A path that escapes the read root is refused.
    let escaping = client.call(14, "doc_open", serde_json::json!({"path": "../escape.md"}));
    assert_eq!(escaping["result"]["isError"], true, "{escaping}");
    assert!(
        tool_text(&escaping).contains("parent traversal"),
        "{escaping}"
    );

    // Live resources serve the same JSON as the tools.
    let commands = client.request(
        15,
        "resources/read",
        serde_json::json!({"uri": "soma://commands"}),
    );
    assert!(
        commands["result"]["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains("doc.render"),
        "{commands}"
    );
    let document = client.request(
        16,
        "resources/read",
        serde_json::json!({"uri": "soma://document"}),
    );
    assert!(
        document["result"]["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains("\"open\":true"),
        "{document}"
    );
    let missing = client.request(
        17,
        "resources/read",
        serde_json::json!({"uri": "soma://nope"}),
    );
    assert!(missing["error"].is_object(), "{missing}");

    let closed = client.call(18, "doc_close", serde_json::json!({}));
    assert!(tool_text(&closed).contains("\"closed\":true"), "{closed}");

    let (code, stderr) = client.finish();
    assert_eq!(code, Some(0), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_stdio_survives_malformed_json_lines() {
    let mut client = McpClient::start(&["mcp"]);
    client.handshake();
    client.send_raw("not json");
    let error = client.next_message();
    assert_eq!(error["error"]["code"], -32700, "{error}");
    assert!(error["id"].is_null(), "{error}");
    let inspected = client.call(2, "doc_inspect", serde_json::json!({}));
    assert!(
        tool_text(&inspected).contains("\"open\":false"),
        "{inspected}"
    );
    let (code, stderr) = client.finish();
    assert_eq!(code, Some(0), "stderr: {stderr}");
}
