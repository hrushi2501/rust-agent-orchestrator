use std::collections::BTreeMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use oauth2::{CsrfToken, PkceCodeChallenge};
use reqwest::blocking::Client;
use reqwest::header::HeaderMap;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use url::Url;
use uuid::Uuid;

const OIDC_ISSUER: &str = "https://auth.openai.com";
const AUTH_URL: &str = "https://auth.openai.com/api/accounts/authorize";
const TOKEN_URL: &str = "https://auth.openai.com/api/accounts/oauth/token";
const REVOKE_URL: &str = "https://auth.openai.com/api/accounts/oauth/revoke";
const JWKS_URL: &str = "https://auth.openai.com/.well-known/jwks.json";
const MODELS_URL: &str = "https://api.openai.com/v1/models";
const RESPONSES_URL: &str = "https://api.openai.com/v1/responses";
const RESOURCE: &str = "https://api.openai.com/v1";
const DYNAMIC_CLIENT_ID: &str = "dynamic_agent_client";
const AGENT_NAME_HINT: &str = "bifrost_siwc_spike";
const SCOPES: &str = "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
const REQUIRED_SCOPE: &str = "chatgpt.tokens.use.direct";

#[derive(Debug, Serialize, Deserialize)]
struct StoredState {
    ext_agent_host_id: String,
    issued_client_id: Option<String>,
    access_token: Option<String>,
    refresh_token: Option<String>,
    id_token: Option<String>,
    scope: Option<String>,
    expires_in: Option<u64>,
    earliest_refresh_at: Option<Value>,
    obtained_at_unix: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct Jwks {
    keys: Vec<Jwk>,
}

#[derive(Debug, Deserialize)]
struct Jwk {
    kid: Option<String>,
    kty: String,
    n: Option<String>,
    e: Option<String>,
}

#[derive(Debug, Deserialize)]
struct IdClaims {
    iss: String,
    aud: Value,
    exp: usize,
    nonce: Option<String>,
    sub: String,
}

fn state_path() -> PathBuf {
    PathBuf::from(".state/openai-siwc.json")
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn load_state() -> Result<StoredState, String> {
    let p = state_path();
    if !p.exists() {
        return Ok(StoredState {
            ext_agent_host_id: format!("urn:uuid:{}", Uuid::new_v4()),
            issued_client_id: None,
            access_token: None,
            refresh_token: None,
            id_token: None,
            scope: None,
            expires_in: None,
            earliest_refresh_at: None,
            obtained_at_unix: None,
        });
    }
    let data = fs::read_to_string(&p).map_err(|e| format!("failed to read {}: {e}", p.display()))?;
    serde_json::from_str(&data).map_err(|e| format!("invalid state JSON: {e}"))
}

fn save_state_atomic(state: &StoredState) -> Result<(), String> {
    let p = state_path();
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        fs::set_permissions(parent, fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension("json.tmp");
    let json = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
    let mut f = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(|e| format!("failed to open tmp state: {e}"))?;
    f.write_all(&json).map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())?;
    drop(f);
    fs::rename(&tmp, &p).map_err(|e| e.to_string())?;
    if let Some(parent) = p.parent() {
        let dir = fs::File::open(parent).map_err(|e| e.to_string())?;
        let _ = dir.sync_all();
    }
    Ok(())
}

fn http_client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(120))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| format!("failed to build HTTP client: {e}"))
}

