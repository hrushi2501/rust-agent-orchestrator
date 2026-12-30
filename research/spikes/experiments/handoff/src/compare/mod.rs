use crate::{
    BASE, BUG, LIB, Result, check_head, checkout_at, git, rpc, rss,
    rss::{Stage, stage},
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::Instant,
};

mod cases;
mod diff;
mod verify;

use diff::Role;

const MAX_SNIPPET_BYTES: usize = 4096;
const DEFAULT_LIVE_MODES: &[&str] = &[
    "solo-agy",
    "solo-codex",
    "pair-agy-codex",
    "pair-codex-agy",
];
const ALL_CASE_NAMES: &[&str] = &["dice", "single", "transposition", "carry", "zero"];

#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    rev: &'static str,
    path: &'static str,
    issue: &'static str,
    control: &'static str,
}

#[derive(Debug)]
struct Cli {
    kind: RunKind,
    repos: BTreeMap<String, PathBuf>,
    case_names: Vec<String>,
    modes: Vec<String>,
    out_dir: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunKind {
    Replay,
    Live,
    DryRun,
}

impl RunKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Replay => "replay",
            Self::Live => "live",
            Self::DryRun => "dry-run",
        }
    }
}

struct RunContext {
    stage_failed: Option<&'static str>,
    test_patch_bytes: usize,
    fix_patch_bytes: usize,
    repro_files: Vec<String>,
    repair_files: Vec<String>,
}

impl RunContext {
    fn new() -> Self {
        Self {
            stage_failed: None,
            test_patch_bytes: 0,
            fix_patch_bytes: 0,
            repro_files: Vec::new(),
            repair_files: Vec::new(),
        }
    }
}

fn usage() -> &'static str {
    "usage: handoff compare <replay|live|dry-run> --repos <name=path,...> [--cases dice,carry] [--modes solo-agy,solo-codex,pair-agy-codex,pair-codex-agy] [--out <dir>]\n\
     repos: strsim-rs (cases: dice,single,transposition), humantime (cases: carry,zero)\n\
     modes: solo-agy, solo-codex, pair-agy-codex, pair-codex-agy (replay defaults to replay)"
}

fn repo_name(case_name: &str) -> Result<&'static str> {
    match case_name {
        "dice" | "single" | "transposition" => Ok("strsim-rs"),
        "carry" | "zero" => Ok("humantime"),
        other => Err(format!("unknown case: {other}").into()),
    }
}

fn find_case(name: &str) -> Result<Case> {
    cases::CASES
        .iter()
        .copied()
        .find(|c| c.name == name)
        .ok_or_else(|| format!("unknown case: {name}").into())
}

fn mode_agents(mode: &str) -> Result<(&'static str, &'static str)> {
    match mode {
        "solo-agy" => Ok(("agy", "agy")),
        "solo-codex" => Ok(("codex", "codex")),
        "pair-agy-codex" => Ok(("agy", "codex")),
        "pair-codex-agy" => Ok(("codex", "agy")),
        other => Err(format!("unknown mode: {other}").into()),
    }
}

