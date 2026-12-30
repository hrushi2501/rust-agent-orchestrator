# Spike Plan: S07 — Multi-Account Isolation, Headless Secrets, OS Sandbox & SQLite WAL Ledger

- **Status:** Planned (**NOT executed** — Phase 0 is research-only)
- **Execution Order:** **#1 (Part A — zero cost, zero provider calls!)** and **#8 (Part B — live dual-account CLI checks after provider spikes)**
- **Track:** R01 (Isolation, Secret Storage, Headless Linux) / R02 (Atomic SQLite Reservation Ledger)
- **Scope Consolidation:** Unifies cross-provider architecture spikes (`account-isolation` provisional `S09`/`S10`), Google `agy` isolation checks, and Anthropic `CLAUDE_CONFIG_DIR` isolation checks into one clean `S07` plan (eliminating earlier `S07`/`S08` numbering overlaps).

## 1. Objective

1. **Part A (Zero-cost, offline on target headless Linux laptop):** Probe host OS security/durability capabilities; verify headless encrypted vault (`age`/AEAD + optional `systemd-creds`) + `PR_SET_DUMPABLE=0`; stress-test RFC 9700 §4.14 single-flight refresh-token rotation locking; verify `bwrap`/Landlock + `git worktree` hook isolation + `systemd-run --user` orphan cleanup; and benchmark SQLite WAL `BEGIN IMMEDIATE` vs `BEGIN DEFERRED`, `synchronous=FULL` vs `NORMAL`, `SIGKILL` lease recovery, `Retry-After` clock skew, and `auth_epoch` logout fencing.
2. **Part B (Live dual-account isolation, user-authorized accounts only — never for limit evasion):** Verify whether `agy` fallback OAuth tokens, `claude` (`CLAUDE_CONFIG_DIR` vs `~/.config/anthropic`), and OpenAI SIWC/Codex (`CODEX_HOME`) stay strictly isolated when two distinct accounts execute concurrently.

## 2. Assumptions Being Tested

- **A04** — Multiple Google accounts run concurrently with isolated credentials.
- **A07** — Headless Linux secret storage safely isolates per-account tokens without desktop keyring.
- **A13** — Local SQLite ledger strictly enforces local reservations (`C`/`G`) despite inability to prevent global overshoot.
- **A14** — Explicit-only account binding (zero automatic rotation).
- **A17** — `CLAUDE_CONFIG_DIR` vs keyless Console `~/.config/anthropic` isolation.
- **A18** — External OS sandboxing compensating for `agy` fail-open hooks / silent `--sandbox` disable.
- **A19** — `git worktree` is NOT a sandbox (verify `bwrap`/Landlock masking `.git/hooks`).
- **A20** — Target headless Linux laptop hardware/OS capability baseline.

## 3. Official Documentation

