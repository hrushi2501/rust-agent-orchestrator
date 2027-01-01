# Bifrost

Bifrost is a local Rust orchestrator for coding agents. You choose who writes the regression test and who repairs the code. Bifrost passes the failing test between them and independently checks the proposed fix against a pinned Git revision.

The [Rust 2024 prototype](research/spikes/experiments/handoff/) runs Antigravity through ACP and Codex through app-server. It runs one worker at a time. The [Lean 4 model](formal/) describes scheduling and permission rules for a future runtime.

[Quick start](#quick-start) · [How a run works](#how-a-run-works) · [Results](#results) · [Live comparison](#live-comparison) · [Roadmap](#roadmap)

## Quick start

Use macOS or Linux with Git, rustup, a stable Rust toolchain supporting edition 2024, and `ps`. Run these commands from the repository root. The standalone crate is called `handoff`.

```sh
cd research/spikes/experiments/handoff
cargo test --locked
cargo build --locked
target/debug/handoff compare --help
```

### Check the plan without calling a model

The runner needs local Git history for the exact revisions in the [case definitions](research/spikes/experiments/handoff/src/compare/cases.rs). Use fresh public clones. A shallow clone of the latest release may omit the required commits.

```sh
fixtures=$(mktemp -d)
git clone --no-checkout https://github.com/rapidfuzz/strsim-rs.git "$fixtures/strsim"
git clone --no-checkout https://github.com/tailhook/humantime.git "$fixtures/humantime"
repos="strsim-rs=$fixtures/strsim,humantime=$fixtures/humantime"
target/debug/handoff compare dry-run --repos "$repos" --cases dice,carry --out "$fixtures/plan"
```

Read `plan/dry-run.json` for the eight planned combinations, revision hashes, role assignments and allowed paths. The dry run checks out the revisions and checks whether the test writer's prompt contains the expected source path or control assertion.

### Replay two historical bugs offline

Replay uses prepared edits to exercise the same Git and verification steps without agent credentials. The verifier needs macOS `sandbox-exec` or Linux Bubblewrap with working user namespaces. Run from a terminal where the sandbox and process sampling are available.

Prime the Cargo cache for humantime's test dependencies once. This fetch uses the network. The subsequent test commands use offline Cargo.

```sh
git -C "$fixtures/humantime" checkout --detach fc092817fa8689298eaac28ff49bd8bede4ff605
cargo fetch --manifest-path "$fixtures/humantime/Cargo.toml"
target/debug/handoff compare replay --repos "$repos" --cases dice,carry --out "$fixtures/replay"
cat "$fixtures/replay/summary.json"
```

Expect two accepted runs. Use a fresh output directory for each run. If a run fails, check `stage_failed` and `error` in the summary, then inspect the corresponding logs. Missing cached dependencies, denied sandbox startup and unavailable RSS samples can stop verification.

## How a run works

For `dice`, the original Sørensen–Dice implementation counts UTF-8 bytes when calculating the score. Two three-character strings with one shared bigram should score 0.5 even when a character takes multiple bytes.

1. **Pin the code.** Create separate Git worktrees with independent object stores for the test writer, baseline check, repairer and final verifier.
2. **Reproduce the bug.** The first agent gets the issue and writes a regression test under `tests/`. Capture tracked and new files. Reject changes outside the allowed zone, symlinks, binaries, mode changes and protected files such as manifests and build scripts.
3. **Prove the failure.** Apply the test patch to the baseline and run the regression. The verifier checks for the expected failing test and panic. A compilation error stops the handoff.
4. **Repair the code.** Apply the verified test to a separate worktree. The repairer receives the issue, test patch and up to 4 KiB of failure output. It edits `src/` without receiving the first conversation. The runner checks the fix against the repair worktree's starting revision.
5. **Verify independently.** Apply both patches to a fresh checkout. Add a separate control test and run the suite. Acceptance requires the regression and control to pass along with the existing tests. Review the patches before using them.

Each run writes `test.patch`, `fix.patch`, `red.log` and `green.log` as it reaches those stages. The batch summary records elapsed time, sampled memory, changed paths and failures. See the [runner](research/spikes/experiments/handoff/src/compare/mod.rs), [diff policy](research/spikes/experiments/handoff/src/compare/diff.rs) and [verifier](research/spikes/experiments/handoff/src/compare/verify.rs).

## Results

| Trial | Evidence | Outcome |
| --- | --- | --- |
| Experiment 1, live on macOS | Antigravity proposed a test case and Codex proposed a substitution. Rust constructed the patches. | Both runs passed all 108 tests after the new test failed on the original code. |
| Experiment 2, offline replay | Prepared file edits for `dice` and `carry` exercised the new diff boundary. | Both accepted. |
| Rust unit tests | Path policy, patch application, protocol permissions and test classification | 27 passed. |

The two [recorded live runs](research/spikes/experiments/handoff/live-results.json) took 31.85 and 25.65 seconds. Sampled process-tree peaks were 1.05 and 1.30 GiB. Tests accounted for the largest peak in the second run. These measurements cover one bug on a Mac. The live file-editing comparison and target Linux measurements remain open.

## Live comparison

Install and sign in to `agy` and `codex` through their own clients. Use disposable public fixtures and a dedicated environment. Live runs can consume subscription quota. Start with one assignment before running the full matrix.

```sh
target/debug/handoff compare live --repos "$repos" --cases dice --modes pair-agy-codex --out "$fixtures/live-dice"
```

| Mode | Test writer | Repairer |
| --- | --- | --- |
| `solo-agy` | Antigravity | Antigravity |
| `solo-codex` | Codex | Codex |
| `pair-agy-codex` | Antigravity | Codex |
| `pair-codex-agy` | Codex | Antigravity |

Each role starts a fresh session, including in solo modes. Omitting `--modes` selects all four. Specify `--cases dice,carry` for calibration. The other three cases are live candidates with no replay fixtures.

The [adapters](research/spikes/experiments/handoff/src/rpc.rs) use separate permission mechanisms. ACP checks permission requests and Codex uses a workspace-write sandbox with network access disabled for tools. Both receive offline Cargo settings, one build job, one test thread and disabled incremental compilation. Model sessions still need network access. Worktrees separate edits, while provider sandbox behavior determines what a worker can access during execution.

The runner monitors process-tree RSS against a 2 GiB threshold. Sampling can miss short spikes. Agent sessions have a 240-second deadline and verification has a 180-second timeout. The verifier runs offline with a read-only checkout and separate writable build directory.

## Roadmap

- **Calibrate live editing.** Run both calibration cases, check permission behavior and measure RSS on the headless Linux laptop.
- **Measure collaboration.** Add four to six multi-file bugs across lightweight Rust crates. Repeat the four assignments on identical revisions. Compare accepted fixes, regressions, elapsed time, peak memory and observable usage against the stronger same-provider baseline.
- **Validate provider access.** Track authentication and entitlement evidence in [R01](research/R01-provider-authentication.md) and quota visibility in [R02](research/R02-quota-observability.md). Shared quota buckets and unobservable internal turns limit what local admission can guarantee. Follow [A21 and the other open assumptions](docs/assumptions.md).
- **Build the CLI after review.** The [TOML example](docs/team.toml) illustrates user-selected roles, an optional lead, explicit inputs and bounded delegation. The planned CLI will manage run history, permissions and local reservations. Account changes require explicit user action.

The [Lean model](formal/README.md) covers dependency ordering, capability inheritance, local budget preservation, owner isolation and terminal states. With the pinned Lean toolchain installed, run `lake build` and `lake exe bifrost-vectors` inside `formal/`. The vectors provide a future conformance check for Rust. The proofs apply to the model.

[Project brief (PDF)](output/pdf/Bifrost-project-brief.pdf) · [Design rationale](research/spikes/R01-harness-or-connector.md) · [Delegation proposal](openspec/changes/allow-bounded-delegation/proposal.md)
