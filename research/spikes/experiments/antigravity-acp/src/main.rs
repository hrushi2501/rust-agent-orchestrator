use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const PREFERRED_MODELS: &[&str] = &[
    "gemini-helium-low",
    "gemini-4-hydrogen-low",
    "gemini-helium-medium",
    "gemini-4-hydrogen-medium",
];

struct AcpClient {
    child: Child,
    stdin: ChildStdin,
    rx: mpsc::Receiver<String>,
    next_id: u64,
    streamed_text: String,
    streamed_thoughts: String,
    update_counts: std::collections::BTreeMap<String, usize>,
    permission_events: Vec<String>,
}

impl AcpClient {
    fn spawn(workspace: &PathBuf) -> Result<Self, String> {
        let mut cmd = Command::new("agy");
        cmd.args([
            "acp",
            "--stdio",
            "--sandbox",
            "--disable-telemetry",
            "--process-per-session",
        ])
        .current_dir(workspace)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // Ensure we never accidentally fall back to separately billed API / Vertex paths.
        .env_remove("GEMINI_API_KEY")
        .env_remove("GOOGLE_API_KEY")
        .env_remove("AGY_ADC_AUTH")
        .env_remove("GOOGLE_APPLICATION_CREDENTIALS")
        .env_remove("GOOGLE_CLOUD_PROJECT")
        .env_remove("GOOGLE_CLOUD_LOCATION")
        .env("AGY_CLI_DISABLE_AUTO_UPDATE", "true");

        let mut child = cmd.spawn().map_err(|e| format!("failed to spawn agy acp: {e}"))?;
        let stdin = child.stdin.take().ok_or("missing child stdin")?;
        let stdout = child.stdout.take().ok_or("missing child stdout")?;
        let stderr = child.stderr.take().ok_or("missing child stderr")?;

        let (tx, rx) = mpsc::channel::<String>();
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                match line {
                    Ok(l) if !l.trim().is_empty() => {
                        if tx.send(l).is_err() {
                            break;
                        }
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
        });

        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                // Redact any accidental email/token lines conservatively.
                if line.contains('@') || line.to_ascii_lowercase().contains("token") {
                    eprintln!("[agy stderr] <redacted line>");
                } else {
                    eprintln!("[agy stderr] {line}");
                }
            }
        });

        Ok(Self {
            child,
            stdin,
            rx,
            next_id: 1,
            streamed_text: String::new(),
            streamed_thoughts: String::new(),
            update_counts: std::collections::BTreeMap::new(),
            permission_events: Vec::new(),
        })
    }

    fn send_json(&mut self, msg: &Value) -> Result<(), String> {
        let mut line = serde_json::to_string(msg).map_err(|e| e.to_string())?;
        line.push('\n');
        self.stdin
            .write_all(line.as_bytes())
            .and_then(|_| self.stdin.flush())
            .map_err(|e| format!("stdin write failed: {e}"))
    }

    fn call(
        &mut self,
        method: &str,
        params: Value,
        timeout: Duration,
        stream_output: bool,
    ) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let req = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        self.send_json(&req)?;
        let deadline = Instant::now() + timeout;

        loop {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .ok_or_else(|| format!("timeout waiting for response to {method} (id={id})"))?;
            let line = self
                .rx
                .recv_timeout(remaining)
                .map_err(|e| format!("recv error waiting for {method}: {e}"))?;

            let msg: Value = serde_json::from_str(&line)
                .map_err(|e| format!("non-JSON stdout from agy acp: {e}: {line}"))?;

            if let Some(msg_id) = msg.get("id").and_then(|v| v.as_u64()) {
                // Server-to-client request (has "method") vs response to our request.
                if let Some(srv_method) = msg.get("method").and_then(|v| v.as_str()) {
                    self.handle_server_request(msg_id, srv_method, msg.get("params"))?;
                    continue;
                }
                if msg_id == id {
                    if let Some(err) = msg.get("error") {
                        return Err(format!("RPC error on {method}: {err}"));
                    }
                    return Ok(msg.get("result").cloned().unwrap_or(Value::Null));
                }
            } else if let Some(notif_method) = msg.get("method").and_then(|v| v.as_str()) {
                self.handle_notification(notif_method, msg.get("params"), stream_output);
            }
        }
    }

    fn handle_server_request(
        &mut self,
        id: u64,
        method: &str,
        params: Option<&Value>,
    ) -> Result<(), String> {
        if method == "session/request_permission" {
            let params_val = params.cloned().unwrap_or(Value::Null);
            let tool_call = params_val.get("toolCall");
            let kind = tool_call
                .and_then(|t| t.get("kind"))
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");
            let title = tool_call
                .and_then(|t| t.get("title"))
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");

            // Read-only safety gate: allow ONLY read-kind operations, deny everything else.
            let is_read_only = matches!(kind, "read");
            let chosen_option = params_val
                .get("options")
                .and_then(|v| v.as_array())
                .and_then(|opts| {
                    let target_kinds: &[&str] = if is_read_only {
                        &["allow_once", "allow_always"]
                    } else {
                        &["reject_once", "reject_always"]
                    };
                    opts.iter().find(|o| {
                        o.get("kind")
                            .and_then(|k| k.as_str())
                            .is_some_and(|k| target_kinds.contains(&k))
                    })
                })
                .and_then(|o| o.get("optionId"))
                .and_then(|v| v.as_str());

            let outcome = match chosen_option {
                Some(option_id) => json!({ "outcome": "selected", "optionId": option_id }),
                None => json!({ "outcome": "cancelled" }),
            };
            self.permission_events.push(format!(
                "kind={kind} title={title} decision={}",
                if is_read_only { "allow" } else { "deny" }
            ));
            println!(
                "[permission] kind={kind} title={title} -> {}",
                if is_read_only { "ALLOW (read-only)" } else { "DENY" }
            );
            return self.send_json(&json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "outcome": outcome }
            }));
        }

        // Deny unknown server requests cleanly.
        self.send_json(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("method not supported: {method}") }
        }))
    }

    fn handle_notification(&mut self, method: &str, params: Option<&Value>, stream_output: bool) {
        if method != "session/update" {
            println!("[notif] {method}: {}", params.unwrap_or(&Value::Null));
            return;
        }
        let Some(update) = params.and_then(|p| p.get("update")) else {
            return;
        };
        let kind = update
            .get("sessionUpdate")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();
        *self.update_counts.entry(kind.clone()).or_insert(0) += 1;

        match kind.as_str() {
            "agent_message_chunk" => {
                if let Some(text) = update
                    .get("content")
                    .and_then(|c| c.get("text"))
                    .and_then(|t| t.as_str())
                {
                    self.streamed_text.push_str(text);
                    if stream_output {
                        print!("{text}");
                        let _ = std::io::stdout().flush();
                    }
                }
            }
            "agent_thought_chunk" => {
                if let Some(text) = update
                    .get("content")
                    .and_then(|c| c.get("text"))
                    .and_then(|t| t.as_str())
                {
                    self.streamed_thoughts.push_str(text);
                }
            }
            "tool_call" | "tool_call_update" => {
                let title = update.get("title").and_then(|v| v.as_str()).unwrap_or("");
                let status = update.get("status").and_then(|v| v.as_str()).unwrap_or("");
                let tk = update.get("kind").and_then(|v| v.as_str()).unwrap_or("");
                println!("\n[update:{kind}] kind={tk} status={status} title={title}");
            }
            "usage_update" => {
                let used = update.get("used").and_then(|v| v.as_u64());
                let size = update.get("size").and_then(|v| v.as_u64());
                println!("\n[update:usage_update] context used={used:?} size={size:?}");
            }
            _ => {
                if stream_output {
                    println!("\n[update:{kind}] keys={:?}", update.as_object().map(|m| m.keys().collect::<Vec<_>>()));
                }
            }
        }
    }

    fn shutdown(mut self) {
        drop(self.stdin);
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) => {
                    println!("[shutdown] agy acp exited cleanly: {status}");
                    return;
                }
                Ok(None) if Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(100));
                }
                Ok(None) => {
                    eprintln!("[shutdown] timeout waiting for exit; killing child");
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    return;
                }
                Err(e) => {
                    eprintln!("[shutdown] wait error: {e}");
                    let _ = self.child.kill();
                    return;
                }
            }
        }
    }
}

