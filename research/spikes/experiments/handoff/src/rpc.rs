use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc;
use std::time::Duration;

const AGENT_TIMEOUT: Duration = Duration::from_secs(240);
const POLL_INTERVAL: Duration = Duration::from_millis(150);
const RSS_LIMIT_KIB: u64 = 2048 * 1024;
const MAX_TEXT_BYTES: usize = 8192;
const DENYLIST_COMPONENTS: &[&str] = &["Cargo.toml", "Cargo.lock", "build.rs", ".git"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PermissionDecision {
    Allow,
    Reject,
}

struct Rpc {
    root: PathBuf,
    allowed_zones: Vec<String>,
    child: Child,
    rx: mpsc::Receiver<Value>,
    deadline: Instant,
    id: u64,
    text: String,
    reaped: bool,
}

impl Drop for Rpc {
    fn drop(&mut self) {
        self.kill_group();
    }
}

impl Rpc {
    fn kill_group(&mut self) {
        if self.reaped {
            return;
        }
        // Each server has a dedicated process group, including its normal workers.
        if let Ok(pgid) = i32::try_from(self.child.id())
            && pgid > 0
        {
            unsafe {
                libc::kill(-pgid, libc::SIGKILL);
            }
        }
        let _ = self.child.wait();
        self.reaped = true;
    }

    fn start(dir: &Path, program: &str, args: &[&str]) -> Result<Self> {
        let root = fs::canonicalize(dir)?;
        let mut child = Command::new(program)
            .args(args)
            .current_dir(&root)
            .env_remove("OPENAI_API_KEY")
            .env_remove("CODEX_API_KEY")
            .env_remove("GOOGLE_API_KEY")
            .env_remove("GEMINI_API_KEY")
            .env_remove("AGY_ADC_AUTH")
            .env_remove("GOOGLE_APPLICATION_CREDENTIALS")
            .env_remove("GOOGLE_CLOUD_PROJECT")
            .env_remove("GOOGLE_CLOUD_LOCATION")
            .env("AGY_CLI_DISABLE_AUTO_UPDATE", "true")
            .env("CARGO_BUILD_JOBS", "1")
            .env("CARGO_INCREMENTAL", "0")
            .env("RUST_TEST_THREADS", "1")
            .env("CARGO_TERM_COLOR", "never")
            .env("CARGO_NET_OFFLINE", "true")
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let out = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::sync_channel(32);
        std::thread::spawn(move || {
            let mut reader = BufReader::new(out);
            loop {
                let mut buf = Vec::new();
                let Ok(1..) = reader.by_ref().take(2_000_000).read_until(b'\n', &mut buf) else {
                    break;
                };
                if !buf.ends_with(b"\n") {
                    break;
                }
                let Ok(v) = serde_json::from_slice(&buf) else {
                    continue;
                };
                if tx.send(v).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            root,
            allowed_zones: Vec::new(),
            child,
            rx,
            id: 0,
            text: String::new(),
            deadline: Instant::now() + AGENT_TIMEOUT,
            reaped: false,
        })
    }

    fn send(&mut self, msg: Value) -> Result<()> {
        let stdin = self.child.stdin.as_mut().ok_or("missing child stdin")?;
        writeln!(stdin, "{msg}")?;
        stdin.flush()?;
        Ok(())
    }

    fn next(&mut self) -> Result<Value> {
        let v = loop {
            let left = self
                .deadline
                .checked_duration_since(Instant::now())
                .ok_or_else(|| {
                    self.kill_group();
                    "agent timeout"
                })?;
            if rss::tree().is_none_or(|kib| kib > RSS_LIMIT_KIB) {
                self.kill_group();
                return Err("agent RSS limit exceeded or missing measurement".into());
            }
            let wait = left.min(POLL_INTERVAL);
            match self.rx.recv_timeout(wait) {
                Ok(v) => break v,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("agent RPC stream closed".into());
                }
            }
        };
        if v.get("method").is_some() && v.get("id").is_some() {
            if v["method"] == "session/request_permission" && !self.allowed_zones.is_empty() {
                let p = &v["params"];
                let call = &p["toolCall"];
                let decision = decide_acp_permission(&self.root, call, &self.allowed_zones);
                let outcome = select_permission_outcome(p, decision);
                self.send(json!({
                    "jsonrpc": "2.0",
                    "id": v["id"],
                    "result": { "outcome": outcome }
                }))?;
                eprintln!(
                    "permission {:?} kind {}",
                    decision,
                    call["kind"].as_str().unwrap_or("unknown")
                );
                return Ok(Value::Null);
            }
            return Err("agent requested client action or permission".into());
        }
        Ok(v)
    }

    fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.id += 1;
        self.send(json!({"jsonrpc":"2.0","id":self.id,"method":method,"params":params}))?;
        loop {
            let v = self.next().map_err(|e| format!("{method}: {e}"))?;
            if v["id"] == self.id {
                if let Some(err) = v.get("error") {
                    return Err(format!("{} RPC error {}", method, err["code"]).into());
                }
                return Ok(v["result"].clone());
            }
            let update = &v["params"]["update"];
            if update["sessionUpdate"] == "agent_message_chunk" {
                let chunk = update["content"]["text"].as_str().unwrap_or("");
                if self.allowed_zones.is_empty() {
                    self.text.push_str(chunk);
                    if self.text.len() > MAX_TEXT_BYTES {
                        return Err("oversize response".into());
                    }
                } else if self.text.len() < MAX_TEXT_BYTES {
                    let room = MAX_TEXT_BYTES - self.text.len();
                    let take = chunk
                        .char_indices()
                        .take_while(|(i, c)| i + c.len_utf8() <= room)
                        .last()
                        .map_or(0, |(i, c)| i + c.len_utf8());
                    self.text.push_str(&chunk[..take]);
                }
            }
        }
    }
}

