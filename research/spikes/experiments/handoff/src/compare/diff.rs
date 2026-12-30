use crate::{Result, check_head};
use std::{
    env, fs,
    path::{Component, Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

pub(super) const MAX_PATCH_BYTES: usize = 256 * 1024;
const DENY_FILENAMES: &[&str] = &["Cargo.toml", "Cargo.lock", "build.rs"];
static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Reproducer,
    Repairer,
}

impl Role {
    pub(super) fn allowed_zones(self) -> &'static [&'static str] {
        match self {
            Self::Reproducer => &["tests/"],
            Self::Repairer => &["src/"],
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Reproducer => "reproducer",
            Self::Repairer => "repairer",
        }
    }
}

#[derive(Debug)]
pub(super) struct ExtractedPatch {
    pub(super) patch: String,
    pub(super) files: Vec<String>,
}

struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn temp_index_path() -> Result<TempFile> {
    let n = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let path = env::temp_dir().join(format!(
        "handoff-diff-index-{}-{n}",
        std::process::id()
    ));
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    Ok(TempFile(path))
}

fn git_cmd(dir: &Path, args: &[&str], index: Option<&Path>) -> Result<Vec<u8>> {
    let mut cmd = Command::new("git");
    cmd.current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.filemode=true",
            "-c",
            "core.quotepath=false",
        ])
        .args(args);
    if let Some(idx) = index {
        cmd.env("GIT_INDEX_FILE", idx);
    }
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.first().copied().unwrap_or("?"),
            String::from_utf8_lossy(&out.stderr).trim()
        )
        .into());
    }
    Ok(out.stdout)
}

fn is_target_path(rel: &str) -> bool {
    rel == "target" || rel == "target/" || rel.starts_with("target/")
}

fn check_no_symlink_components(dir: &Path, rel: &str) -> Result<()> {
    let mut cur = dir.to_path_buf();
    for part in rel.split('/') {
        if part.is_empty() {
            continue;
        }
        cur.push(part);
        match fs::symlink_metadata(&cur) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(format!("symlink rejected: {rel}").into());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

pub(super) fn validate_path(rel: &str, role: Role) -> Result<()> {
    if rel.is_empty() {
        return Err("empty path rejected".into());
    }
    if rel.contains('\0') || rel.contains('\n') || rel.contains('\r') || rel.contains('\\') {
        return Err(format!("invalid characters in path: {rel:?}").into());
    }
    if rel.starts_with('/') || rel.ends_with('/') {
        return Err(format!("absolute or directory path rejected: {rel}").into());
    }
    let path = Path::new(rel);
    if path.is_absolute() {
        return Err(format!("absolute path rejected: {rel}").into());
    }
    let mut components = Vec::new();
    for comp in path.components() {
        match comp {
            Component::Normal(s) => {
                let s = s.to_str().ok_or("non-utf8 path component")?;
                if s.is_empty() {
                    return Err(format!("empty path component rejected: {rel}").into());
                }
                if s == ".git" {
                    return Err(format!("denylisted .git path rejected: {rel}").into());
                }
                if DENY_FILENAMES.contains(&s) {
                    return Err(format!("denylisted path rejected: {rel}").into());
                }
                components.push(s);
            }
            Component::ParentDir => {
                return Err(format!("path traversal rejected: {rel}").into());
            }
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("non-normalized path rejected: {rel}").into());
            }
        }
    }
    if components.is_empty() {
        return Err(format!("empty path rejected: {rel}").into());
    }
    if components[0] == "target" {
        return Err(format!("build artifact path rejected: {rel}").into());
    }
    let allowed = role.allowed_zones().iter().any(|zone| {
        let zone_name = zone.trim_end_matches('/');
        components.len() >= 2 && components[0] == zone_name
    });
    if !allowed {
        return Err(format!(
            "path outside {} allowed zone {:?}: {rel}",
            role.label(),
            role.allowed_zones()
        )
        .into());
    }
    Ok(())
}