fn parse_csv(val: &str) -> Vec<String> {
    val.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

fn parse_args(args: &[String]) -> Result<Option<Cli>> {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Ok(None);
    }
    let kind = match args[0].as_str() {
        "replay" => RunKind::Replay,
        "live" => RunKind::Live,
        "dry-run" => RunKind::DryRun,
        other => return Err(format!("unknown compare subcommand: {other}\n{}", usage()).into()),
    };
    let mut repos = BTreeMap::new();
    let mut case_names: Option<Vec<String>> = None;
    let mut modes: Option<Vec<String>> = None;
    let mut out_dir: Option<PathBuf> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--repos" => {
                let raw = args.get(i + 1).ok_or("missing value for --repos")?;
                for entry in parse_csv(raw) {
                    let (name, path) = entry
                        .split_once('=')
                        .ok_or_else(|| format!("invalid --repos entry (expected name=path): {entry}"))?;
                    if name.is_empty() || path.is_empty() {
                        return Err(format!("invalid --repos entry: {entry}").into());
                    }
                    repos.insert(name.to_owned(), fs::canonicalize(path)?);
                }
                i += 2;
            }
            "--cases" => {
                let raw = args.get(i + 1).ok_or("missing value for --cases")?;
                case_names = Some(parse_csv(raw));
                i += 2;
            }
            "--modes" => {
                let raw = args.get(i + 1).ok_or("missing value for --modes")?;
                modes = Some(parse_csv(raw));
                i += 2;
            }
            "--out" => {
                let raw = args.get(i + 1).ok_or("missing value for --out")?;
                out_dir = Some(PathBuf::from(raw));
                i += 2;
            }
            other => {
                return Err(format!("unknown flag: {other}\n{}", usage()).into());
            }
        }
    }

    if repos.is_empty() {
        return Err(format!("--repos is required\n{}", usage()).into());
    }

    let case_names = match case_names {
        Some(list) if !list.is_empty() => list,
        Some(_) => return Err("--cases cannot be empty".into()),
        None => match kind {
            RunKind::Replay => vec!["dice".to_owned(), "carry".to_owned()],
            RunKind::Live | RunKind::DryRun => ALL_CASE_NAMES.iter().map(|s| (*s).to_owned()).collect(),
        },
    };
    for name in &case_names {
        let _ = find_case(name)?;
        let needed = repo_name(name)?;
        if !repos.contains_key(needed) {
            return Err(format!("case {name} requires repo {needed} in --repos").into());
        }
    }

    let modes = match modes {
        Some(list) if !list.is_empty() => list,
        Some(_) => return Err("--modes cannot be empty".into()),
        None => match kind {
            RunKind::Replay => vec!["replay".to_owned()],
            RunKind::Live | RunKind::DryRun => {
                DEFAULT_LIVE_MODES.iter().map(|s| (*s).to_owned()).collect()
            }
        },
    };
    for mode in &modes {
        match (kind, mode.as_str()) {
            (RunKind::Replay, "replay") => {}
            (RunKind::Replay, m) | (RunKind::Live, m) | (RunKind::DryRun, m) => {
                let _ = mode_agents(m)?;
            }
        }
    }

    Ok(Some(Cli {
        kind,
        repos,
        case_names,
        modes,
        out_dir,
    }))
}

fn ensure_private_dir(path: &Path) -> Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    if path.exists() {
        if !path.is_dir() {
            return Err(format!("output path is not a directory: {}", path.display()).into());
        }
        return Ok(());
    }
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    Ok(())
}

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn seed_worker_lockfile(dir: &Path) -> Result<bool> {
    let lock_path = dir.join("Cargo.lock");
    match fs::symlink_metadata(&lock_path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.file_type().is_file() {
                return Err("Cargo.lock must be a regular file".into());
            }
            return Ok(false);
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }

    let cargo = {
        let out = Command::new("rustup").args(["which", "cargo"]).output()?;
        if !out.status.success() {
            return Err("rustup toolchain unavailable for offline lockfile seeding".into());
        }
        PathBuf::from(String::from_utf8(out.stdout)?.trim())
    };
    let bin_dir = cargo.parent().ok_or("cargo binary missing parent dir")?;
    let host_cargo_home = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".cargo")))
        .ok_or("missing CARGO_HOME/HOME for registry lookup")?;
    let registry = fs::canonicalize(host_cargo_home.join("registry"))?;
    if !registry.is_dir() {
        return Err("cargo registry directory unavailable".into());
    }

    use std::os::unix::fs::DirBuilderExt;
    let tmp_path = env::temp_dir().canonicalize()?.join(format!(
        "handoff-seed-lock-{}-{}",
        std::process::id(),
        dir.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("work")
    ));
    let _ = fs::remove_dir_all(&tmp_path);
    fs::DirBuilder::new().mode(0o700).create(&tmp_path)?;
    let _tmp_guard = TempDir(tmp_path.clone());
    // Expose only package sources, never the user's Cargo home or auth config.
    std::os::unix::fs::symlink(&registry, tmp_path.join("registry"))?;

    let out = Command::new(&cargo)
        .current_dir(dir)
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", bin_dir.display()))
        .env("CARGO_HOME", &tmp_path)
        .env("TMPDIR", &tmp_path)
        .env("HOME", &tmp_path)
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_TERM_COLOR", "never")
        .env("CARGO_BUILD_JOBS", "1")
        .args(["generate-lockfile", "--offline"])
        .output()?;
    if !out.status.success() {
        return Err(format!(
            "offline worker lockfile seeding failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )
        .into());
    }
    let meta = fs::symlink_metadata(&lock_path)?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err("generated Cargo.lock is not a regular file".into());
    }
    git(dir, &["add", "--", "Cargo.lock"])?;
    Ok(true)
}

