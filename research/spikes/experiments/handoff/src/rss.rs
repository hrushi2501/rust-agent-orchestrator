use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{collections::HashSet, process::Command, sync::mpsc, thread, time::Duration};
static CURRENT: AtomicUsize = AtomicUsize::new(0);
#[derive(Clone, Copy)]
pub enum Stage {
    Setup,
    Tests,
    Antigravity,
    Codex,
}
const LABELS: [&str; 4] = ["setup", "tests", "antigravity", "codex"];
pub fn stage(s: Stage) {
    CURRENT.store(s as usize, Ordering::Relaxed);
}
pub fn tree() -> Option<u64> {
    let o = Command::new("ps")
        .args(["-axo", "pid=,ppid=,rss="])
        .output()
        .ok()?;
    if !o.status.success() {
        return None;
    }
    let rows: Vec<_> = std::str::from_utf8(&o.stdout)
        .ok()?
        .lines()
        .filter_map(|l| {
            let mut fields = l.split_whitespace().map(str::parse::<u64>);
            Some((
                fields.next()?.ok()?,
                fields.next()?.ok()?,
                fields.next()?.ok()?,
            ))
        })
        .collect();
    let mut ids = HashSet::from([u64::from(std::process::id())]);
    loop {
        let n = ids.len();
        for &(pid, parent, _) in &rows {
            if ids.contains(&parent) {
                ids.insert(pid);
            }
        }
        if ids.len() == n {
            break;
        }
    }
    let total = rows
        .iter()
        .filter(|r| ids.contains(&r.0))
        .map(|r| r.2)
        .sum();
    (total > 0).then_some(total)
}
pub fn sample() -> impl FnOnce() -> Option<BTreeMap<&'static str, u64>> {
    let (stop, rx) = mpsc::channel();
    let task = thread::spawn(move || {
        let mut peaks = BTreeMap::new();
        loop {
            let label = LABELS[CURRENT.load(Ordering::Relaxed)];
            let peak = peaks.entry(label).or_insert(0u64);
            *peak = (*peak).max(tree()?);
            if !matches!(
                rx.recv_timeout(Duration::from_millis(100)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                break;
            }
        }
        Some(peaks)
    });
    move || {
        let _ = stop.send(());
        task.join().ok().flatten()
    }
}