fn verify_id_token(
    client: &Client,
    id_token: &str,
    expected_client_id: &str,
    expected_nonce: &str,
) -> Result<String, String> {
    let header = decode_header(id_token).map_err(|e| format!("invalid id_token header: {e}"))?;
    let kid = header.kid;

    let jwks: Jwks = client
        .get(JWKS_URL)
        .send()
        .map_err(|e| format!("failed to fetch JWKS: {e}"))?
        .error_for_status()
        .map_err(|e| format!("JWKS HTTP error: {e}"))?
        .json()
        .map_err(|e| format!("invalid JWKS JSON: {e}"))?;

    let jwk = jwks
        .keys
        .iter()
        .find(|k| k.kty == "RSA" && (kid.is_none() || k.kid == kid))
        .ok_or("no matching RSA JWK found for id_token")?;
    let n = jwk.n.as_deref().ok_or("JWK missing n")?;
    let e = jwk.e.as_deref().ok_or("JWK missing e")?;
    let key = DecodingKey::from_rsa_components(n, e)
        .map_err(|err| format!("failed to build RSA decoding key: {err}"))?;

    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_issuer(&[OIDC_ISSUER]);
    validation.set_audience(&[expected_client_id]);

    let token_data =
        decode::<IdClaims>(id_token, &key, &validation).map_err(|err| format!("id_token verification failed: {err}"))?;
    if token_data.claims.iss != OIDC_ISSUER {
        return Err("id_token iss mismatch".into());
    }
    if token_data.claims.nonce.as_deref() != Some(expected_nonce) {
        return Err("id_token nonce mismatch".into());
    }
    // Check aud also logged safely.
    let _ = (&token_data.claims.aud, token_data.claims.exp);
    // Return redacted confirmation (never return email/raw sub to logs).
    Ok(format!("verified(sub_len={})", token_data.claims.sub.len()))
}

fn read_callback(listener: &TcpListener) -> Result<BTreeMap<String, String>, String> {
    let (mut stream, _) = listener
        .accept()
        .map_err(|e| format!("callback accept failed: {e}"))?;
    let mut buf = [0u8; 8192];
    let n = stream
        .read(&mut buf)
        .map_err(|e| format!("callback read failed: {e}"))?;
    let req = String::from_utf8_lossy(&buf[..n]);
    let first_line = req.lines().next().ok_or("empty HTTP callback request")?;
    let target = first_line
        .split_whitespace()
        .nth(1)
        .ok_or("malformed HTTP request line")?;

    let parsed = Url::parse(&format!("http://127.0.0.1{target}"))
        .map_err(|e| format!("failed to parse callback URI: {e}"))?;
    let params: BTreeMap<String, String> = parsed
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();

    let body = if params.contains_key("error") {
        "<html><body><h1>Authorization failed</h1><p>You may close this tab.</p></body></html>"
    } else {
        "<html><body><h1>Sign in complete</h1><p>Return to your terminal. You may close this tab.</p></body></html>"
    };
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
    Ok(params)
}