fn commit_local_base(dir: &Path, msg: &str) -> Result<String> {
    git(
        dir,
        &[
            "-c",
            "user.name=handoff",
            "-c",
            "user.email=handoff@example.invalid",
            "commit",
            "-qm",
            msg,
        ],
    )?;
    Ok(git(dir, &["rev-parse", "HEAD"])?.trim().to_owned())
}

fn truncate_tail_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_owned();
    }
    let mut start = s.len() - max_bytes;
    while !s.is_char_boundary(start) {
        start += 1;
    }
    s[start..].to_owned()
}

fn extract_snippet(log: &Path, max_bytes: usize) -> Result<String> {
    let raw = fs::read_to_string(log)?;
    Ok(truncate_tail_utf8(&raw, max_bytes))
}

fn reproducer_prompt(issue: &str) -> String {
    format!(
        "You are the reproducer in a two-stage bug-fix pipeline.\n\
         Task: write a failing regression test at `tests/experiment.rs` containing `#[test] fn regression()` that reproduces the issue below.\n\
         Constraints:\n\
         - Only create or edit files under `tests/`.\n\
         - Do NOT edit `src/`, `Cargo.toml`, `Cargo.lock`, `build.rs`, or anything under `.git/`.\n\
         - Do NOT commit changes or move HEAD.\n\
         - Do NOT use network access.\n\
         - You may run `cargo test --offline -j1 --test experiment` to confirm your test fails by assertion/panic (not compile error).\n\
         - Do NOT write diagnosis notes or suggested fixes.\n\n\
         Issue:\n\
         {issue}\n"
    )
}

fn repairer_prompt(issue: &str, test_patch: &str, red_snippet: &str) -> String {
    format!(
        "You are the repairer in a two-stage bug-fix pipeline.\n\
         Task: fix the bug described below so the failing regression test passes.\n\
         Constraints:\n\
         - Only edit files under `src/`.\n\
         - Do NOT edit `tests/`, `Cargo.toml`, `Cargo.lock`, `build.rs`, or anything under `.git/`.\n\
         - Do NOT commit changes or move HEAD.\n\
         - Do NOT use network access.\n\
         - You may run `cargo test --offline -j1 --test experiment` and `cargo test --offline -j1` to verify your fix.\n\n\
         Issue:\n\
         {issue}\n\n\
         Failing regression test patch:\n\
         ```diff\n\
         {test_patch}\n\
         ```\n\n\
         Failing test output (truncated):\n\
         ```\n\
         {red_snippet}\n\
         ```\n"
    )
}

fn replay_reproduce(dir: &Path, case: Case) -> Result<()> {
    let test_dir = dir.join("tests");
    fs::create_dir_all(&test_dir)?;
    let content = match case.name {
        "dice" => {
            r#"#[test]
fn regression() {
    assert!(
        (strsim::sorensen_dice("aλb", "λbc") - 0.5).abs() < 1e-12,
        "unicode score mismatch"
    );
}
"#
        }
        "carry" => {
            r#"#[test]
fn regression() {
    assert_eq!(
        humantime::parse_duration("18446744073709551615s 999999999ns 1ns"),
        Err(humantime::DurationError::NumberOverflow)
    );
}
"#
        }
        other => return Err(format!("no replay reproducer fixture for case: {other}").into()),
    };
    fs::write(test_dir.join("experiment.rs"), content)?;
    Ok(())
}

fn replay_repair(dir: &Path, case: Case) -> Result<()> {
    match case.name {
        "dice" => {
            let file = dir.join("src/lib.rs");
            let src = fs::read_to_string(&file)?;
            let start = src
                .find("pub fn sorensen_dice(")
                .ok_or("sorensen_dice missing")?;
            let end = src[start..].find("\n}").ok_or("unterminated sorensen_dice")?;
            let func = &src[start..start + end + 2];
            if func.matches(".len()").count() != 4 {
                return Err("unexpected sorensen_dice fixture shape".into());
            }
            let updated = src.replacen(func, &func.replace(".len()", ".chars().count()"), 1);
            fs::write(file, updated)?;
            Ok(())
        }
        "carry" => {
            let file = dir.join("src/duration.rs");
            let src = fs::read_to_string(&file)?;
            let old = "if nsec > 1_000_000_000 {";
            let new = "if nsec >= 1_000_000_000 {";
            if src.matches(old).count() != 1 {
                return Err(format!(
                    "expected unique `{old}` in humantime src/duration.rs, found {}",
                    src.matches(old).count()
                )
                .into());
            }
            fs::write(file, src.replacen(old, new, 1))?;
            Ok(())
        }
        other => Err(format!("no replay repair fixture for case: {other}").into()),
    }
}