fn is_denylisted(rel: &Path) -> bool {
    rel.components().any(|c| match c {
        Component::Normal(os) => os
            .to_str()
            .is_none_or(|name| DENYLIST_COMPONENTS.iter().any(|d| name.eq_ignore_ascii_case(d))),
        _ => true,
    })
}

fn is_under_git(rel: &Path) -> bool {
    rel.components().any(|c| match c {
        Component::Normal(os) => os.to_str().is_some_and(|n| n.eq_ignore_ascii_case(".git")),
        _ => false,
    })
}

fn normalize_no_parent(root: &Path, candidate: &Path) -> Result<PathBuf> {
    let raw = candidate
        .as_os_str()
        .to_str()
        .ok_or("non-UTF-8 candidate path")?;
    if raw.is_empty() || raw.contains('\0') {
        return Err("empty or NUL candidate path".into());
    }
    let joined = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        root.join(candidate)
    };
    let mut normalized = PathBuf::new();
    for comp in joined.components() {
        match comp {
            Component::Prefix(_) | Component::ParentDir => {
                return Err("path traversal or prefix rejected".into());
            }
            Component::CurDir => {}
            Component::RootDir => normalized.push(comp.as_os_str()),
            Component::Normal(seg) => normalized.push(seg),
        }
    }
    Ok(normalized)
}