fn cmd_login(port: u16) -> Result<(), String> {
    let mut state = load_state()?;
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| format!("failed to bind 127.0.0.1:{port}: {e}"))?;
    let bound_port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect_uri = format!("http://127.0.0.1:{bound_port}/auth/callback");

    let (pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();
    let csrf_state = CsrfToken::new_random();
    let nonce = URL_SAFE_NO_PAD.encode(Uuid::new_v4().as_bytes());

    let mut auth_url = Url::parse(AUTH_URL).map_err(|e| e.to_string())?;
    {
        let mut q = auth_url.query_pairs_mut();
        if let Some(ref cid) = state.issued_client_id {
            q.append_pair("client_id", cid);
            q.append_pair("prompt", "consent");
        } else {
            q.append_pair("client_id", DYNAMIC_CLIENT_ID);
            q.append_pair("agent_name_hint", AGENT_NAME_HINT);
        }
        q.append_pair("ext_agent_host_id", &state.ext_agent_host_id);
        q.append_pair("response_type", "code");
        q.append_pair("redirect_uri", &redirect_uri);
        q.append_pair("scope", SCOPES);
        q.append_pair("resource", RESOURCE);
        q.append_pair("state", csrf_state.secret());
        q.append_pair("nonce", &nonce);
        q.append_pair("code_challenge_method", "S256");
        q.append_pair("code_challenge", pkce_challenge.as_str());
    }

    // Persist host_id before user starts browser flow.
    save_state_atomic(&state)?;

    println!("Listening for loopback OAuth callback on: {redirect_uri}");
    println!("Open this URL in your browser to authorize (you are using your ChatGPT plan):");
    println!("\n{auth_url}\n");
    println!("Usage dashboard: https://chatgpt.com/settings/usage");
    println!("Waiting for callback...");

    let params = read_callback(&listener)?;
    if let Some(err) = params.get("error") {
        let desc = params.get("error_description").map(String::as_str).unwrap_or("");
        return Err(format!("OAuth error: {err} ({desc})"));
    }
    if params.get("state").map(String::as_str) != Some(csrf_state.secret().as_str()) {
        return Err("OAuth state mismatch (CSRF check failed)".into());
    }
    let code = params
        .get("code")
        .ok_or("callback missing authorization code")?;
    let issued_client_id = params
        .get("client_id")
        .cloned()
        .or_else(|| state.issued_client_id.clone())
        .ok_or("callback missing issued client_id")?;

    let client = http_client()?;
    let token_resp = client
        .post(TOKEN_URL)
        .form(&[
            ("grant_type", "authorization_code"),
            ("client_id", issued_client_id.as_str()),
            ("code", code.as_str()),
            ("code_verifier", pkce_verifier.secret().as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("resource", RESOURCE),
        ])
        .send()
        .map_err(|e| format!("token exchange request failed: {e}"))?;

    let status = token_resp.status();
    let body: Value = token_resp
        .json()
        .map_err(|e| format!("token exchange invalid JSON (status {status}): {e}"))?;
    if !status.is_success() {
        return Err(format!("token exchange failed ({status}): {body}"));
    }

    // Print redacted key schema (never values of tokens!).
    let keys: Vec<&String> = body
        .as_object()
        .map(|m| m.keys().collect())
        .unwrap_or_default();
    println!("[token response keys] {keys:?}");
    println!(
        "[earliest_refresh_at] {:?}",
        body.get("earliest_refresh_at")
    );
    println!("[expires_in] {:?}", body.get("expires_in"));

    let granted_scope = body
        .get("scope")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    println!("[granted scope] {granted_scope}");
    let has_direct = granted_scope
        .split_whitespace()
        .any(|s| s == REQUIRED_SCOPE);
    if !has_direct {
        return Err(format!(
            "missing required scope '{REQUIRED_SCOPE}' in grant (user may have declined plan usage)"
        ));
    }

    let id_token = body
        .get("id_token")
        .and_then(|v| v.as_str())
        .ok_or("token response missing id_token")?;
    let id_check = verify_id_token(&client, id_token, &issued_client_id, &nonce)?;
    println!("[id_token] {id_check}");

    state.issued_client_id = Some(issued_client_id);
    state.access_token = body.get("access_token").and_then(|v| v.as_str()).map(str::to_string);
    state.refresh_token = body.get("refresh_token").and_then(|v| v.as_str()).map(str::to_string);
    state.id_token = Some(id_token.to_string());
    state.scope = Some(granted_scope);
    state.expires_in = body.get("expires_in").and_then(|v| v.as_u64());
    state.earliest_refresh_at = body.get("earliest_refresh_at").cloned();
    state.obtained_at_unix = Some(now_unix());

    save_state_atomic(&state)?;
    println!(
        "Saved credentials atomically (mode 0600) to {}",
        state_path().display()
    );
    Ok(())
}

fn require_token() -> Result<(StoredState, String), String> {
    let state = load_state()?;
    let tok = state
        .access_token
        .clone()
        .ok_or("not logged in; run `login` first")?;
    let scope = state.scope.as_deref().unwrap_or("");
    if !scope.split_whitespace().any(|s| s == REQUIRED_SCOPE) {
        return Err(format!("saved grant lacks {REQUIRED_SCOPE}"));
    }
    Ok((state, tok))
}

fn print_non_secret_headers(label: &str, headers: &HeaderMap) {
    let mut interesting = Vec::new();
    for (k, v) in headers {
        let name = k.as_str().to_ascii_lowercase();
        if name.starts_with("x-ratelimit")
            || name.starts_with("openai")
            || name == "retry-after"
            || name == "content-type"
            || name == "cache-control"
            || name == "etag"
            || name == "date"
        {
            interesting.push(format!("{name}: {}", v.to_str().unwrap_or("<bin>")));
        }
    }
    println!("[{label} headers] {}", interesting.join(" | "));
}

fn cmd_models() -> Result<(), String> {
    let (_state, token) = require_token()?;
    let client = http_client()?;
    let resp = client
        .get(MODELS_URL)
        .bearer_auth(&token)
        .send()
        .map_err(|e| format!("GET /v1/models failed: {e}"))?;
    let status = resp.status();
    print_non_secret_headers("models", resp.headers());
    let body: Value = resp
        .json()
        .map_err(|e| format!("models JSON parse failed (status {status}): {e}"))?;
    if !status.is_success() {
        return Err(format!("GET /v1/models failed ({status}): {body}"));
    }
    let top_keys: Vec<&String> = body.as_object().map(|m| m.keys().collect()).unwrap_or_default();
    println!("[models top keys] {top_keys:?}");

    if let Some(arr) = body.get("models").and_then(|v| v.as_array()) {
        let mut visible = Vec::new();
        let mut hidden = 0usize;
        for m in arr {
            let vis = m.get("visibility").and_then(|v| v.as_str()).unwrap_or("");
            if vis == "list" {
                let slug = m.get("slug").and_then(|v| v.as_str()).unwrap_or("?");
                let name = m.get("display_name").and_then(|v| v.as_str()).unwrap_or("?");
                visible.push((slug.to_string(), name.to_string()));
            } else {
                hidden += 1;
            }
        }
        println!("[visible models] ({} listed, {hidden} hidden)", visible.len());
        for (slug, name) in &visible {
            println!("  {slug:24} {name}");
        }
        if let Some(first) = arr.first().and_then(|v| v.as_object()) {
            let item_keys: Vec<&String> = first.keys().collect();
            println!("[sample model keys] {item_keys:?}");
        }
    } else if let Some(arr) = body.get("data").and_then(|v| v.as_array()) {
        println!("[classic data[] schema] {} items", arr.len());
        for m in arr {
            println!("  {}", m.get("id").and_then(|v| v.as_str()).unwrap_or("?"));
        }
    } else {
        println!("[raw models structure] {body}");
    }
    Ok(())
}

struct StreamOutcome {
    event_types: Vec<String>,
    text: String,
    function_calls: Vec<(String, String, String)>, // (call_id, name, arguments_json)
    usage: Option<Value>,
    completed: bool,
    raw_output_items: Vec<Value>,
}

fn run_responses_sse(client: &Client, token: &str, payload: &Value, label: &str) -> Result<StreamOutcome, String> {
    let resp = client
        .post(RESPONSES_URL)
        .bearer_auth(token)
        .json(payload)
        .send()
        .map_err(|e| format!("POST /v1/responses failed: {e}"))?;
    let status = resp.status();
    print_non_secret_headers(label, resp.headers());
    if !status.is_success() {
        let text = resp.text().unwrap_or_default();
        return Err(format!("Responses HTTP {status}: {text}"));
    }

    let reader = BufReader::new(resp);
    let mut current_event: Option<String> = None;
    let mut data_buf = String::new();
    let mut outcome = StreamOutcome {
        event_types: Vec::new(),
        text: String::new(),
        function_calls: Vec::new(),
        usage: None,
        completed: false,
        raw_output_items: Vec::new(),
    };

    for line_res in reader.lines() {
        let line = line_res.map_err(|e| format!("SSE read error: {e}"))?;
        if let Some(ev) = line.strip_prefix("event:") {
            current_event = Some(ev.trim().to_string());
        } else if let Some(d) = line.strip_prefix("data:") {
            if !data_buf.is_empty() {
                data_buf.push('\n');
            }
            data_buf.push_str(d.trim());
        } else if line.is_empty() && !data_buf.is_empty() {
            let raw = std::mem::take(&mut data_buf);
            let ev_name = current_event.take().unwrap_or_default();
            if raw == "[DONE]" {
                continue;
            }
            let val: Value = match serde_json::from_str(&raw) {
                Ok(v) => v,
                Err(_) => continue,
            };
            let t = val
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or(&ev_name)
                .to_string();
            if !outcome.event_types.contains(&t) {
                outcome.event_types.push(t.clone());
            }

            match t.as_str() {
                "response.output_text.delta" => {
                    if let Some(delta) = val.get("delta").and_then(|v| v.as_str()) {
                        outcome.text.push_str(delta);
                        print!("{delta}");
                        let _ = std::io::stdout().flush();
                    }
                }
                "response.output_item.done" => {
                    if let Some(item) = val.get("item") {
                        outcome.raw_output_items.push(item.clone());
                        if item.get("type").and_then(|v| v.as_str()) == Some("function_call") {
                            let call_id = item.get("call_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let args = item.get("arguments").and_then(|v| v.as_str()).unwrap_or("{}").to_string();
                            outcome.function_calls.push((call_id, name, args));
                        }
                    }
                }
                "response.completed" => {
                    outcome.completed = true;
                    outcome.usage = val.get("response").and_then(|r| r.get("usage")).cloned();
                }
                "response.failed" => {
                    let err = val.get("response").and_then(|r| r.get("error")).cloned().unwrap_or(val);
                    return Err(format!("stream failed mid-flight: {err}"));
                }
                "response.incomplete" => {
                    let reason = val.get("response").and_then(|r| r.get("incomplete_details")).cloned().unwrap_or(Value::Null);
                    return Err(format!("stream incomplete: {reason}"));
                }
                _ => {}
            }
        }
    }

    if !outcome.completed {
        return Err("SSE stream ended without terminal response.completed".into());
    }
    Ok(outcome)
}

fn build_tool_fields(schema_mode: &str) -> (Option<Value>, Option<Value>) {
    let fn_tool = json!({
        "type": "function",
        "name": "add_integers",
        "description": "Add two integers and return their exact sum.",
        "parameters": {
            "type": "object",
            "properties": {
                "a": { "type": "integer" },
                "b": { "type": "integer" }
            },
            "required": ["a", "b"],
            "additionalProperties": false
        },
        "strict": true
    });

    match schema_mode {
        "flat" => (Some(json!([fn_tool])), None),
        "namespaced" => (
            Some(json!([{
                "type": "namespace",
                "name": "math",
                "description": "Harmless deterministic math helpers",
                "tools": [fn_tool]
            }])),
            None,
        ),
        "additional_tools" => (
            None,
            Some(json!({
                "type": "additional_tools",
                "tools": [fn_tool]
            })),
        ),
        _ => (Some(json!([fn_tool])), None),
    }
}

fn cmd_infer(model: &str, schema_mode: &str) -> Result<(), String> {
    let (_state, token) = require_token()?;
    let client = http_client()?;
    println!("Using ChatGPT plan via SIWC (model={model}, tool_schema={schema_mode}).");
    println!("Manage usage: https://chatgpt.com/settings/usage");

    let (top_tools, extra_input_item) = build_tool_fields(schema_mode);
    let mut input = Vec::new();
    if let Some(item) = extra_input_item {
        input.push(item);
    }
    input.push(json!({
        "type": "message",
        "role": "user",
        "content": [{
            "type": "input_text",
            "text": "Use the add_integers tool to compute 17 + 25, then reply with the final result."
        }]
    }));

    let mut payload = json!({
        "model": model,
        "instructions": "You are a concise test assistant. Always call add_integers for addition.",
        "input": input,
        "store": false,
        "stream": true
    });
    if let Some(tools) = top_tools {
        payload["tools"] = tools;
    }

    println!("\n[turn 1] model -> tool_call...");
    let t1 = run_responses_sse(&client, &token, &payload, "turn1")?;
    println!("\n[turn 1 events] {:?}", t1.event_types);
    println!("[turn 1 usage] {:?}", t1.usage);
    if t1.function_calls.is_empty() {
        return Err(format!(
            "model did not emit add_integers function call; text={:?}",
            t1.text
        ));
    }

    let (call_id, fn_name, args_raw) = &t1.function_calls[0];
    println!("[turn 1 tool_call] name={fn_name} call_id={call_id} args={args_raw}");
    if fn_name != "add_integers" && !fn_name.ends_with("add_integers") {
        return Err(format!("unexpected tool name: {fn_name}"));
    }
    let parsed_args: Value = serde_json::from_str(args_raw)
        .map_err(|e| format!("invalid tool arguments JSON: {e}"))?;
    let a = parsed_args.get("a").and_then(|v| v.as_i64()).ok_or("missing integer arg a")?;
    let b = parsed_args.get("b").and_then(|v| v.as_i64()).ok_or("missing integer arg b")?;
    let sum = a + b;
    println!("[local tool exec] add_integers({a}, {b}) = {sum}");

    // Stateless replay (store: false): append model output items + function_call_output.
    for item in t1.raw_output_items {
        input.push(item);
    }
    input.push(json!({
        "type": "function_call_output",
        "call_id": call_id,
        "output": json!({ "sum": sum }).to_string()
    }));

    let mut payload2 = json!({
        "model": model,
        "instructions": "You are a concise test assistant. Report the tool result clearly.",
        "input": input,
        "store": false,
        "stream": true
    });
    if let Some(tools) = payload.get("tools") {
        payload2["tools"] = tools.clone();
    }

    println!("\n[turn 2] observation -> final response...");
    let t2 = run_responses_sse(&client, &token, &payload2, "turn2")?;
    println!("\n[turn 2 events] {:?}", t2.event_types);
    println!("[turn 2 usage] {:?}", t2.usage);
    println!(
        "[round-trip check] contains {} = {}",
        sum,
        t2.text.contains(&sum.to_string())
    );
    Ok(())
}

fn cmd_refresh() -> Result<(), String> {
    let mut state = load_state()?;
    let cid = state.issued_client_id.clone().ok_or("missing issued_client_id")?;
    let rt = state.refresh_token.clone().ok_or("missing refresh_token")?;
    let client = http_client()?;
    let resp = client
        .post(TOKEN_URL)
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", cid.as_str()),
            ("refresh_token", rt.as_str()),
            ("resource", RESOURCE),
        ])
        .send()
        .map_err(|e| format!("refresh request failed: {e}"))?;
    let status = resp.status();
    let body: Value = resp
        .json()
        .map_err(|e| format!("refresh invalid JSON (status {status}): {e}"))?;
    if !status.is_success() {
        return Err(format!("refresh failed ({status}): {body}"));
    }
    let rotated = body.get("refresh_token").and_then(|v| v.as_str()).is_some_and(|n| n != rt);
    state.access_token = body.get("access_token").and_then(|v| v.as_str()).map(str::to_string);
    if let Some(new_rt) = body.get("refresh_token").and_then(|v| v.as_str()) {
        state.refresh_token = Some(new_rt.to_string());
    }
    state.earliest_refresh_at = body.get("earliest_refresh_at").cloned();
    state.expires_in = body.get("expires_in").and_then(|v| v.as_u64());
    state.obtained_at_unix = Some(now_unix());
    save_state_atomic(&state)?;
    println!("[refresh ok] rotated={rotated} expires_in={:?} earliest_refresh_at={:?}", state.expires_in, state.earliest_refresh_at);
    Ok(())
}