fn write_control_test(verify_dir: &Path, case: Case) -> Result<()> {
    let tests_dir = verify_dir.join("tests");
    fs::create_dir_all(&tests_dir)?;
    let control = format!("#[test]\nfn control() {{\n    {}\n}}\n", case.control);
    fs::write(tests_dir.join("experiment_control.rs"), control)?;
    Ok(())
}

fn execute_one(
    kind: RunKind,
    repo: &Path,
    case: Case,
    mode: &str,
    run_dir: &Path,
    ctx: &mut RunContext,
) -> Result<()> {
    let work_root = run_dir.join("work");
    fs::create_dir_all(&work_root)?;

    stage(Stage::Setup);
    let repro_dir = match checkout_at(&work_root, repo, "reproduce", case.rev) {
        Ok(d) => d,
        Err(e) => {
            ctx.stage_failed = Some("checkout_reproduce");
            return Err(e);
        }
    };
    let baseline_dir = match checkout_at(&work_root, repo, "baseline", case.rev) {
        Ok(d) => d,
        Err(e) => {
            ctx.stage_failed = Some("checkout_baseline");
            return Err(e);
        }
    };
    let repair_dir = match checkout_at(&work_root, repo, "repair", case.rev) {
        Ok(d) => d,
        Err(e) => {
            ctx.stage_failed = Some("checkout_repair");
            return Err(e);
        }
    };
    let verify_dir = match checkout_at(&work_root, repo, "verify", case.rev) {
        Ok(d) => d,
        Err(e) => {
            ctx.stage_failed = Some("checkout_verify");
            return Err(e);
        }
    };

    // Stage 1: Reproducer (sees issue ONLY; never case.path or case.control).
    // For live runs on lockfile-less repos, pre-seed Cargo.lock into a local disposable base
    // so shell-capped `cargo test --offline` doesn't leave an untracked denylisted Cargo.lock.
    let repro_base = if kind == RunKind::Live {
        match seed_worker_lockfile(&repro_dir) {
            Ok(true) => match commit_local_base(&repro_dir, "repro-lockfile-base") {
                Ok(rev) => rev,
                Err(e) => {
                    ctx.stage_failed = Some("seed_repro_lockfile");
                    return Err(e);
                }
            },
            Ok(false) => case.rev.to_owned(),
            Err(e) => {
                ctx.stage_failed = Some("seed_repro_lockfile");
                return Err(e);
            }
        }
    } else {
        case.rev.to_owned()
    };
    let repro_prompt = reproducer_prompt(case.issue);
    let repro_res = match kind {
        RunKind::Replay => replay_reproduce(&repro_dir, case),
        RunKind::Live => {
            let (repro_agent, _) = mode_agents(mode)?;
            rpc::edit(repro_agent, &repro_dir, &repro_prompt, Role::Reproducer.allowed_zones())
        }
        RunKind::DryRun => unreachable!("dry-run does not call execute_one"),
    };
    if let Err(e) = repro_res {
        ctx.stage_failed = Some("reproduce");
        return Err(e);
    }

    stage(Stage::Setup);
    let test_extracted = match diff::capture(&repro_dir, &repro_base, Role::Reproducer) {
        Ok(p) => p,
        Err(e) => {
            ctx.stage_failed = Some("extract_test_patch");
            return Err(e);
        }
    };
    let test_patch_path = run_dir.join("test.patch");
    fs::write(&test_patch_path, &test_extracted.patch)?;
    ctx.test_patch_bytes = test_extracted.patch.len();
    ctx.repro_files = test_extracted.files;

    // Stage 2: Red verification on clean baseline copy.
    if let Err(e) = diff::apply_patch(&baseline_dir, case.rev, &test_patch_path, Role::Reproducer) {
        ctx.stage_failed = Some("apply_test_baseline");
        return Err(e);
    }
    let red_log = run_dir.join("red.log");
    if let Err(e) = verify::check(&baseline_dir, &red_log, true) {
        ctx.stage_failed = Some("red_check");
        return Err(e);
    }
    let red_snippet = extract_snippet(&red_log, MAX_SNIPPET_BYTES)?;

    // Stage 3: Repairer (sees issue + test.patch + bounded red failure output; NO diagnosis prose).
    stage(Stage::Setup);
    if let Err(e) = diff::apply_patch(&repair_dir, case.rev, &test_patch_path, Role::Reproducer) {
        ctx.stage_failed = Some("apply_test_repair");
        return Err(e);
    }
    if kind == RunKind::Live {
        if let Err(e) = seed_worker_lockfile(&repair_dir) {
            ctx.stage_failed = Some("seed_repair_lockfile");
            return Err(e);
        }
    }
    let repair_base = match commit_local_base(&repair_dir, "test-base") {
        Ok(rev) => rev,
        Err(e) => {
            ctx.stage_failed = Some("commit_repair_base");
            return Err(e);
        }
    };
    let repair_prompt = repairer_prompt(case.issue, &test_extracted.patch, &red_snippet);
    let repair_res = match kind {
        RunKind::Replay => replay_repair(&repair_dir, case),
        RunKind::Live => {
            let (_, repair_agent) = mode_agents(mode)?;
            rpc::edit(repair_agent, &repair_dir, &repair_prompt, Role::Repairer.allowed_zones())
        }
        RunKind::DryRun => unreachable!("dry-run does not call execute_one"),
    };
    if let Err(e) = repair_res {
        ctx.stage_failed = Some("repair");
        return Err(e);
    }

    stage(Stage::Setup);
    let fix_extracted = match diff::capture(&repair_dir, &repair_base, Role::Repairer) {
        Ok(p) => p,
        Err(e) => {
            ctx.stage_failed = Some("extract_fix_patch");
            return Err(e);
        }
    };
    let fix_patch_path = run_dir.join("fix.patch");
    fs::write(&fix_patch_path, &fix_extracted.patch)?;
    ctx.fix_patch_bytes = fix_extracted.patch.len();
    ctx.repair_files = fix_extracted.files;

    // Stage 4: Green + hidden control verification on clean verify checkout.
    if let Err(e) = diff::apply_patch(&verify_dir, case.rev, &test_patch_path, Role::Reproducer) {
        ctx.stage_failed = Some("apply_test_verify");
        return Err(e);
    }
    let verify_test_base = match commit_local_base(&verify_dir, "verify-test-base") {
        Ok(rev) => rev,
        Err(e) => {
            ctx.stage_failed = Some("commit_verify_base");
            return Err(e);
        }
    };
    if let Err(e) = diff::apply_patch(&verify_dir, &verify_test_base, &fix_patch_path, Role::Repairer)
    {
        ctx.stage_failed = Some("apply_fix_verify");
        return Err(e);
    }
    if let Err(e) = write_control_test(&verify_dir, case) {
        ctx.stage_failed = Some("write_control");
        return Err(e);
    }
    let green_log = run_dir.join("green.log");
    if let Err(e) = verify::check(&verify_dir, &green_log, false) {
        ctx.stage_failed = Some("green_check");
        return Err(e);
    }
    Ok(())
}