/// Resolves a candidate path against a canonical worktree root.
/// Handles non-existent trailing files/directories by checking existing ancestors
/// for symlinks and verifying the path stays within `root`.
/// Returns `(canonical_or_resolved_path, relative_path_under_root)`.
fn resolve_candidate_path(root: &Path, candidate: &Path) -> Result<(PathBuf, PathBuf)> {
    if !root.is_absolute() {
        return Err("root must be absolute and canonical".into());
    }
    let normalized = normalize_no_parent(root, candidate)?;

    // Determine the prefix of `normalized` matching canonical `root`.
    // Check direct starts_with first; otherwise walk shortest-to-longest so
    // an alias like macOS `/var/...` -> `/private/var/...` matches without
    // skipping over any symlink inside the worktree pointing back to `root`.
    let root_prefix = if normalized.starts_with(root) {
        root.to_path_buf()
    } else {
        let mut matched = None;
        let mut prefix = PathBuf::new();
        for comp in normalized.components() {
            prefix.push(comp.as_os_str());
            if fs::canonicalize(&prefix).ok().as_deref() == Some(root) {
                matched = Some(prefix.clone());
                break;
            }
        }
        matched.ok_or("candidate escapes worktree root")?
    };

    let suffix = normalized
        .strip_prefix(&root_prefix)
        .map_err(|_| "candidate escapes worktree root")?;

    let comps: Vec<_> = suffix.components().collect();
    let mut cur = root.to_path_buf();
    let mut missing = false;
    for (idx, comp) in comps.iter().enumerate() {
        let Component::Normal(seg) = comp else {
            return Err("invalid relative path component".into());
        };
        cur.push(seg);
        if !missing {
            match fs::symlink_metadata(&cur) {
                Ok(meta) => {
                    if meta.file_type().is_symlink() {
                        return Err("symlink component rejected".into());
                    }
                    if idx + 1 < comps.len() && !meta.is_dir() {
                        return Err("non-directory ancestor rejected".into());
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    missing = true;
                }
                Err(e) => return Err(e.into()),
            }
        }
    }

    if !cur.starts_with(root) {
        return Err("resolved path escapes worktree root".into());
    }
    Ok((cur, suffix.to_path_buf()))
}

fn matches_allowed_zone(rel: &Path, allowed_zones: &[String]) -> bool {
    let mut rel_comps = Vec::new();
    for c in rel.components() {
        match c {
            Component::Normal(os) => match os.to_str() {
                Some(s) => rel_comps.push(s),
                None => return false,
            },
            _ => return false,
        }
    }
    if rel_comps.is_empty() {
        return false;
    }

    for zone in allowed_zones {
        if zone.is_empty() || zone.starts_with('/') || zone.contains('\\') || zone.contains('\0') {
            continue;
        }
        let is_dir_zone = zone.ends_with('/');
        let mut zone_comps = Vec::new();
        let mut valid = true;
        for c in Path::new(zone).components() {
            match c {
                Component::CurDir => {}
                Component::Normal(os) => match os.to_str() {
                    Some(s) => zone_comps.push(s),
                    None => {
                        valid = false;
                        break;
                    }
                },
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    valid = false;
                    break;
                }
            }
        }
        if !valid || zone_comps.is_empty() {
            continue;
        }
        if is_dir_zone {
            if rel_comps.len() > zone_comps.len() && rel_comps[..zone_comps.len()] == zone_comps[..]
            {
                return true;
            }
        } else if rel_comps == zone_comps {
            return true;
        }
    }
    false
}

fn check_edit_allowed(root: &Path, candidate: &Path, allowed_zones: &[String]) -> bool {
    let Ok((_resolved, rel)) = resolve_candidate_path(root, candidate) else {
        return false;
    };
    if rel.as_os_str().is_empty() || is_denylisted(&rel) {
        return false;
    }
    matches_allowed_zone(&rel, allowed_zones)
}

fn check_read_allowed(root: &Path, candidate: &Path) -> bool {
    let Ok((_resolved, rel)) = resolve_candidate_path(root, candidate) else {
        return false;
    };
    !is_under_git(&rel)
}

fn extract_locations(call: &Value) -> Vec<&str> {
    let mut out = Vec::new();
    if let Some(ls) = call["locations"].as_array() {
        for l in ls {
            if let Some(p) = l["path"].as_str() {
                out.push(p);
            }
        }
    }
    out
}