fn cmd_revoke() -> Result<(), String> {
    let state = load_state()?;
    let cid = state.issued_client_id.ok_or("missing issued_client_id")?;
    let rt = state.refresh_token.ok_or("missing refresh_token")?;
    let client = http_client()?;
    let resp = client
        .post(REVOKE_URL)
        .form(&[
            ("token", rt.as_str()),
            ("token_type_hint", "refresh_token"),
            ("client_id", cid.as_str()),
        ])
        .send()
        .map_err(|e| format!("revoke request failed: {e}"))?;
    println!("[revoke] HTTP {}", resp.status());
    if Path::new(&state_path()).exists() {
        fs::remove_file(state_path()).map_err(|e| e.to_string())?;
        println!("[revoke] removed {}", state_path().display());
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("help");
    let res = match cmd {
        "login" => {
            let port = args
                .windows(2)
                .find(|w| w[0] == "--port")
                .and_then(|w| w[1].parse::<u16>().ok())
                .unwrap_or(1455);
            cmd_login(port)
        }
        "models" => cmd_models(),
        "infer" => {
            let model = args
                .windows(2)
                .find(|w| w[0] == "--model")
                .map(|w| w[1].as_str())
                .unwrap_or("gpt-6-luna");
            let schema_mode = args
                .windows(2)
                .find(|w| w[0] == "--tool-schema")
                .map(|w| w[1].as_str())
                .unwrap_or("flat");
            cmd_infer(model, schema_mode)
        }
        "refresh" => cmd_refresh(),
        "revoke" => cmd_revoke(),
        _ => {
            println!("Usage: openai-siwc-spike <command>");
            println!("  login [--port 1455]                  Official SIWC dynamic OAuth + PKCE login (0 inference)");
            println!("  models                               Account-specific GET /v1/models (0 inference)");
            println!("  infer [--model gpt-6-luna] [--tool-schema flat|namespaced|additional_tools]");
            println!("                                       Streamed Responses API + add_integers tool round-trip");
            println!("  refresh                              Rotate refresh token atomically");
            println!("  revoke                               Revoke session and delete local state");
            Ok(())
        }
    };
    if let Err(e) = res {
        eprintln!("ERROR: {e}");
        std::process::exit(1);
    }
}