fn prepare_readonly_workspace() -> Result<PathBuf, String> {
    let dir = env::temp_dir().join(format!("harness-acp-spike-{}", std::process::id()));
    if dir.exists() {
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o755));
        let _ = fs::remove_dir_all(&dir);
    }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("README.txt");
    fs::write(&file, "HARNESS_ACP_OK_42\n").map_err(|e| e.to_string())?;
    fs::set_permissions(&file, fs::Permissions::from_mode(0o444)).map_err(|e| e.to_string())?;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn cleanup_workspace(dir: &PathBuf) {
    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o755));
    let readme = dir.join("README.txt");
    if readme.exists() {
        let _ = fs::set_permissions(&readme, fs::Permissions::from_mode(0o644));
    }
    let _ = fs::remove_dir_all(dir);
}

fn pick_model(config_options: &Value) -> Option<(String, Vec<String>)> {
    let opts = config_options.as_array()?;
    let model_opt = opts.iter().find(|o| o.get("id").and_then(|v| v.as_str()) == Some("model"))?;
    let mut available = Vec::new();
    if let Some(arr) = model_opt.get("options").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(val) = item.get("value").and_then(|v| v.as_str()) {
                available.push(val.to_string());
            } else if let Some(group_opts) = item.get("options").and_then(|v| v.as_array()) {
                for g in group_opts {
                    if let Some(val) = g.get("value").and_then(|v| v.as_str()) {
                        available.push(val.to_string());
                    }
                }
            }
        }
    }
    let chosen = PREFERRED_MODELS
        .iter()
        .find(|p| available.iter().any(|a| a == *p))
        .map(|s| (*s).to_string())
        .or_else(|| available.first().cloned())?;
    Some((chosen, available))
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    let cancel_test = args.iter().any(|a| a == "--cancel-test");
    let ws = prepare_readonly_workspace()?;
    println!("[workspace] isolated read-only dir created: {}", ws.display());

    let result = (|| -> Result<(), String> {
        let start = Instant::now();
        let mut client = AcpClient::spawn(&ws)?;

        println!("[1/6] initialize...");
        let init_res = client.call(
            "initialize",
            json!({
                "protocolVersion": 1,
                "clientCapabilities": {},
                "clientInfo": {
                    "name": "harness-acp-spike",
                    "version": "0.1.0"
                }
            }),
            Duration::from_secs(30),
            false,
        )?;
        println!(
            "[init ok] protocolVersion={} agentInfo={} authMethods={}",
            init_res.get("protocolVersion").unwrap_or(&Value::Null),
            init_res.get("agentInfo").unwrap_or(&Value::Null),
            init_res
                .get("authMethods")
                .and_then(|v| v.as_array())
                .map(|a| a
                    .iter()
                    .filter_map(|m| m.get("id").and_then(|v| v.as_str()))
                    .collect::<Vec<_>>())
                .unwrap_or_default()
                .join(",")
        );
        if let Some(caps) = init_res.get("agentCapabilities") {
            println!("[init caps] {caps}");
        }

        println!("[2/6] session/new...");
        let new_res = client.call(
            "session/new",
            json!({
                "cwd": ws.to_string_lossy(),
                "mcpServers": []
            }),
            Duration::from_secs(45),
            false,
        )?;
        let session_id = new_res
            .get("sessionId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("missing sessionId in session/new: {new_res}"))?
            .to_string();
        println!("[session/new ok] sessionId=<redacted len={}>", session_id.len());

        let config_options = new_res.get("configOptions").cloned().unwrap_or(Value::Null);
        println!("[configOptions ids] {:?}", config_options.as_array().map(|a| {
            a.iter().filter_map(|o| o.get("id").and_then(|v| v.as_str())).collect::<Vec<_>>()
        }));
        if let Some(modes) = new_res.get("modes") {
            println!("[modes] current={}", modes.get("currentModeId").unwrap_or(&Value::Null));
        }

        // Explicitly select low-effort model if exposed in configOptions.
        println!("[3/6] selecting low-effort model...");
        let selected_model = if let Some((chosen, available)) = pick_model(&config_options) {
            println!("[models discovered] {:?}", available);
            println!("[model selecting] {chosen}");
            let set_res = client.call(
                "session/set_config_option",
                json!({
                    "sessionId": session_id,
                    "configId": "model",
                    "value": chosen
                }),
                Duration::from_secs(20),
                false,
            )?;
            let current = set_res
                .get("configOptions")
                .and_then(|v| v.as_array())
                .and_then(|a| a.iter().find(|o| o.get("id").and_then(|i| i.as_str()) == Some("model")))
                .and_then(|o| o.get("currentValue"))
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");
            println!("[model selected] currentValue={current}");
            chosen
        } else {
            return Err(format!("could not find model configOption in: {config_options}"));
        };

        // Explicitly set thought_level to "low" if exposed separately.
        if let Some(thought_opt) = config_options
            .as_array()
            .and_then(|a| a.iter().find(|o| o.get("id").and_then(|i| i.as_str()) == Some("thought_level")))
        {
            let has_low = thought_opt
                .get("options")
                .and_then(|v| v.as_array())
                .is_some_and(|opts| opts.iter().any(|o| o.get("value").and_then(|v| v.as_str()) == Some("low")));
            if has_low {
                let tl_res = client.call(
                    "session/set_config_option",
                    json!({
                        "sessionId": session_id,
                        "configId": "thought_level",
                        "value": "low"
                    }),
                    Duration::from_secs(20),
                    false,
                )?;
                let cur = tl_res
                    .get("configOptions")
                    .and_then(|v| v.as_array())
                    .and_then(|a| a.iter().find(|o| o.get("id").and_then(|i| i.as_str()) == Some("thought_level")))
                    .and_then(|o| o.get("currentValue"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown");
                println!("[thought_level selected] currentValue={cur}");
            } else {
                println!(
                    "[thought_level option] current={} (no 'low' option)",
                    thought_opt.get("currentValue").unwrap_or(&Value::Null)
                );
            }
        }

        // If cancel_test requested, submit prompt and send session/cancel notification.
        if cancel_test {
            println!("[4/6] cancel-test: sending session/prompt then session/cancel...");
            let id = client.next_id;
            client.next_id += 1;
            client.send_json(&json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "session/prompt",
                "params": {
                    "sessionId": session_id,
                    "prompt": [{ "type": "text", "text": "Count slowly from 1 to 50 with a short note on each number." }]
                }
            }))?;
            thread::sleep(Duration::from_secs(2));
            client.send_json(&json!({
                "jsonrpc": "2.0",
                "method": "session/cancel",
                "params": { "sessionId": session_id }
            }))?;
            let deadline = Instant::now() + Duration::from_secs(30);
            loop {
                let rem = deadline.checked_duration_since(Instant::now()).ok_or("cancel timeout")?;
                let line = client.rx.recv_timeout(rem).map_err(|e| format!("cancel recv err: {e}"))?;
                let msg: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
                if msg.get("id").and_then(|v| v.as_u64()) == Some(id) && msg.get("method").is_none() {
                    println!("[cancel result] {msg}");
                    break;
                } else if let Some(nm) = msg.get("method").and_then(|v| v.as_str()) {
                    client.handle_notification(nm, msg.get("params"), false);
                }
            }
        } else {
            println!("[4/6] session/prompt (model={selected_model})...");
            println!("--- streamed assistant output ---");
            let prompt_res = client.call(
                "session/prompt",
                json!({
                    "sessionId": session_id,
                    "prompt": [{
                        "type": "text",
                        "text": "Read README.txt in the current directory and reply with ONLY its exact contents. Do not create, modify, or delete any files."
                    }]
                }),
                Duration::from_secs(120),
                true,
            )?;
            println!("\n--- end streamed output ---");
            println!("[5/6] prompt result: {prompt_res}");
            println!("[update counts] {:?}", client.update_counts);
            println!("[permission events] {:?}", client.permission_events);
            println!("[thought chars] {}", client.streamed_thoughts.len());
            println!(
                "[exact match check] contains HARNESS_ACP_OK_42 = {}",
                client.streamed_text.contains("HARNESS_ACP_OK_42")
            );
        }

        // Verify read-only workspace stayed completely untouched.
        let entries: Vec<_> = fs::read_dir(&ws)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok().map(|x| x.file_name().to_string_lossy().to_string()))
            .collect();
        let readme_after = fs::read_to_string(ws.join("README.txt")).map_err(|e| e.to_string())?;
        println!(
            "[workspace integrity] entries={entries:?} unmodified={}",
            readme_after == "HARNESS_ACP_OK_42\n"
        );

        println!("[6/6] session/close & shutdown...");
        let _ = client.call(
            "session/close",
            json!({ "sessionId": session_id }),
            Duration::from_secs(10),
            false,
        );
        client.shutdown();
        println!("[elapsed] {:.2}s", start.elapsed().as_secs_f64());
        Ok(())
    })();

    cleanup_workspace(&ws);
    result
}

fn main() {
    if let Err(e) = run() {
        eprintln!("ERROR: {e}");
        std::process::exit(1);
    }
}
