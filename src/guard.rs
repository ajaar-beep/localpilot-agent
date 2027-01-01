// ───────────────────────────── loop guard, input splitting, statistics ─────────────────────────────
/// Which parts of which files the model has seen, so it cannot overwrite a file blind.
#[derive(Default)]
struct ReadLog { files: std::collections::HashMap<PathBuf, (u64, Option<std::time::SystemTime>, Vec<(u64, u64)>)> }
impl ReadLog {
    fn stamp(path: &Path) -> Option<(u64, Option<std::time::SystemTime>)> { fs::metadata(path).ok().map(|m| (m.len(), m.modified().ok())) }
    fn read(&mut self, path: &Path, start: u64, end: u64) {
        let Some((len, time)) = Self::stamp(path) else { return };
        let entry = self.files.entry(path.to_path_buf()).or_insert_with(|| (len, time, Vec::new()));
        if (entry.0, entry.1) != (len, time) { *entry = (len, time, Vec::new()); }
        entry.2.push((start, end)); entry.2.sort_unstable();
    }
    /// The model wrote this content itself.
    fn wrote(&mut self, path: &Path) { if let Some((len, time)) = Self::stamp(path) { self.files.insert(path.to_path_buf(), (len, time, vec![(0, len)])); } }
    fn may_overwrite(&self, path: &Path) -> bool {
        let Some((len, time)) = Self::stamp(path) else { return true };
        if len == 0 { return true; }
        let Some((l, t, ranges)) = self.files.get(path) else { return false };
        let mut covered = 0; for &(start, end) in ranges { if start <= covered { covered = covered.max(end); } }
        (*l, *t) == (len, time) && covered >= len
    }
}
const UNREAD: &str = "Not written: this file exists and you have not read all of it. Change part of it with workspace_edit, or read it to the end with workspace_read first.";

#[derive(Default)]
struct LoopGuard { seen: Vec<String> }
impl LoopGuard {
    /// How many times this exact tool call has been requested in the current turn (including now).
    fn count(&mut self, name: &str, args: &str) -> usize {
        let sig = format!("{}\u{1}{}", name, args);
        self.seen.push(sig.clone());
        self.seen.iter().filter(|s| **s == sig).count()
    }
}
/// True if the text ends in one block repeated at least 4 times (and at least 200 characters in total).
fn is_looping(text: &str) -> bool {
    let c: Vec<char> = text.chars().rev().take(2000).collect(); // reversed tail
    for p in 1..=500 {
        let need = (p * 4).max(200);
        if need > c.len() { break; }
        if (p..need).all(|i| c[i] == c[i - p]) && c[..p].iter().any(|ch| ch.is_alphanumeric()) { return true; }
    }
    false
}
/// Normalises line endings, strips control characters and splits on line boundaries into parts of at most `max` bytes.
fn split_input(text: &str, max: usize) -> Vec<String> {
    let text = clean(&text.replace("\r\n", "\n").replace('\r', "\n"));
    let max = max.max(200);
    let mut parts = Vec::new(); let mut cur = String::new();
    for line in text.split_inclusive('\n') {
        let mut rest = line;
        while !rest.is_empty() {
            if !cur.is_empty() && cur.len() + rest.len() > max { parts.push(std::mem::take(&mut cur)); }
            let mut piece = head(rest, max);
            if piece.len() < rest.len() { if let Some(i) = piece.rfind(' ') { if i > max / 2 { piece = &piece[..=i]; } } }
            cur.push_str(piece); rest = &rest[piece.len()..];
        }
    }
    if !cur.trim().is_empty() { parts.push(cur); }
    parts
}
#[derive(Default)]
struct Stats { requests: u64, prompt: u64, output: u64, seconds: f64 }
