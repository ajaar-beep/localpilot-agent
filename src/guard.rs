// ───────────────────────────── loop guard, input splitting, statistics ─────────────────────────────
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