fn extract_raw_input_paths(call: &Value) -> Vec<&str> {
    let mut out = Vec::new();
    let Some(obj) = call["rawInput"].as_object() else {
        return out;
    };
    for key in ["path", "file_path", "target_file", "directory", "cwd", "dir"] {
        if let Some(s) = obj.get(key).and_then(Value::as_str) {
            out.push(s);
        }
    }
    if let Some(arr) = obj.get("paths").and_then(Value::as_array) {
        for item in arr {
            if let Some(s) = item.as_str() {
                out.push(s);
            }
        }
    }
    out
}

fn extract_command_text(call: &Value) -> Option<&str> {
    call["rawInput"]["command"]
        .as_str()
        .or_else(|| call["rawInput"]["cmd"].as_str())
        .or_else(|| call["title"].as_str())
}

fn is_safe_shell_command(cmd: &str) -> bool {
    const FORBIDDEN_BINS: &[&str] = &[
        "curl", "wget", "ssh", "scp", "sftp", "rsync", "nc", "netcat", "ncat", "sudo", "su",
        "doas",
    ];
    const FORBIDDEN_GIT_SUBCMDS: &[&str] = &[
        "push", "pull", "fetch", "clone", "remote", "commit", "config", "submodule",
    ];

    let segments = cmd.split(|c| matches!(c, ';' | '|' | '&' | '\n' | '\r' | '(' | ')' | '`'));
    for seg in segments {
        let mut tokens = seg.split_whitespace();
        let Some(first) = tokens.next() else {
            continue;
        };
        let bin = Path::new(first)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(first);
        if FORBIDDEN_BINS.iter().any(|b| bin.eq_ignore_ascii_case(b)) {
            return false;
        }
        if bin.eq_ignore_ascii_case("git") {
            let mut sub = tokens.next();
            while let Some(tok) = sub {
                if tok == "-c" || tok == "-C" {
                    let _ = tokens.next();
                    sub = tokens.next();
                    continue;
                }
                if tok.starts_with('-') {
                    sub = tokens.next();
                    continue;
                }
                if FORBIDDEN_GIT_SUBCMDS
                    .iter()
                    .any(|s| tok.eq_ignore_ascii_case(s))
                {
                    return false;
                }
                break;
            }
        }
    }
    true
}

fn decide_acp_permission(
    root: &Path,
    call: &Value,
    allowed_zones: &[String],
) -> PermissionDecision {
    let kind = call["kind"].as_str().unwrap_or("");
    let locations = extract_locations(call);

    match kind {
        "edit" | "delete" => {
            if locations.is_empty() {
                return PermissionDecision::Reject;
            }
            if locations
                .iter()
                .all(|p| check_edit_allowed(root, Path::new(p), allowed_zones))
            {
                PermissionDecision::Allow
            } else {
                PermissionDecision::Reject
            }
        }
        "read" => {
            let paths = if locations.is_empty() {
                extract_raw_input_paths(call)
            } else {
                locations
            };
            if paths.is_empty() {
                return PermissionDecision::Reject;
            }
            if paths.iter().all(|p| check_read_allowed(root, Path::new(p))) {
                PermissionDecision::Allow
            } else {
                PermissionDecision::Reject
            }
        }
        "search" => {
            let paths = if locations.is_empty() {
                extract_raw_input_paths(call)
            } else {
                locations
            };
            if paths.iter().all(|p| check_read_allowed(root, Path::new(p))) {
                PermissionDecision::Allow
            } else {
                PermissionDecision::Reject
            }
        }
        "execute" => {
            let paths = if locations.is_empty() {
                extract_raw_input_paths(call)
            } else {
                locations
            };
            if !paths.iter().all(|p| check_read_allowed(root, Path::new(p))) {
                return PermissionDecision::Reject;
            }
            if let Some(cmd) = extract_command_text(call)
                && !is_safe_shell_command(cmd)
            {
                return PermissionDecision::Reject;
            }
            PermissionDecision::Allow
        }
        // Fail closed on fetch, move, switch_mode, other, and unknown kinds.
        _ => PermissionDecision::Reject,
    }
}