- RFC 9700 §4.14: `https://www.rfc-editor.org/rfc/rfc9700`
- `systemd-creds(1)`: `https://www.freedesktop.org/software/systemd/man/latest/systemd-creds.html`
- `age` spec: `https://c2sp.org/age`
- Linux `prctl(2)` / Landlock / `bubblewrap`: `https://man7.org/linux/man-pages/man2/prctl.2.html` , `https://docs.kernel.org/userspace-api/landlock.html` , `https://github.com/containers/bubblewrap`
- SQLite WAL / transactions / corruption: `https://www.sqlite.org/wal.html` , `https://www.sqlite.org/lang_transaction.html` , `https://www.sqlite.org/howtocorrupt.html`
- Git worktree: `https://git-scm.com/docs/git-worktree`
- Worker reports: [account-isolation/research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/account-isolation/research.md) , [google/research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/google/research.md) , [anthropic/research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/anthropic/research.md) , [openai/research.md](file:///Users/hrushi.2501/Desktop/HB/Projects/harness/research/spikes/openai/research.md)

## 4. Prerequisites

- Access to the **actual target headless Linux laptop** (broken display, over SSH).
- Standard Linux utilities (`uname`, `systemctl`, `swapon`, `df`, `strace`, `unshare`, optional `bwrap`, `sqlite3`, `python3` or throwaway script — **no root Cargo workspace**).
- For **Part B only**: two legitimate user accounts (e.g., personal + work, or test API key + subscription) explicitly authorized by the user.

## 5. Required User Participation

- **Part A:** Run (or authorize running) read-only host probe commands on the target laptop; decide desired reboot-unseal UX (passphrase via SSH vs `systemd-creds`/TPM2 vs LUKS-only).
- **Part B:** Explicitly perform interactive login for Slot 1 & Slot 2 (only for providers where dual-account isolation is actually desired in V1).

## 6. Minimal Experimental Procedure

### Part A — Offline / Mock / Zero Provider Calls ($0)

1. **Host capability probe (`A20`):** Collect `uname -a`, `systemctl --version`, TPM2 presence (`/dev/tpmrm0`), D-Bus session bus status (with/without `loginctl enable-linger`), `/proc/sys/kernel/keys/{maxkeys,maxbytes}`, Landlock ABI version, `bwrap` / unprivileged userns test, `swapon --show` (encrypted vs unencrypted), and root FS type (`ext4`/`btrfs`/`f2fs`; confirm NOT NFS/SMB).
2. **Headless secret vault prototype (`A07`):** Test `0700` dir / `0600` encrypted vault (`age` or AEAD) + optional `systemd-creds` KEK unseal across reboot/no-GUI session. Confirm `prctl(PR_SET_DUMPABLE, 0)` suppresses core dumps of dummy sentinel bytes.
3. **RFC 9700 §4.14 single-flight refresh race:** Run a local mock HTTP token server that revokes the entire token family on reused refresh tokens. Launch 20 concurrent workers across 2 processes racing to refresh → verify `flock` + `token_generation` CAS emits **exactly 1** refresh call and zero revocations. Simulate crash-after-rotate → verify recovery transitions to `NeedsReauth`.
4. **OS sandbox & worktree boundary (`A19`, Scenario I):** Wrap a dummy subprocess targeting a `git worktree` with `bwrap` and/or Landlock, `env_clear()`, isolated `HOME`/`XDG_*`/`TMPDIR`, `GIT_CONFIG_NOSYSTEM=1`, `GIT_TERMINAL_PROMPT=0`, and dummy canary `OPENAI_API_KEY`/`ANTHROPIC_API_KEY`/`GEMINI_API_KEY` in parent env. Confirm: (a) canary env vars are absent, (b) host `~/.codex`, `~/.config`, `.git/hooks`, sibling worktree, and sibling runtime dir are unreadable/unwritable, (c) `systemd-run --user` kills orphaned grandchild processes cleanly before releasing concurrency slots.
5. **SQLite WAL reservation & recovery benchmark (`A13`, Scenarios C/F/G):**
   - Spawn N concurrent tasks acquiring `cap=2` slots (Scenario C) and finite local token budgets (Scenario G) using `WAL` + `BEGIN IMMEDIATE` + `busy_timeout`; assert **0 oversubscriptions**. Benchmark `synchronous=FULL` vs `NORMAL` latency on the actual laptop disk.
   - Deliberately reproduce `BEGIN DEFERRED` read→write upgrade failing immediately with `SQLITE_BUSY` despite `busy_timeout=5000`.
   - `SIGKILL` worker while reservation is `Held` → verify slot releases ONLY after cgroup death check and consumable budget hold moves to `Unknown` (never `0`).
   - Simulate `429 Retry-After` (integer + HTTP-date with `±60s` clock skew) + restart mid-pause → verify zero dispatches before deadline and `Date`-header skew detection.
   - Bump `auth_epoch` mid-flight → verify stale refresh tokens are discarded and queued tasks stop fail-safe without switching accounts/billing modes.

### Part B — Live Multi-Account CLI Checks (Minimal Quota)

6. **Google `agy` isolation (`A04`, `A07`):** Without D-Bus, locate `agy`'s fallback OAuth token file path, ownership, permissions (`0600`?), and whether plaintext or encrypted (redact contents!). Test two isolated `HOME` + `XDG_CONFIG_HOME` dirs + `DBUS_SESSION_BUS_ADDRESS=""` + `AGY_CLI_DISABLE_AUTO_UPDATE=true` running `agy login --status` & `agy models` simultaneously (use `strace -f -e trace=openat,connect` or canary files to detect collisions). Fall back to testing separate Linux UIDs if `HOME` leaks any path. Repeat with `agy acp`.
7. **Anthropic `claude` isolation (`A17`):** Test two distinct `CLAUDE_CONFIG_DIR` dirs running `claude auth status` + concurrent minimal `-p` calls (confirm zero lock errors, no `~/.claude.json` cross-talk, `--resume` across mismatched accounts fails without `--allow-account-switch`). Optionally test whether `XDG_CONFIG_HOME` isolates `~/.config/anthropic` keyless Console profiles.
8. **OpenAI SIWC isolation:** Register two legitimate accounts/workspaces using the same `ext_agent_host_id` and separate `0600` records/locks; verify distinct issued `client_id`s, independent `GET /v1/models`, and revoking one leaves the other valid.

## 7. Expected Resource Consumption

- **Part A:** **0 inference tokens / $0**, minimal disk/CPU (< 50 MB temp scratch).
- **Part B:** Near-zero (mostly `auth status` / `models` / `login --status`; at most 2 trivial calls per CLI if verifying live concurrency).
- **Time:** Part A ~45–60 min; Part B ~30–45 min.

## 8. Success Criteria

- Complete target-laptop capability matrix (`systemd`, TPM2, D-Bus, keyutils quota, Landlock ABI, `bwrap`/userns, swap, FS).
- Zero token-family revocations under 20-way mock refresh race.
- Verified sandbox blocks host canary files, `.git/hooks`, sibling worktrees, and paid-API env leaks; verified cgroup kill prevents orphan grandchildren.
- Zero SQLite oversubscriptions under `BEGIN IMMEDIATE`; `synchronous=FULL` vs `NORMAL` latency recorded.
- Conclusive answer on `agy` fallback token file security & concurrent multi-account isolation (`HOME` vs separate Linux UIDs vs single-account V1).

## 9. Failure Scenarios

- **No TPM2 / `systemd < 250`:** Rely on `age` passphrase vault (SSH unlock on reboot) or LUKS + `0700`/`0600` file (explicitly documenting unattended-reboot trade-off).
- **Unprivileged userns blocked by AppArmor/kernel:** Test Landlock fallback; if unavailable too, downgrade Scenario **I** explicitly to `BEST-EFFORT` for same-UID CLIs (or require separate Linux UIDs).
- **`agy` ignores `HOME`/`XDG_CONFIG_HOME`:** Must use separate Linux OS UIDs or limit V1 to one active Google subscription per host.
- **`synchronous=FULL` too slow on old HDD/eMMC:** Evaluate `NORMAL` + mandatory boot-time reconciliation of active holds to `Unknown`.

## 10. Security Considerations

- Redact all tokens, file contents, emails, UIDs, and usernames before committing logs.
- Never place SQLite DB on NFS/SMB; never share SQLite FD across `fork()`.
- **Never** use multi-account isolation to evade provider rate limits (`A14`).

## 11. Cleanup Procedure

- Delete all mock vaults, canary files, temp worktrees, test SQLite DBs, and `strace` logs.
- Revoke/logout any temporary test registrations created exclusively for Part B.
- Verify no lingering transient `systemd-run --user` units or mock HTTP listeners remain.

## 12. Expected Architecture Impact

- Locks down the concrete headless Linux secret-storage design (`A07`), sandbox backend (`bwrap` vs Landlock vs separate UIDs), process-tree teardown mechanism (`systemd-run --user` vs `setpgid`), SQLite durability pragma (`FULL` vs `NORMAL`), and multi-account support scope for OpenAI/Google/Anthropic (`A04`, `A17`, Scenarios **C/D/G/I**).

## 13. Alternative Approach if Unsuccessful

- If same-UID sandboxing is unavailable on the target laptop, isolate external CLI accounts via dedicated Linux user accounts (`sudo -u` / per-user systemd units) or scope V1 multi-account concurrency to native HTTP adapters (SIWC / API keys) plus a single active CLI subscription per provider.
