use super::*;
use std::{
    io::ErrorKind,
    os::unix::{fs::DirBuilderExt, process::CommandExt},
    process::Stdio,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

const VERIFY_TIMEOUT: Duration = Duration::from_secs(180);
const VERIFY_RSS_LIMIT_KIB: u64 = 2048 * 1024;
const VERIFY_POLL_INTERVAL: Duration = Duration::from_millis(150);
const MAX_BUILD_DIR_ATTEMPTS: usize = 1024;
static BUILD_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

struct StageGuard;

impl StageGuard {
    fn enter(s: Stage) -> Self {
        stage(s);
        Self
    }
}

impl Drop for StageGuard {
    fn drop(&mut self) {
        stage(Stage::Setup);
    }
}

fn tool(name: &str) -> Result<PathBuf> {
    let o = Command::new("rustup").args(["which", name]).output()?;
    if !o.status.success() {
        return Err("rustup toolchain unavailable".into());
    }
    Ok(PathBuf::from(String::from_utf8(o.stdout)?.trim()))
}

fn host_registry() -> Result<PathBuf> {
    let cargo_home = if let Some(ch) = env::var_os("CARGO_HOME").filter(|v| !v.is_empty()) {
        PathBuf::from(ch)
    } else {
        PathBuf::from(env::var("HOME")?).join(".cargo")
    };
    let registry = cargo_home.join("registry");
    if !registry.is_dir() {
        return Err(format!("cargo registry directory missing: {}", registry.display()).into());
    }
    Ok(fs::canonicalize(registry)?)
}

fn prepare_build_dir(log: &Path) -> Result<PathBuf> {
    let base = log.with_extension("build");
    let pid = std::process::id();
    for attempt in 0..MAX_BUILD_DIR_ATTEMPTS {
        let candidate = if attempt == 0 {
            base.clone()
        } else {
            let seq = BUILD_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            PathBuf::from(format!("{}.{pid}.{seq}", base.display()))
        };
        match fs::DirBuilder::new().mode(0o700).create(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(format!("unable to create unique build directory near {}", base.display()).into())
}

/// Returns `Ok(true)` only when `dir/Cargo.lock` is missing.
/// Returns `Ok(false)` when a regular `Cargo.lock` already exists (never overwrite/regenerate it).
/// Rejects symlinks or non-file entries at `dir/Cargo.lock`.
fn should_generate_lockfile(dir: &Path) -> Result<bool> {
    let lock_path = dir.join("Cargo.lock");
    match fs::symlink_metadata(&lock_path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(true),
        Ok(meta) if meta.file_type().is_file() => Ok(false),
        Ok(_) => Err("unexpected non-file Cargo.lock entry".into()),
        Err(e) => Err(e.into()),
    }
}

/// Generates `Cargo.lock` offline inside a disposable clean verifier copy before
/// entering the read-only sandbox mount. Uses an isolated `CARGO_HOME` exposing
/// only the symlinked registry directory (never host Cargo config or credentials).
fn generate_offline_lockfile(cargo: &Path, dir: &Path, tmp: &Path, bin_dir: &Path) -> Result<()> {
    let lock = Command::new(cargo)
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", bin_dir.display()))
        .env("CARGO_HOME", tmp)
        .env("TMPDIR", tmp)
        .env("HOME", tmp)
        .env("CARGO_BUILD_JOBS", "1")
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_TERM_COLOR", "never")
        .current_dir(dir)
        .args(["generate-lockfile", "--offline"])
        .output()?;
    if !lock.status.success() {
        let stderr = String::from_utf8_lossy(&lock.stderr);
        return Err(format!("offline lockfile unavailable: {}", stderr.trim()).into());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn linux_lld_available(bin_dir: &Path) -> bool {
    [
        bin_dir.join("ld.lld"),
        PathBuf::from("/usr/bin/ld.lld"),
        PathBuf::from("/bin/ld.lld"),
    ]
    .iter()
    .any(|p| p.is_file())
}

/// Builds the OS sandbox command with canonicalized paths:
/// - `dir` (`REPO`), `tools_dir` (`TOOLS`), and `registry` (`REG`) are strictly read-only.
/// - `tmp` (`TMP`) is the sole writable directory (plus `/dev/null`).
/// - Network access is denied (`(deny default)` on macOS; `--unshare-all` on Linux).
fn sandbox(dir: &Path, tmp: &Path, tools_dir: &Path, registry: &Path) -> Result<Command> {
    let mut cmd;
    if cfg!(target_os = "macos") {
        let profile = r#"(version 1)
(deny default)
(allow process* sysctl-read mach-lookup ipc-posix* file-read-metadata)
(allow file-read* (literal "/") (subpath "/usr") (subpath "/bin") (subpath "/Library") (subpath "/Applications") (subpath "/System") (subpath "/private/etc") (subpath "/dev") (subpath (param "TOOLS")) (subpath (param "REPO")) (subpath (param "REG")))
(allow file-read* file-write* (subpath (param "TMP")) (literal "/dev/null"))"#;
        cmd = Command::new("/usr/bin/sandbox-exec");
        for (key, path) in [
            ("REPO", dir),
            ("TOOLS", tools_dir),
            ("TMP", tmp),
            ("REG", registry),
        ] {
            cmd.arg("-D").arg(format!("{key}={}", path.display()));
        }
        cmd.args(["-p", profile]);
    } else if cfg!(target_os = "linux") {
        cmd = Command::new("bwrap");
        cmd.args([
            "--unshare-all",
            "--die-with-parent",
            "--new-session",
            "--dev",
            "/dev",
            "--proc",
            "/proc",
            "--tmpfs",
            "/tmp",
        ]);
        for path in [
            Path::new("/usr"),
            Path::new("/lib"),
            Path::new("/lib64"),
            Path::new("/bin"),
            Path::new("/etc/ld.so.cache"),
            dir,
            tools_dir,
            registry,
        ] {
            if path.exists() {
                cmd.arg("--ro-bind").arg(path).arg(path);
            }
        }
        cmd.arg("--bind").arg(tmp).arg(tmp).arg("--chdir").arg(dir);
    } else {
        return Err("no verifier sandbox".into());
    }
    Ok(cmd)
}

fn kill_process_group(pid: u32) {
    if let Ok(pgid) = i32::try_from(pid) {
        if pgid > 0 {
            unsafe {
                libc::kill(-pgid, libc::SIGKILL);
            }
        }
    }
}

fn limit_error(elapsed: Duration, sample: Option<u64>, peak_rss_kib: u64) -> String {
    if elapsed >= VERIFY_TIMEOUT {
        format!(
            "verifier timeout after {}s (peak RSS {} KiB)",
            elapsed.as_secs(),
            peak_rss_kib
        )
    } else if let Some(kib) = sample {
        format!(
            "verifier RSS limit exceeded: {kib} KiB > {VERIFY_RSS_LIMIT_KIB} KiB (peak RSS {peak_rss_kib} KiB)"
        )
    } else {
        format!("verifier RSS measurement unavailable (peak RSS {peak_rss_kib} KiB)")
    }
}

fn has_exact_line(log: &str, expected: &str) -> bool {
    log.lines().any(|line| line.trim() == expected)
}

fn classify_red(exit_code: Option<i32>, log: &str) -> bool {
    exit_code == Some(101)
        && has_exact_line(log, "test regression ... FAILED")
        && log.lines().any(|line| {
            let trimmed = line.trim();
            trimmed.starts_with("test result: FAILED.") && trimmed.contains("0 passed; 1 failed")
        })
        && log.contains("panicked at")
}

fn classify_green(success: bool, log: &str) -> bool {
    if !success
        || !has_exact_line(log, "test control ... ok")
        || !has_exact_line(log, "test regression ... ok")
    {
        return false;
    }
    let mut saw_result = false;
    for line in log.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("test result:") {
            if !trimmed.starts_with("test result: ok.") {
                return false;
            }
            saw_result = true;
        }
    }
    saw_result
}

/// Runs sandboxed offline verification on a disposable, clean verifier worktree copy
/// (after diff capture/application — never pass a live agent worker worktree).
///
/// If `Cargo.lock` is missing from `dir`, generates it offline before entering the
/// read-only sandbox mount. If `Cargo.lock` is already present (including read-only),
/// it is never overwritten or regenerated.
///
/// Returns the peak process-tree RSS observed in KiB during verification.
pub(super) fn check_with_peak(dir: &Path, log: &Path, red: bool) -> Result<u64> {
    let _stage_guard = StageGuard::enter(Stage::Tests);
    let cargo = tool("cargo")?;
    let bin_dir = fs::canonicalize(cargo.parent().ok_or("invalid cargo binary path")?)?;
    let tools_dir = fs::canonicalize(bin_dir.parent().ok_or("invalid cargo toolchain path")?)?;
    let repo_dir = fs::canonicalize(dir)?;
    let tmp = fs::canonicalize(prepare_build_dir(log)?)?;
    let registry = host_registry()?;
    // Only expose package sources, never the user's Cargo home or auth config.
    std::os::unix::fs::symlink(&registry, tmp.join("registry"))?;

    // Invariant: `dir` is a disposable verifier worktree copy, never a worker worktree.
    // Generate Cargo.lock ONLY when absent, prior to mounting REPO read-only.
    if should_generate_lockfile(&repo_dir)? {
        generate_offline_lockfile(&cargo, &repo_dir, &tmp, &bin_dir)?;
    }

    let mut c = sandbox(&repo_dir, &tmp, &tools_dir, &registry)?;
    c.env_clear();
    // Scope `-fuse-ld=lld` strictly to Linux hosts where `ld.lld` is installed.
    #[cfg(target_os = "linux")]
    if linux_lld_available(&bin_dir) {
        c.env("RUSTFLAGS", "-C link-arg=-fuse-ld=lld");
    }
    c.env("PATH", format!("{}:/usr/bin:/bin", bin_dir.display()))
        .env("CARGO_HOME", &tmp)
        .env("TMPDIR", &tmp)
        .env("HOME", &tmp)
        .env("CARGO_TARGET_DIR", tmp.join("target"))
        .env("CARGO_BUILD_JOBS", "1")
        .env("RUST_TEST_THREADS", "1")
        .env("CARGO_INCREMENTAL", "0")
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_TERM_COLOR", "never")
        .current_dir(&repo_dir)
        .arg(&cargo)
        .args(["test", "--offline", "-j1"]);
    if red {
        c.args(["--test", "experiment"]);
    }
    let out = fs::File::create(log)?;
    let mut child = c
        .arg("--locked")
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(out.try_clone()?)
        .stderr(out)
        .spawn()?;
    let clock = Instant::now();
    let mut peak_rss_kib = 0u64;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        let elapsed = clock.elapsed();
        let sample = rss::tree();
        if let Some(kib) = sample {
            peak_rss_kib = peak_rss_kib.max(kib);
        }
        if elapsed >= VERIFY_TIMEOUT || sample.is_none_or(|kib| kib > VERIFY_RSS_LIMIT_KIB) {
            kill_process_group(child.id());
            let _ = child.wait();
            return Err(limit_error(elapsed, sample, peak_rss_kib).into());
        }
        std::thread::sleep(VERIFY_POLL_INTERVAL);
    };
    drop(_stage_guard);

    let s = fs::read_to_string(log)?;
    let ok = if red {
        classify_red(status.code(), &s)
    } else {
        classify_green(status.success(), &s)
    };
    if !ok {
        return Err(format!("verification failed: {}", log.display()).into());
    }
    Ok(peak_rss_kib)
}

pub(super) fn check(dir: &Path, log: &Path, red: bool) -> Result<()> {
    check_with_peak(dir, log, red).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn temp_dir(label: &str) -> PathBuf {
        let seq = BUILD_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = env::temp_dir().join(format!(
            "handoff-verify-test-{label}-{}-{seq}",
            std::process::id()
        ));
        fs::create_dir(&dir).unwrap();
        dir
    }

    #[test]
    fn should_generate_lockfile_handles_missing_present_readonly_and_symlink() {
        let dir = temp_dir("lockfile");
        assert!(should_generate_lockfile(&dir).unwrap());

        let lock_path = dir.join("Cargo.lock");
        fs::write(&lock_path, "version = 4\n").unwrap();
        assert!(!should_generate_lockfile(&dir).unwrap());

        // Read-only existing Cargo.lock must still be treated as present without failing.
        fs::set_permissions(&lock_path, fs::Permissions::from_mode(0o444)).unwrap();
        assert!(!should_generate_lockfile(&dir).unwrap());
        fs::set_permissions(&lock_path, fs::Permissions::from_mode(0o644)).unwrap();
        fs::remove_file(&lock_path).unwrap();

        // Dangling symlink must be rejected rather than treated as missing.
        std::os::unix::fs::symlink(dir.join("missing-target"), &lock_path).unwrap();
        assert!(should_generate_lockfile(&dir).is_err());

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn compile_error_is_not_red_reproduction() {
        let log = "error[E0425]: cannot find value `x` in this scope\nerror: could not compile `strsim` due to 1 previous error\n";
        assert!(!classify_red(Some(101), log));
    }

    #[test]
    fn red_classification_requires_exact_panicking_regression_failure() {
        let valid = "\
running 1 test
test regression ... FAILED

failures:

---- regression stdout ----
thread 'regression' panicked at tests/experiment.rs:4:5:
assertion `left == right` failed

failures:
    regression

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
";
        assert!(classify_red(Some(101), valid));
        assert!(!classify_red(Some(0), valid));
        assert!(!classify_red(None, valid));

        let extra_pass = valid.replace("0 passed; 1 failed", "1 passed; 1 failed");
        assert!(!classify_red(Some(101), &extra_pass));

        let no_panic = valid.replace("panicked at", "returned Err");
        assert!(!classify_red(Some(101), &no_panic));

        let wrong_name = valid.replace("test regression ... FAILED", "test regression_other ... FAILED");
        assert!(!classify_red(Some(101), &wrong_name));
    }

    #[test]
    fn green_classification_requires_passing_regression_and_control() {
        let separate_binaries = "\
running 107 tests
test result: ok. 107 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

running 1 test
test regression ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

running 1 test
test control ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
";
        assert!(classify_green(true, separate_binaries));
        assert!(!classify_green(false, separate_binaries));

        let missing_control = separate_binaries.replace("test control ... ok", "test other ... ok");
        assert!(!classify_green(true, &missing_control));

        let spoofed_control =
            separate_binaries.replace("test control ... ok", "test control_fake ... ok");
        assert!(!classify_green(true, &spoofed_control));

        let missing_regression =
            separate_binaries.replace("test regression ... ok", "test repro ... ok");
        assert!(!classify_green(true, &missing_regression));

        let mixed_failure = format!(
            "{separate_binaries}\ntest result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out;\n"
        );
        assert!(!classify_green(true, &mixed_failure));
    }

    #[test]
    fn prepare_build_dir_avoids_existing_collision() {
        let dir = temp_dir("builddir");
        let log = dir.join("verify.log");
        let first = prepare_build_dir(&log).unwrap();
        assert_eq!(first, dir.join("verify.build"));
        assert!(first.is_dir());

        let second = prepare_build_dir(&log).unwrap();
        assert_ne!(second, first);
        assert!(second.is_dir());

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sandbox_command_uses_readonly_repo_and_writable_tmp() {
        let root = temp_dir("sandbox");
        let repo = root.join("repo");
        let tmp = root.join("tmp");
        let tools = root.join("tools");
        let reg = root.join("reg");
        for d in [&repo, &tmp, &tools, &reg] {
            fs::create_dir(d).unwrap();
        }
        let cmd = sandbox(&repo, &tmp, &tools, &reg).unwrap();
        let args: Vec<_> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        if cfg!(target_os = "macos") {
            assert_eq!(cmd.get_program(), "/usr/bin/sandbox-exec");
            let profile = args.last().unwrap();
            assert!(profile.contains("(deny default)"));
            assert!(profile.contains("(literal \"/\")"));
            assert!(profile.contains("(allow file-read* file-write* (subpath (param \"TMP\"))"));
            assert!(!profile.contains("file-write* (subpath (param \"REPO\"))"));
            assert!(args.contains(&format!("REPO={}", repo.display())));
            assert!(args.contains(&format!("TMP={}", tmp.display())));
        } else if cfg!(target_os = "linux") {
            assert_eq!(cmd.get_program(), "bwrap");
            assert!(args.contains(&"--unshare-all".to_string()));
            assert!(args.windows(3).any(|w| w == ["--ro-bind", &repo.to_string_lossy(), &repo.to_string_lossy()]));
            assert!(args.windows(3).any(|w| w == ["--bind", &tmp.to_string_lossy(), &tmp.to_string_lossy()]));
        }
        fs::remove_dir_all(&root).unwrap();
    }
}