fn select_permission_outcome(params: &Value, decision: PermissionDecision) -> Value {
    let target_kinds: &[&str] = match decision {
        // Never escalate to `allow_always`.
        PermissionDecision::Allow => &["allow_once"],
        PermissionDecision::Reject => &["reject_once", "reject_always"],
    };
    let chosen = params["options"].as_array().and_then(|opts| {
        target_kinds.iter().find_map(|tk| {
            opts.iter()
                .find(|o| o["kind"].as_str() == Some(*tk))
                .and_then(|o| o["optionId"].as_str())
        })
    });
    match chosen {
        Some(option_id) => json!({ "outcome": "selected", "optionId": option_id }),
        None => json!({ "outcome": "cancelled" }),
    }
}

fn build_edit_prompt(prompt: &str, allowed_zones: &[&str]) -> String {
    let zones = if allowed_zones.is_empty() {
        "(none)".to_owned()
    } else {
        allowed_zones.join(", ")
    };
    format!(
        "Workspace boundaries (strictly enforced by diff capture and clean verifier):\n\
         - You may read/search files in this worktree and run offline tests with `cargo test --offline -j1`.\n\
         - You may ONLY create/edit files inside allowed zone(s): {zones}\n\
         - NEVER modify or create: Cargo.toml, Cargo.lock, build.rs, or anything under .git/.\n\
         - Do NOT access the network, do NOT use paths outside this worktree, and do NOT commit or move HEAD.\n\n\
         {prompt}"
    )
}

fn answer(s: &str) -> Result<Value> {
    let s = s.trim();
    let s = s
        .strip_prefix("```json")
        .unwrap_or(s)
        .trim_end_matches("```")
        .trim();
    Ok(serde_json::from_str(s)?)
}

pub fn reproduce(dir: &Path) -> Result<Value> {
    let prompt = format!(
        r#"{BUG} Design one regression case for strsim::sorensen_dice using two distinct three-character strings without spaces with exactly one shared bigram containing a non-ASCII character. Return ONLY a JSON object with string keys a and b and numeric expected (the correct score). No tools, files, markdown or explanation."#
    );

    answer(&agy(dir, &prompt, &[])?)
}

fn agy(dir: &Path, prompt: &str, allowed: &[&str]) -> Result<String> {
    let mut rpc = Rpc::start(
        dir,
        "agy",
        &[
            "acp",
            "--stdio",
            "--sandbox",
            "--disable-telemetry",
            "--process-per-session",
            "--include-default-customizations=false",
        ],
    )?;
    rpc.call(
        "initialize",
        json!({"protocolVersion":1,"clientCapabilities":{}}),
    )?;
    rpc.allowed_zones = allowed.iter().map(|z| (*z).to_owned()).collect();
    let session = rpc.call("session/new", json!({"cwd":&rpc.root,"mcpServers":[]}))?;
    let id = session["sessionId"].as_str().ok_or("no ACP session")?;
    let result = rpc.call(
        "session/prompt",
        json!({"sessionId":id,"prompt":[{"type":"text","text":prompt}]}),
    )?;
    if result["stopReason"] != "end_turn" {
        return Err("ACP incomplete".into());
    }
    Ok(rpc.text.clone())
}

pub fn repair(dir: &Path, test: &str, source: &str) -> Result<Value> {
    let prompt = format!(
        r#"{BUG}
Failing test:
{test}
Source:
{source}
Supply a minimal global literal substitution inside this function only. Return ONLY a JSON object with keys "find" and "replace", each a string, to correct both length checks and the denominator. Use a method chain on the existing receivers. No tools, explanations or markdown."#
    );

    answer(&codex(dir, &prompt, "read-only")?)
}

