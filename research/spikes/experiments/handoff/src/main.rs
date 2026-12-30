//! Experiment 1. cargo run --offline -- <replay|live> /path/to/strsim-rs
//! Use a disposable checkout containing BASE. Never run against a private project.
mod compare;
mod rpc;
mod rss;
use rss::{Stage, stage};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::Instant,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const BASE: &str = "dacc84c0dc61eff0ee0ff66962bcf2e17018ad26";
const BUG: &str = "Sørensen-Dice underestimates similarity for non-ASCII strings. Bigrams should count Unicode scalar values after whitespace removal.";
const TEST: &str = "tests/experiment.rs";
const LIB: &str = "src/lib.rs";

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args[0],
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }
    Ok(String::from_utf8(out.stdout)?)
}
fn pinned(dir: &Path) -> Result<()> {
    check_head(dir,BASE)
}
fn check_head(dir:&Path,rev:&str)->Result<()>{
 if git(dir, &["rev-parse", "HEAD"])?.trim() != rev {
        return Err("revision mismatch".into());
    }
    Ok(())
}
fn checkout(root: &Path, repo: &Path, name: &str) -> Result<PathBuf> {
    checkout_at(root,repo,name,BASE)
}
fn checkout_at(root:&Path,repo:&Path,name:&str,rev:&str)->Result<PathBuf>{
    // Distinct object stores. No later history, branches, working files or shared .git.
    let store = root.join(format!("{name}.git"));
    fs::create_dir(&store)?;
    git(&store, &["init", "--bare", "-q"])?;
    git(
        &store,
        &[
            "fetch",
            "--quiet",
            "--depth=1",
            "--no-tags",
            repo.to_str().ok_or("invalid repo path")?,
            rev,
        ],
    )?;
    let dir = root.join(name);
    git(
        &store,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            dir.to_str().unwrap(),
            rev,
        ],
    )?;
    check_head(&dir,rev)?;
    Ok(dir)
}
fn regression(case: &Value) -> Result<String> {
    let a = case["a"].as_str().ok_or("missing a")?;
    let b = case["b"].as_str().ok_or("missing b")?;
    let chars = |s: &str| s.chars().collect::<Vec<_>>();
    let (x, y) = (chars(a), chars(b));
    if [a, b]
        .iter()
        .any(|s| s.chars().count() != 3 || !s.chars().all(char::is_alphabetic))
        || x.windows(2)
            .filter(|p| y.windows(2).any(|q| *p == q))
            .count()
            != 1
        || !x
            .windows(2)
            .any(|p| p.iter().any(|c| !c.is_ascii()) && y.windows(2).any(|q| p == q))
        || case["expected"].as_f64() != Some(0.5)
    {
        return Err("invalid regression oracle".into());
    }
    Ok(format!(
        r#"#[test]
fn unicode_overlap() {{
    assert!((strsim::sorensen_dice({a:?}, {b:?}) - 0.5).abs() < 1e-12, "unicode score mismatch");
}}
"#
    ))
}
fn function(src: &str) -> Result<&str> {
    let start = src
        .find("pub fn sorensen_dice(")
        .ok_or("function missing")?;
    let end = src[start..].find("\n}").ok_or("unterminated function")?;
    Ok(&src[start..start + end + 2])
}
fn fix(src: &str, edit: &Value) -> Result<String> {
    let f = function(src)?;
    let find = edit["find"].as_str().ok_or("missing find")?;
    let replace = edit["replace"].as_str().ok_or("missing replace")?;
    // Only permit a pure length expression in this specific fixture. No arbitrary Rust.
    if !matches!(find, ".len()" | "len()")
        || f.matches(find).count() != 4
        || !matches!(
            replace.trim_start_matches('.'),
            "chars().count()"
                | "chars().collect::<Vec<_>>().len()"
                | "bytes().count()"
                | "encode_utf16().count()"
                | "as_bytes().len()"
        )
        || replace.starts_with('.') != find.starts_with('.')
        || replace.starts_with("..")
    {
        return Err("out-of-scope edit".into());
    }
    Ok(src.replacen(f, &f.replace(find, replace), 1))
}
fn extract(dir: &Path, path: &str, content: &str) -> Result<String> {
    pinned(dir)?;
    if !git(dir, &["status", "--porcelain", "--ignored"])?.is_empty() {
        return Err("unexpected worker write".into());
    }
    fs::write(dir.join(path), content)?;
    git(dir, &["add", "--", path])?;
    let patch = git(dir, &["diff", "--cached", "--full-index", BASE, "--", path])?;
    if patch.is_empty() {
        return Err("empty patch".into());
    }
    Ok(patch)
}
fn apply(dir: &Path, path: &str, patch: &Path, expected: &str) -> Result<()> {
    pinned(dir)?;
    git(
        dir,
        &[
            "apply",
            "--index",
            "--whitespace=error",
            patch.to_str().unwrap(),
        ],
    )?;
    if fs::read_to_string(dir.join(path))? != expected {
        return Err("patch content mismatch".into());
    }
    Ok(())
}
fn tests(dir: &Path, args: &[&str]) -> Result<Output> {
    stage(Stage::Tests);
    let result = Command::new("cargo")
        .current_dir(dir)
        .args(["test", "--offline", "-j1"])
        .args(args)
        .env("CARGO_TERM_COLOR", "never")
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .output();
    stage(Stage::Setup);
    Ok(result?)
}
fn red(o: &Output) -> bool {
    let s = String::from_utf8_lossy(&o.stdout);
    o.status.code() == Some(101)
        && s.contains("test unicode_overlap ... FAILED")
        && s.contains("unicode score mismatch")
        && s.contains("0 passed; 1 failed")
}
fn green(o: &Output) -> Result<()> {
    if !o.status.success() {
        return Err(format!("tests failed: {}", String::from_utf8_lossy(&o.stderr)).into());
    }
    let summaries: Vec<_> = String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter(|l| l.starts_with("test result:"))
        .map(str::to_owned)
        .collect();
    if summaries.is_empty() {
        return Err("no tests ran".into());
    }
    println!("{}", json!({"tests":summaries}));
    Ok(())
}
fn run(mode: &str, repo: &Path, root: &Path) -> Result<()> {
    let one = checkout(root, repo, "reproduce")?;
    let two = checkout(root, repo, "repair")?;
    let base = checkout(root, repo, "baseline")?;
    let source = fs::read_to_string(base.join(LIB))?;
    green(&tests(&base, &[])?)?;
    let live = mode == "live";
    println!("{}", json!({"stage":"reproduce","base":BASE,"mode":mode}));
    let case = if live {
        stage(Stage::Antigravity);
        let case = rpc::reproduce(&one)?;
        stage(Stage::Setup);
        case
    } else {
        json!({"a":"aλb","b":"λbc","expected":0.5})
    };
    let test = regression(&case)?;
    let tp = root.join("test.patch");
    fs::write(&tp, extract(&one, TEST, &test)?)?;
    apply(&base, TEST, &tp, &test)?;
    if !red(&tests(&base, &["--test", "experiment"])?) {
        return Err("regression did not fail by assertion".into());
    }
    println!(
        "{}",
        json!({"stage":"repair","regression":"failed_as_expected"})
    );
    let edit = if live {
        stage(Stage::Codex);
        let edit = rpc::repair(&two, &test, function(&source)?)?;
        stage(Stage::Setup);
        edit
    } else {
        json!({"find":".len()","replace":".chars().count()"})
    };
    let fixed = fix(&source, &edit)?;
    let fp = root.join("fix.patch");
    fs::write(&fp, extract(&two, LIB, &fixed)?)?;
    let verify = checkout(root, repo, "verify")?;
    apply(&verify, TEST, &tp, &test)?;
    apply(&verify, LIB, &fp, &fixed)?;
    if git(&verify, &["diff", "--cached", "--name-only", BASE])?
        .lines()
        .collect::<Vec<_>>()
        != [LIB, TEST]
    {
        return Err("patch scope mismatch".into());
    }
    let out = tests(&verify, &[])?;
    green(&out)?;
    if !String::from_utf8_lossy(&out.stdout).contains("test unicode_overlap ... ok") {
        return Err("regression not executed".into());
    }
    Ok(())
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args().collect();
 if args.get(1).is_some_and(|s|s=="compare"){return compare::main(&args[2..])}
    if args.len() != 3 || !matches!(args[1].as_str(), "live" | "replay") {
        return Err("usage: handoff <live|replay> <local strsim-rs repo>".into());
    }
    let start = Instant::now();
    let repo = fs::canonicalize(&args[2])?;
    use std::os::unix::fs::DirBuilderExt;
    let root = env::temp_dir()
        .canonicalize()?
        .join(format!("handoff-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&root)?;
    let monitor = rss::sample();
    let outcome = run(&args[1], &repo, &root);
    let peaks = monitor();
    let summary = json!({"result":if outcome.is_ok(){"ACCEPTED"}else{"REJECTED"},"mode":args[1],"base":BASE,"artifacts":root,"wall_ms":start.elapsed().as_millis(),"sampled_tree_peak_kib":peaks.as_ref().and_then(|p|p.values().max()),"stage_peaks_kib":peaks});
    fs::write(
        root.join("result.json"),
        serde_json::to_vec_pretty(&summary)?,
    )?;
    println!("{summary}");
    outcome
}

#[cfg(test)]
mod tests_for_handoff {
    use super::*;
    #[test]
    fn rejects_fake_oracle() {
        for case in [
            json!({"a":"éab","b":"éac","expected":0.3}),
            json!({"a":"éab","b":"éab","expected":0.5}),
            json!({"a":"éab","b":"猫狗人","expected":0.5}),
        ] {
            assert!(regression(&case).is_err());
        }
    }
    #[test]
    fn rejects_unrelated_changes() {
        let src = "pub fn sorensen_dice(a:&str,b:&str){ a.len(); b.len(); a.len(); b.len();\n}";
        for replacement in [
            ".len()",
            ".chars().count(); panic!()",
            ".chars().count() //",
        ] {
            assert!(fix(src, &json!({"find":".len()","replace":replacement})).is_err());
        }
    }
    #[test]
    fn build_error_is_not_a_reproduction() {
        use std::os::unix::process::ExitStatusExt;
        assert!(!red(&Output {
            status: std::process::ExitStatus::from_raw(101 << 8),
            stdout: vec![],
            stderr: b"compile error".to_vec()
        }));
    }
    #[test]
    fn rejects_other_revision() {
        let dir = env::temp_dir().join(format!("handoff-wrong-base-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        git(&dir, &["init", "-q"]).unwrap();
        git(
            &dir,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "--allow-empty",
                "-qm",
                "other",
            ],
        )
        .unwrap();
        assert!(pinned(&dir).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
