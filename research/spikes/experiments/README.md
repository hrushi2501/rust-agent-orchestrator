# Phase 0 Prototype Experiments

Standalone Rust 2024 prototypes (isolated from any root workspace). Local tokens live under `.state/` and are gitignored.

## 1. OpenAI SIWC Native Prototype (`openai-siwc/`)

Direct `POST https://api.openai.com/v1/responses` (`store: false`, `stream: true`) using official Sign in with ChatGPT dynamic registration + PKCE (`S256`) + JWKS `RS256` ID-token verification. Never reads `~/.codex/auth.json` or `OPENAI_API_KEY`.

```sh
cd research/spikes/experiments/openai-siwc
cargo run -- login --port 1455                                     # 0 inference tokens; browser consent
cargo run -- models                                                # 0 inference tokens; account-specific list
cargo run -- infer --model gpt-6-luna --tool-schema flat           # tiny 2-turn add_integers(17, 25) test
# If flat tools return 400, retry with:
# cargo run -- infer --model gpt-6-luna --tool-schema namespaced
# cargo run -- infer --model gpt-6-luna --tool-schema additional_tools
cargo run -- refresh                                               # rotate refresh token atomically (0600)
cargo run -- revoke                                                # revoke session & delete .state/
```

Before running `login`, verify credit overages are **OFF** and the app weekly cap is `< 100%` at `https://chatgpt.com/settings/usage`.

## 2. Antigravity ACP Prototype (`antigravity-acp/`)

Drives unmodified `agy acp --stdio --sandbox --disable-telemetry --process-per-session` inside a temporary read-only (`0555`/`0444`) workspace with paid-API env vars stripped.

```sh
cd research/spikes/experiments/antigravity-acp
cargo run                                                          # full read-only task + clean close
cargo run -- --cancel-test                                         # optional session/cancel verification
```