fn codex(dir: &Path, prompt: &str, sandbox: &str) -> Result<String> {
    let mut rpc = Rpc::start(
        dir,
        "codex",
        &["app-server", "--forced-login-method", "chatgpt"],
    )?;
    rpc.call(
        "initialize",
        json!({"clientInfo":{"name":"handoff","version":"0.1.0"}}),
    )?;
    rpc.send(json!({"method":"initialized"}))?;
    let sandbox_policy = match sandbox {
        "workspace-write" => json!({"type": "workspaceWrite", "networkAccess": false}),
        _ => json!({"type": "readOnly", "networkAccess": false}),
    };
    let t = rpc.call(
        "thread/start",
        json!({
            "cwd": &rpc.root,
            "sandbox": sandbox,
            "approvalPolicy": "never",
            "ephemeral": true,
            "config": {
                "mcp_servers": {},
                "sandbox_workspace_write": { "network_access": false }
            }
        }),
    )?;
    let id = t["thread"]["id"].as_str().ok_or("no Codex thread")?;
    let turn = rpc.call(
        "turn/start",
        json!({
            "threadId": id,
            "sandboxPolicy": sandbox_policy,
            "input": [{"type": "text", "text": prompt}]
        }),
    )?;
    let tid = turn["turn"]["id"].as_str().ok_or("no turn")?;
    let mut final_text = String::new();
    loop {
        let v = rpc.next()?;
        let p = &v["params"];
        if p["threadId"] != id {
            continue;
        }
        if v["method"] == "item/completed"
            && p["turnId"] == tid
            && p["item"]["type"] == "agentMessage"
        {
            final_text = p["item"]["text"].as_str().unwrap_or("").to_owned();
        }
        if v["method"] == "turn/completed" && p["turn"]["id"] == tid {
            if p["turn"]["status"] != "completed" {
                return Err("Codex incomplete".into());
            }
            return Ok(final_text);
        }
    }
}