fn dry_run(cli: &Cli, out_dir: &Path) -> Result<()> {
    let mut plan = Vec::new();
    for case_name in &cli.case_names {
        let case = find_case(case_name)?;
        let rname = repo_name(case_name)?;
        let repo = &cli.repos[rname];
        let check_dir = out_dir.join(format!("dryrun-{case_name}"));
        ensure_private_dir(&check_dir)?;
        let checked = checkout_at(&check_dir, repo, "probe", case.rev)?;
        check_head(&checked, case.rev)?;
        let _ = fs::remove_dir_all(&check_dir);
        let prompt = reproducer_prompt(case.issue);
        for mode in &cli.modes {
            let (repro, repair) = mode_agents(mode)?;
            plan.push(json!({
                "case": case.name,
                "repo": rname,
                "rev": case.rev,
                "mode": mode,
                "reproducer": repro,
                "repairer": repair,
                "reproducer_zones": Role::Reproducer.allowed_zones(),
                "repairer_zones": Role::Repairer.allowed_zones(),
                "reproducer_prompt_bytes": prompt.len(),
                "leaks_case_path": prompt.contains(case.path),
                "leaks_control": prompt.contains(case.control),
            }));
        }
    }
    let doc = json!({
        "kind": "dry-run",
        "out_dir": out_dir,
        "runs": plan,
    });
    fs::write(out_dir.join("dry-run.json"), serde_json::to_vec_pretty(&doc)?)?;
    println!("{}", serde_json::to_string_pretty(&doc)?);
    Ok(())
}