fn validate_file_on_disk(dir: &Path, rel: &str) -> Result<()> {
    check_no_symlink_components(dir, rel)?;
    let full = dir.join(rel);
    let meta = match fs::symlink_metadata(&full) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    if meta.file_type().is_symlink() {
        return Err(format!("symlink file rejected: {rel}").into());
    }
    if !meta.file_type().is_file() {
        return Err(format!("non-regular file rejected: {rel}").into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o111 != 0 {
            return Err(format!("executable mode rejected: {rel}").into());
        }
    }
    if meta.len() as usize > MAX_PATCH_BYTES {
        return Err(format!("file exceeds size cap ({MAX_PATCH_BYTES} bytes): {rel}").into());
    }
    let bytes = fs::read(&full)?;
    if bytes.contains(&0) {
        return Err(format!("binary file rejected (NUL byte): {rel}").into());
    }
    Ok(())
}

fn validate_mode_pair(old_mode: &str, new_mode: &str, status: &str, rel: &str) -> Result<()> {
    match status {
        "A" => {
            if old_mode != "000000" || new_mode != "100644" {
                return Err(
                    format!("invalid added file mode {old_mode}->{new_mode} for {rel}").into(),
                );
            }
        }
        "D" => {
            if old_mode != "100644" || new_mode != "000000" {
                return Err(
                    format!("invalid deleted file mode {old_mode}->{new_mode} for {rel}").into(),
                );
            }
        }
        "M" => {
            if old_mode != "100644" || new_mode != "100644" {
                return Err(
                    format!("mode change or non-regular mode {old_mode}->{new_mode} rejected for {rel}")
                        .into(),
                );
            }
        }
        other => {
            return Err(format!("unsupported git diff status {other} for {rel}").into());
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
struct RawEntry {
    status: String,
    path: String,
}

fn parse_and_validate_raw(raw: &[u8], role: Role) -> Result<Vec<RawEntry>> {
    let mut entries = Vec::new();
    let mut parts = raw.split(|&b| b == 0).filter(|p| !p.is_empty());
    while let Some(meta_bytes) = parts.next() {
        let meta = std::str::from_utf8(meta_bytes)
            .map_err(|_| "non-utf8 git diff --raw metadata")?;
        if !meta.starts_with(':') {
            return Err(format!("unexpected git diff --raw record: {meta}").into());
        }
        let cols: Vec<_> = meta[1..].split(' ').collect();
        if cols.len() < 5 {
            return Err(format!("malformed git diff --raw record: {meta}").into());
        }
        let old_mode = cols[0];
        let new_mode = cols[1];
        let status = cols[4];
        let path_bytes = parts
            .next()
            .ok_or("missing path in git diff --raw output")?;
        let path = std::str::from_utf8(path_bytes)
            .map_err(|_| "non-utf8 path in git diff --raw output")?;
        // Consume extra path if git ever emitted R/C despite --no-renames.
        if status.starts_with('R') || status.starts_with('C') {
            return Err(format!("rename/copy status {status} rejected for {path}").into());
        }
        validate_path(path, role)?;
        validate_mode_pair(old_mode, new_mode, status, path)?;
        entries.push(RawEntry {
            status: status.to_owned(),
            path: path.to_owned(),
        });
    }
    Ok(entries)
}

fn parse_nul_paths(bytes: &[u8]) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for part in bytes.split(|&b| b == 0).filter(|p| !p.is_empty()) {
        let s = std::str::from_utf8(part).map_err(|_| "non-utf8 path from git")?;
        out.push(s.to_owned());
    }
    Ok(out)
}

fn check_status_clean_except_allowed(
    dir: &Path,
    role: Role,
    allow_tracked_and_untracked: bool,
) -> Result<()> {
    let raw = git_cmd(
        dir,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--ignored=matching",
        ],
        None,
    )?;
    let mut iter = raw.split(|&b| b == 0).filter(|p| !p.is_empty());
    while let Some(entry_bytes) = iter.next() {
        let entry = std::str::from_utf8(entry_bytes)
            .map_err(|_| "non-utf8 path in git status")?;
        if entry.len() < 4 {
            return Err(format!("malformed git status entry: {entry:?}").into());
        }
        let code = &entry[..2];
        let path = &entry[3..];
        if code.starts_with('R') || code.starts_with('C') || code.ends_with('R') || code.ends_with('C')
        {
            // Porcelain v1 -z emits a second path for renames/copies.
            let _ = iter.next();
            return Err(format!("rename/copy status {code} rejected: {path}").into());
        }
        if (code == "??" || code == "!!") && is_target_path(path) {
            check_no_symlink_components(dir, "target")?;
            continue;
        }
        if code == "!!" {
            return Err(format!("unexpected ignored file written: {path}").into());
        }
        if !allow_tracked_and_untracked {
            return Err(format!("dirty worktree before patch apply ({code}): {path}").into());
        }
        validate_path(path, role)?;
    }
    Ok(())
}

pub(super) fn validate_patch_text(patch: &str, role: Role) -> Result<()> {
    if patch.trim().is_empty() {
        return Err("empty patch".into());
    }
    if patch.len() > MAX_PATCH_BYTES {
        return Err(format!("patch exceeds size cap ({MAX_PATCH_BYTES} bytes)").into());
    }
    if patch.contains('\0') {
        return Err("binary patch rejected (NUL byte)".into());
    }
    let mut saw_diff = false;
    let mut old_rem: usize = 0;
    let mut new_rem: usize = 0;
    let mut in_hunk = false;

    for line in patch.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if in_hunk {
            if line.starts_with('\\') {
                continue;
            }
            if old_rem > 0 || new_rem > 0 {
                if let Some(first) = line.chars().next() {
                    match first {
                        ' ' => {
                            old_rem = old_rem.saturating_sub(1);
                            new_rem = new_rem.saturating_sub(1);
                        }
                        '-' => {
                            old_rem = old_rem.saturating_sub(1);
                        }
                        '+' => {
                            new_rem = new_rem.saturating_sub(1);
                        }
                        _ => return Err(format!("malformed hunk line: {line}").into()),
                    }
                    if old_rem == 0 && new_rem == 0 {
                        in_hunk = false;
                    }
                    continue;
                }
                return Err("unexpected empty line inside hunk".into());
            }
            in_hunk = false;
        }
        if line.is_empty() {
            continue;
        }
        if line == "\\ No newline at end of file" {
            continue;
        }
        if let Some(rest) = line.strip_prefix("diff --git ") {
            saw_diff = true;
            let (a_part, b_part) = rest
                .split_once(" b/")
                .ok_or_else(|| format!("malformed diff header: {line}"))?;
            let a_path = a_part
                .strip_prefix("a/")
                .ok_or_else(|| format!("malformed diff header a/ path: {line}"))?;
            if a_path != b_part {
                return Err(format!("rename/mismatch diff header rejected: {line}").into());
            }
            validate_path(a_path, role)?;
            continue;
        }
        if let Some(rest) = line.strip_prefix("@@ ") {
            let (old_c, new_c) = parse_hunk_counts(rest)?;
            old_rem = old_c;
            new_rem = new_c;
            in_hunk = old_rem > 0 || new_rem > 0;
            continue;
        }
        if line.starts_with("GIT binary patch") || line.starts_with("Binary files ") {
            return Err(format!("binary diff rejected: {line}").into());
        }
        if line.starts_with("old mode ") || line.starts_with("new mode ") {
            return Err(format!("mode change rejected: {line}").into());
        }
        if let Some(m) = line.strip_prefix("new file mode ") {
            if m != "100644" {
                return Err(format!("invalid new file mode rejected: {m}").into());
            }
            continue;
        }
        if let Some(m) = line.strip_prefix("deleted file mode ") {
            if m != "100644" {
                return Err(format!("invalid deleted file mode rejected: {m}").into());
            }
            continue;
        }
        if line.starts_with("rename from ")
            || line.starts_with("rename to ")
            || line.starts_with("copy from ")
            || line.starts_with("copy to ")
            || line.starts_with("similarity index ")
            || line.starts_with("dissimilarity index ")
            || line.starts_with("Subproject commit ")
        {
            return Err(format!("unsupported diff metadata rejected: {line}").into());
        }
        if let Some(p) = line.strip_prefix("--- ") {
            if p != "/dev/null" {
                let rel = p
                    .strip_prefix("a/")
                    .ok_or_else(|| format!("malformed --- header: {line}"))?;
                validate_path(rel, role)?;
            }
            continue;
        }
        if let Some(p) = line.strip_prefix("+++ ") {
            if p != "/dev/null" {
                let rel = p
                    .strip_prefix("b/")
                    .ok_or_else(|| format!("malformed +++ header: {line}"))?;
                validate_path(rel, role)?;
            }
            continue;
        }
        if line.starts_with("index ") {
            continue;
        }
        return Err(format!("unexpected patch header line: {line}").into());
    }
    if !saw_diff {
        return Err("patch contains no diff --git headers".into());
    }
    Ok(())
}

fn parse_hunk_counts(rest: &str) -> Result<(usize, usize)> {
    let header = rest
        .split(" @@")
        .next()
        .ok_or_else(|| format!("malformed hunk header: @@ {rest}"))?;
    let mut parts = header.split_whitespace();
    let old_tok = parts
        .next()
        .and_then(|s| s.strip_prefix('-'))
        .ok_or_else(|| format!("malformed hunk old range: @@ {rest}"))?;
    let new_tok = parts
        .next()
        .and_then(|s| s.strip_prefix('+'))
        .ok_or_else(|| format!("malformed hunk new range: @@ {rest}"))?;
    let parse_count = |tok: &str| -> Result<usize> {
        match tok.split_once(',') {
            Some((_, count)) => Ok(count.parse::<usize>()?),
            None => Ok(1),
        }
    };
    Ok((parse_count(old_tok)?, parse_count(new_tok)?))
}

pub(super) fn capture(dir: &Path, rev: &str, role: Role) -> Result<ExtractedPatch> {
    check_head(dir, rev)?;
    check_status_clean_except_allowed(dir, role, true)?;

    // Also inspect real index against rev so agents cannot smuggle staged edits outside zone.
    let cached_raw = git_cmd(dir, &["diff", "--cached", "--raw", "-z", "--no-renames", rev], None)?;
    let _ = parse_and_validate_raw(&cached_raw, role)?;

    let tracked_raw = git_cmd(dir, &["diff", "--raw", "-z", "--no-renames", rev], None)?;
    let tracked = parse_and_validate_raw(&tracked_raw, role)?;

    let untracked_raw = git_cmd(dir, &["ls-files", "--others", "--exclude-standard", "-z"], None)?;
    let mut untracked = Vec::new();
    for path in parse_nul_paths(&untracked_raw)? {
        if is_target_path(&path) {
            check_no_symlink_components(dir, "target")?;
            continue;
        }
        validate_path(&path, role)?;
        untracked.push(path);
    }

    if tracked.is_empty() && untracked.is_empty() {
        return Err("empty diff".into());
    }

    for entry in &tracked {
        if entry.status != "D" {
            validate_file_on_disk(dir, &entry.path)?;
        }
    }
    for path in &untracked {
        validate_file_on_disk(dir, path)?;
    }

    // Build the patch using an isolated temporary index so we never mutate the worker's index.
    let tmp_idx = temp_index_path()?;
    git_cmd(dir, &["read-tree", rev], Some(&tmp_idx.0))?;

    let mut files = Vec::new();
    for entry in &tracked {
        if entry.status == "D" {
            git_cmd(
                dir,
                &["update-index", "--force-remove", "--", &entry.path],
                Some(&tmp_idx.0),
            )?;
        } else {
            git_cmd(dir, &["add", "--", &entry.path], Some(&tmp_idx.0))?;
        }
        files.push(entry.path.clone());
    }
    for path in &untracked {
        git_cmd(dir, &["add", "--", path], Some(&tmp_idx.0))?;
        files.push(path.clone());
    }
    files.sort();
    files.dedup();

    let final_raw = git_cmd(
        dir,
        &["diff", "--cached", "--raw", "-z", "--no-renames", rev],
        Some(&tmp_idx.0),
    )?;
    let final_entries = parse_and_validate_raw(&final_raw, role)?;
    if final_entries.is_empty() {
        return Err("empty diff".into());
    }

    let patch_bytes = git_cmd(
        dir,
        &[
            "diff",
            "--cached",
            "--no-color",
            "--no-ext-diff",
            "--no-renames",
            "--full-index",
            rev,
        ],
        Some(&tmp_idx.0),
    )?;
    let patch = String::from_utf8(patch_bytes).map_err(|_| "non-utf8 patch output")?;
    validate_patch_text(&patch, role)?;
    Ok(ExtractedPatch { patch, files })
}

pub(super) fn apply_patch(dir: &Path, rev: &str, patch_path: &Path, role: Role) -> Result<Vec<String>> {
    check_head(dir, rev)?;
    check_status_clean_except_allowed(dir, role, false)?;

    let text = fs::read_to_string(patch_path)?;
    validate_patch_text(&text, role)?;

    let patch_arg = patch_path.to_str().ok_or("non-utf8 patch path")?;
    git_cmd(
        dir,
        &["apply", "--check", "--index", "--whitespace=nowarn", patch_arg],
        None,
    )?;
    git_cmd(
        dir,
        &["apply", "--index", "--whitespace=nowarn", patch_arg],
        None,
    )?;

    let raw = git_cmd(
        dir,
        &["diff", "--cached", "--raw", "-z", "--no-renames", rev],
        None,
    )?;
    let entries = parse_and_validate_raw(&raw, role)?;
    if entries.is_empty() {
        return Err("applied patch produced empty diff".into());
    }
    let mut files: Vec<_> = entries.into_iter().map(|e| e.path).collect();
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let n = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = env::temp_dir().join(format!(
                "handoff-diff-test-{label}-{}-{n}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn init_repo(dir: &Path) -> String {
        git_cmd(dir, &["init", "-q"], None).unwrap();
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("tests")).unwrap();
        fs::write(dir.join("Cargo.toml"), "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n").unwrap();
        fs::write(dir.join("src/lib.rs"), "pub fn add(a: i32, b: i32) -> i32 { a - b }\n").unwrap();
        fs::write(dir.join("tests/existing.rs"), "#[test]\nfn ok() { assert_eq!(1, 1); }\n").unwrap();
        fs::write(dir.join(".gitignore"), "/target\n").unwrap();
        git_cmd(dir, &["add", "."], None).unwrap();
        git_cmd(
            dir,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-qm",
                "init",
            ],
            None,
        )
        .unwrap();
        String::from_utf8(git_cmd(dir, &["rev-parse", "HEAD"], None).unwrap())
            .unwrap()
            .trim()
            .to_owned()
    }

    fn clone_repo(src: &Path, dst: &Path) -> String {
        git_cmd(
            dst,
            &["clone", "-q", src.to_str().unwrap(), "."],
            None,
        )
        .unwrap();
        String::from_utf8(git_cmd(dst, &["rev-parse", "HEAD"], None).unwrap())
            .unwrap()
            .trim()
            .to_owned()
    }

    #[test]
    fn reproducer_allows_tests_and_rejects_src() {
        let tmp = TempDir::new("repro-zone");
        let rev = init_repo(&tmp.0);
        fs::write(tmp.0.join("tests/regression.rs"), "#[test]\nfn r() {}\n").unwrap();
        fs::write(
            tmp.0.join("tests/existing.rs"),
            "#[test]\nfn ok() { assert_eq!(2, 2); }\n",
        )
        .unwrap();
        let ex = capture(&tmp.0, &rev, Role::Reproducer).unwrap();
        assert_eq!(ex.files, vec!["tests/existing.rs", "tests/regression.rs"]);
        assert!(ex.patch.contains("tests/regression.rs"));
        assert!(ex.patch.contains("tests/existing.rs"));

        fs::write(tmp.0.join("src/lib.rs"), "pub fn add(a: i32, b: i32) -> i32 { a + b }\n").unwrap();
        assert!(capture(&tmp.0, &rev, Role::Reproducer).is_err());
    }

    #[test]
    fn repairer_allows_src_and_rejects_tests() {
        let tmp = TempDir::new("repair-zone");
        let rev = init_repo(&tmp.0);
        fs::write(tmp.0.join("src/lib.rs"), "pub fn add(a: i32, b: i32) -> i32 { a + b }\n").unwrap();
        fs::write(tmp.0.join("src/helper.rs"), "pub fn one() -> i32 { 1 }\n").unwrap();
        let ex = capture(&tmp.0, &rev, Role::Repairer).unwrap();
        assert_eq!(ex.files, vec!["src/helper.rs", "src/lib.rs"]);

        fs::write(tmp.0.join("tests/regression.rs"), "#[test]\nfn r() {}\n").unwrap();
        assert!(capture(&tmp.0, &rev, Role::Repairer).is_err());
    }

    #[test]
    fn rejects_denylisted_and_traversal_paths() {
        for bad in [
            "Cargo.toml",
            "Cargo.lock",
            "build.rs",
            "src/build.rs",
            "tests/Cargo.toml",
            "tests/Cargo.lock",
            ".git/hooks/pre-commit",
            "src/.git/config",
            "../src/lib.rs",
            "src/../tests/x.rs",
            "/src/lib.rs",
            "tests_evil/a.rs",
        ] {
            assert!(validate_path(bad, Role::Reproducer).is_err(), "{bad} should fail reproducer");
            assert!(validate_path(bad, Role::Repairer).is_err(), "{bad} should fail repairer");
        }
        assert!(validate_path("tests/regression.rs", Role::Reproducer).is_ok());
        assert!(validate_path("src/duration.rs", Role::Repairer).is_ok());
    }

    #[test]
    fn rejects_symlink_mode_binary_moved_head_and_empty_diff() {
        // Empty diff
        let empty = TempDir::new("empty");
        let rev = init_repo(&empty.0);
        assert!(capture(&empty.0, &rev, Role::Reproducer).is_err());

        // Symlink
        let sym = TempDir::new("symlink");
        let rev = init_repo(&sym.0);
        std::os::unix::fs::symlink(sym.0.join("src/lib.rs"), sym.0.join("tests/link.rs")).unwrap();
        assert!(capture(&sym.0, &rev, Role::Reproducer).is_err());

        // Mode change 100644 -> 100755
        let mode = TempDir::new("mode");
        let rev = init_repo(&mode.0);
        let p = mode.0.join("src/lib.rs");
        let mut perms = fs::metadata(&p).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&p, perms).unwrap();
        assert!(capture(&mode.0, &rev, Role::Repairer).is_err());

        // Binary untracked file
        let bin = TempDir::new("binary");
        let rev = init_repo(&bin.0);
        fs::write(bin.0.join("tests/blob.bin"), b"abc\0def").unwrap();
        assert!(capture(&bin.0, &rev, Role::Reproducer).is_err());

        // Nested build.rs
        let build = TempDir::new("buildrs");
        let rev = init_repo(&build.0);
        fs::write(build.0.join("src/build.rs"), "fn main() {}\n").unwrap();
        assert!(capture(&build.0, &rev, Role::Repairer).is_err());

        // Root Cargo.toml modification
        let cargo = TempDir::new("cargotoml");
        let rev = init_repo(&cargo.0);
        fs::write(cargo.0.join("Cargo.toml"), "[package]\nname = \"evil\"\n").unwrap();
        assert!(capture(&cargo.0, &rev, Role::Repairer).is_err());

        // Moved HEAD
        let moved = TempDir::new("moved");
        let rev = init_repo(&moved.0);
        fs::write(moved.0.join("src/lib.rs"), "pub fn add(a: i32, b: i32) -> i32 { a + b }\n").unwrap();
        git_cmd(&moved.0, &["add", "src/lib.rs"], None).unwrap();
        git_cmd(
            &moved.0,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-qm",
                "sneaky",
            ],
            None,
        )
        .unwrap();
        assert!(capture(&moved.0, &rev, Role::Repairer).is_err());
    }

    #[test]
    fn round_trip_extract_and_apply_with_target_dir() {
        let worker = TempDir::new("rt-worker");
        let verify = TempDir::new("rt-verify");
        let rev = init_repo(&worker.0);
        let vrev = clone_repo(&worker.0, &verify.0);
        assert_eq!(rev, vrev);

        // Simulate cargo test build artifacts inside target/.
        fs::create_dir_all(worker.0.join("target/debug")).unwrap();
        fs::write(worker.0.join("target/debug/artifact"), b"\0\x01\x02").unwrap();

        fs::write(worker.0.join("tests/existing.rs"), "#[test]\nfn ok() { assert_eq!(3, 3); }\n").unwrap();
        fs::write(worker.0.join("tests/regression.rs"), "#[test]\nfn regression() {}\n").unwrap();

        let extracted = capture(&worker.0, &rev, Role::Reproducer).unwrap();
        assert_eq!(extracted.files, vec!["tests/existing.rs", "tests/regression.rs"]);
        assert!(!extracted.patch.contains("target/"));

        let patch_file = worker.0.join("target/test.patch");
        fs::write(&patch_file, &extracted.patch).unwrap();
        let applied = apply_patch(&verify.0, &rev, &patch_file, Role::Reproducer).unwrap();
        assert_eq!(applied, vec!["tests/existing.rs", "tests/regression.rs"]);
        assert_eq!(
            fs::read_to_string(verify.0.join("tests/regression.rs")).unwrap(),
            "#[test]\nfn regression() {}\n"
        );
    }

    #[test]
    fn rejects_spoofed_patch_headers_and_allows_header_words_in_hunks() {
        let bad = "diff --git a/src/lib.rs b/src/lib.rs\nold mode 100644\nnew mode 100755\n";
        assert!(validate_patch_text(bad, Role::Repairer).is_err());

        let ok = "diff --git a/tests/r.rs b/tests/r.rs\nnew file mode 100644\nindex 0000000..1111111\n--- /dev/null\n+++ b/tests/r.rs\n@@ -0,0 +1,2 @@\n+#[test]\n+fn r() { let _ = \"old mode 100644 Binary files \"; }\n";
        assert!(validate_patch_text(ok, Role::Reproducer).is_ok());
    }

    #[test]
    fn rejects_tracked_target_file_modification() {
        let tmp = TempDir::new("tracked-target");
        let rev = init_repo(&tmp.0);
        fs::create_dir_all(tmp.0.join("target")).unwrap();
        fs::write(tmp.0.join("target/committed.txt"), "orig\n").unwrap();
        git_cmd(&tmp.0, &["add", "-f", "target/committed.txt"], None).unwrap();
        git_cmd(
            &tmp.0,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-qm",
                "track target file",
            ],
            None,
        )
        .unwrap();
        let tracked_rev = String::from_utf8(git_cmd(&tmp.0, &["rev-parse", "HEAD"], None).unwrap())
            .unwrap()
            .trim()
            .to_owned();
        assert_ne!(rev, tracked_rev);
        fs::write(tmp.0.join("target/committed.txt"), "tampered\n").unwrap();
        assert!(capture(&tmp.0, &tracked_rev, Role::Repairer).is_err());
        assert!(capture(&tmp.0, &tracked_rev, Role::Reproducer).is_err());
    }
}