pub fn edit(agent: &str, dir: &Path, prompt: &str, allowed_zones: &[&str]) -> Result<()> {
    let bounded = build_edit_prompt(prompt, allowed_zones);
    match agent {
        "agy" => {
            stage(Stage::Antigravity);
            agy(dir, &bounded, allowed_zones)?;
        }
        "codex" => {
            stage(Stage::Codex);
            codex(dir, &bounded, "workspace-write")?;
        }
        _ => return Err("unknown agent".into()),
    }
    stage(Stage::Setup);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TempRoot {
        base: PathBuf,
        root: PathBuf,
        outside: PathBuf,
    }

    impl TempRoot {
        fn new(label: &str) -> Self {
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let base = env::temp_dir()
                .canonicalize()
                .unwrap()
                .join(format!("handoff-rpc-test-{}-{label}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&base);
            let root = base.join("worktree");
            let outside = base.join("outside");
            fs::create_dir_all(root.join("tests")).unwrap();
            fs::create_dir_all(root.join("src")).unwrap();
            fs::create_dir_all(root.join(".git/hooks")).unwrap();
            fs::create_dir_all(&outside).unwrap();
            fs::write(root.join("Cargo.toml"), "[package]\nname=\"t\"\n").unwrap();
            fs::write(root.join("Cargo.lock"), "").unwrap();
            fs::write(root.join("build.rs"), "fn main(){}").unwrap();
            fs::write(root.join(".git/hooks/pre-commit"), "#!/bin/sh\n").unwrap();
            fs::write(root.join("tests/existing.rs"), "").unwrap();
            fs::write(root.join("src/lib.rs"), "").unwrap();
            fs::write(outside.join("secret.txt"), "nope").unwrap();
            let root = fs::canonicalize(&root).unwrap();
            let outside = fs::canonicalize(&outside).unwrap();
            Self {
                base,
                root,
                outside,
            }
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.base);
        }
    }

    fn zones(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn canonical_zone_matching_rejects_sibling_prefix() {
        let tmp = TempRoot::new("zone-prefix");
        let z = zones(&["tests/"]);
        assert!(check_edit_allowed(
            &tmp.root,
            &tmp.root.join("tests/existing.rs"),
            &z
        ));
        assert!(check_edit_allowed(
            &tmp.root,
            &tmp.root.join("tests/sub/nested.rs"),
            &z
        ));
        assert!(!check_edit_allowed(
            &tmp.root,
            &tmp.root.join("tests_evil/a.rs"),
            &z
        ));
        assert!(!check_edit_allowed(&tmp.root, &tmp.root.join("tests"), &z));
        assert!(!check_edit_allowed(
            &tmp.root,
            &tmp.root.join("src/lib.rs"),
            &z
        ));

        // Exact file zone without trailing slash.
        let exact = zones(&["tests/existing.rs"]);
        assert!(check_edit_allowed(
            &tmp.root,
            &tmp.root.join("tests/existing.rs"),
            &exact
        ));
        assert!(!check_edit_allowed(
            &tmp.root,
            &tmp.root.join("tests/other.rs"),
            &exact
        ));
    }

    #[test]
    fn allows_nonexistent_new_file_inside_zone() {
        let tmp = TempRoot::new("new-file");
        let z = zones(&["tests/"]);
        assert!(check_edit_allowed(
            &tmp.root,
            &tmp.root.join("tests/regression.rs"),
            &z
        ));
        assert!(check_edit_allowed(
            &tmp.root,
            &tmp.root.join("tests/new_dir/deep/regression.rs"),
            &z
        ));
        assert!(check_edit_allowed(
            &tmp.root,
            Path::new("tests/regression.rs"),
            &z
        ));
        assert!(check_edit_allowed(
            &tmp.root,
            Path::new("./tests/regression.rs"),
            &z
        ));
        // Existing regular file cannot be treated as a parent directory.
        assert!(!check_edit_allowed(
            &tmp.root,
            &tmp.root.join("tests/existing.rs/child.rs"),
            &z
        ));
    }

    #[test]
    fn rejects_symlink_escapes_and_symlink_components() {
        let tmp = TempRoot::new("symlink");
        let z = zones(&["tests/"]);

        let file_escape = tmp.root.join("tests/escape_file.rs");
        symlink(tmp.outside.join("secret.txt"), &file_escape).unwrap();
        assert!(!check_edit_allowed(&tmp.root, &file_escape, &z));

        let dir_escape = tmp.root.join("tests/escape_dir");
        symlink(&tmp.outside, &dir_escape).unwrap();
        assert!(!check_edit_allowed(
            &tmp.root,
            &dir_escape.join("new.rs"),
            &z
        ));

        let internal_link = tmp.root.join("tests/to_src");
        symlink(tmp.root.join("src"), &internal_link).unwrap();
        assert!(!check_edit_allowed(
            &tmp.root,
            &internal_link.join("lib.rs"),
            &z
        ));

        let root_loop = tmp.root.join("tests/loop");
        symlink(&tmp.root, &root_loop).unwrap();
        assert!(!check_edit_allowed(
            &tmp.root,
            &root_loop.join("tests/regression.rs"),
            &z
        ));
    }

    #[test]
    fn rejects_parent_traversal() {
        let tmp = TempRoot::new("traversal");
        let z = zones(&["tests/"]);
        assert!(!check_edit_allowed(
            &tmp.root,
            &tmp.root.join("tests/../src/lib.rs"),
            &z
        ));
        assert!(!check_edit_allowed(
            &tmp.root,
            &tmp.root.join("tests/../Cargo.toml"),
            &z
        ));
        assert!(!check_edit_allowed(
            &tmp.root,
            Path::new("../outside/secret.txt"),
            &z
        ));
        assert!(!check_edit_allowed(
            &tmp.root,
            &tmp.root.join("tests/a/../../outside/secret.txt"),
            &z
        ));
        assert!(!check_edit_allowed(
            &tmp.root,
            &tmp.outside.join("secret.txt"),
            &z
        ));
    }

    #[test]
    fn rejects_denylisted_paths() {
        let tmp = TempRoot::new("denylist");
        let z = zones(&["tests/", "src/", "Cargo.toml", "Cargo.lock", "build.rs", ".git/"]);
        for rel in [
            "Cargo.toml",
            "Cargo.lock",
            "build.rs",
            ".git",
            ".git/hooks/pre-commit",
            "tests/Cargo.toml",
            "tests/Cargo.lock",
            "tests/build.rs",
            "tests/.git/config",
            "tests/cargo.toml",
            "src/build.rs",
        ] {
            assert!(
                !check_edit_allowed(&tmp.root, &tmp.root.join(rel), &z),
                "expected denylist rejection for {rel}"
            );
        }
    }

    #[test]
    fn acp_permission_decisions_are_symmetric_and_fail_closed() {
        let tmp = TempRoot::new("acp-perm");
        let z = zones(&["tests/"]);

        let read_ok = json!({
            "kind": "read",
            "locations": [{"path": tmp.root.join("Cargo.toml")}]
        });
        assert_eq!(
            decide_acp_permission(&tmp.root, &read_ok, &z),
            PermissionDecision::Allow
        );

        let read_git = json!({
            "kind": "read",
            "locations": [{"path": tmp.root.join(".git/hooks/pre-commit")}]
        });
        assert_eq!(
            decide_acp_permission(&tmp.root, &read_git, &z),
            PermissionDecision::Reject
        );

        let read_outside = json!({
            "kind": "read",
            "locations": [{"path": tmp.outside.join("secret.txt")}]
        });
        assert_eq!(
            decide_acp_permission(&tmp.root, &read_outside, &z),
            PermissionDecision::Reject
        );

        let edit_ok = json!({
            "kind": "edit",
            "locations": [{"path": tmp.root.join("tests/regression.rs")}]
        });
        assert_eq!(
            decide_acp_permission(&tmp.root, &edit_ok, &z),
            PermissionDecision::Allow
        );

        let edit_no_loc = json!({"kind": "edit"});
        assert_eq!(
            decide_acp_permission(&tmp.root, &edit_no_loc, &z),
            PermissionDecision::Reject
        );

        let exec_ok = json!({
            "kind": "execute",
            "rawInput": {"command": "cargo test --offline -j1 --test experiment"}
        });
        assert_eq!(
            decide_acp_permission(&tmp.root, &exec_ok, &z),
            PermissionDecision::Allow
        );

        let exec_net = json!({
            "kind": "execute",
            "rawInput": {"command": "curl https://example.com"}
        });
        assert_eq!(
            decide_acp_permission(&tmp.root, &exec_net, &z),
            PermissionDecision::Reject
        );

        let exec_git_push = json!({
            "kind": "execute",
            "rawInput": {"command": "git -C . push origin main"}
        });
        assert_eq!(
            decide_acp_permission(&tmp.root, &exec_git_push, &z),
            PermissionDecision::Reject
        );

        for kind in ["fetch", "move", "switch_mode", "other", "unknown"] {
            let call = json!({
                "kind": kind,
                "locations": [{"path": tmp.root.join("tests/regression.rs")}]
            });
            assert_eq!(
                decide_acp_permission(&tmp.root, &call, &z),
                PermissionDecision::Reject,
                "expected reject for kind={kind}"
            );
        }

        // Never escalate to allow_always.
        let only_always = json!({
            "options": [{"optionId": "always", "kind": "allow_always"}]
        });
        assert_eq!(
            select_permission_outcome(&only_always, PermissionDecision::Allow),
            json!({"outcome": "cancelled"})
        );
        let with_once = json!({
            "options": [
                {"optionId": "once", "kind": "allow_once"},
                {"optionId": "always", "kind": "allow_always"}
            ]
        });
        assert_eq!(
            select_permission_outcome(&with_once, PermissionDecision::Allow),
            json!({"outcome": "selected", "optionId": "once"})
        );
    }

    #[test]
    fn edit_prompt_includes_boundaries() {
        let p = build_edit_prompt("Fix the bug", &["src/"]);
        assert!(p.contains("src/"));
        assert!(p.contains("Cargo.toml"));
        assert!(p.contains("cargo test --offline -j1"));
        assert!(p.contains("Fix the bug"));
    }
}