pub(crate) fn main(args: &[String]) -> Result<()> {
    let Some(cli) = parse_args(args)? else {
        println!("{}", usage());
        return Ok(());
    };
    let out_dir = match &cli.out_dir {
        Some(p) => {
            ensure_private_dir(p)?;
            fs::canonicalize(p)?
        }
        None => {
            let dir = env::temp_dir()
                .canonicalize()?
                .join(format!("handoff-compare-{}", std::process::id()));
            ensure_private_dir(&dir)?;
            dir
        }
    };

    if cli.kind == RunKind::DryRun {
        return dry_run(&cli, &out_dir);
    }

    let mut summaries = Vec::new();
    let mut failures = 0usize;

    for case_name in &cli.case_names {
        let case = find_case(case_name)?;
        let rname = repo_name(case_name)?;
        let repo = &cli.repos[rname];

        for mode in &cli.modes {
            let run_id = format!("{}-{mode}", case.name);
            let run_dir = out_dir.join(&run_id);
            ensure_private_dir(&run_dir)?;

            stage(Stage::Setup);
            let start = Instant::now();
            let monitor = rss::sample();
            let mut ctx = RunContext::new();
            let outcome = execute_one(cli.kind, repo, case, mode, &run_dir, &mut ctx);
            let peaks = monitor();
            stage(Stage::Setup);

            let (result, error) = match &outcome {
                Ok(()) => ("ACCEPTED", None),
                Err(e) => {
                    failures += 1;
                    ("REJECTED", Some(e.to_string()))
                }
            };
            let sampled_peak = peaks.as_ref().and_then(|p| p.values().max().copied());
            let summary = json!({
                "case": case.name,
                "mode": mode,
                "kind": cli.kind.as_str(),
                "result": result,
                "stage_failed": ctx.stage_failed,
                "error": error,
                "wall_ms": start.elapsed().as_millis(),
                "sampled_tree_peak_kib": sampled_peak,
                "stage_peaks_kib": peaks,
                "test_patch_bytes": ctx.test_patch_bytes,
                "fix_patch_bytes": ctx.fix_patch_bytes,
                "files_touched": {
                    "reproducer": ctx.repro_files,
                    "repairer": ctx.repair_files,
                },
            });
            fs::write(
                run_dir.join("result.json"),
                serde_json::to_vec_pretty(&summary)?,
            )?;
            println!("{summary}");
            summaries.push(summary);
        }
    }

    let aggregate = json!({
        "kind": cli.kind.as_str(),
        "out_dir": out_dir,
        "total": summaries.len(),
        "accepted": summaries.len() - failures,
        "rejected": failures,
        "runs": summaries,
    });
    fs::write(
        out_dir.join("summary.json"),
        serde_json::to_vec_pretty(&aggregate)?,
    )?;

    if failures > 0 {
        return Err(format!("{failures} of {} compare run(s) rejected", summaries.len()).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompts_do_not_leak_case_path_or_control() {
        for case in cases::CASES {
            let p1 = reproducer_prompt(case.issue);
            assert!(!p1.contains(case.path), "repro prompt leaked path for {}", case.name);
            assert!(!p1.contains(case.control), "repro prompt leaked control for {}", case.name);

            let p2 = repairer_prompt(case.issue, "diff --git a/tests/experiment.rs b/tests/experiment.rs", "panicked at");
            assert!(!p2.contains(case.path), "repair prompt leaked path for {}", case.name);
            assert!(!p2.contains(case.control), "repair prompt leaked control for {}", case.name);
        }
    }

    #[test]
    fn truncate_tail_respects_utf8_boundaries() {
        let s = "hello λ world 日本語";
        let t = truncate_tail_utf8(s, 7);
        assert!(t.len() <= 7);
        assert!(s.ends_with(&t));
    }

    #[test]
    fn mode_agents_maps_all_four_modes() {
        assert_eq!(mode_agents("solo-agy").unwrap(), ("agy", "agy"));
        assert_eq!(mode_agents("solo-codex").unwrap(), ("codex", "codex"));
        assert_eq!(mode_agents("pair-agy-codex").unwrap(), ("agy", "codex"));
        assert_eq!(mode_agents("pair-codex-agy").unwrap(), ("codex", "agy"));
        assert!(mode_agents("invalid").is_err());
    }
}
