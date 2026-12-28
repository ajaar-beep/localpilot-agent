// ───────────────────────────── enchantment: task size, and splitting a list to fit it ─────────────────────────────
/// `k` small instructions with exactly checkable answers.
fn task_probe(k: usize, seed: usize) -> (String, Vec<String>) {
    let words = ["river", "stone", "maple", "cloud", "tiger", "lamp", "coral", "north"];
    let mut ask = String::from("Do every task below. Reply with one line per task as `number: answer`, nothing else.\n");
    let mut want = Vec::new();
    for i in 1..=k {
        let (a, b) = (13 + (seed * 7 + i * 29) % 80, 11 + (seed * 3 + i * 17) % 80);
        let (task, answer) = match i % 4 {
            1 => (format!("Add {} and {}.", a, b), (a + b).to_string()),
            2 => (format!("Which number is larger, {} or {}?", a, b + 100), (b + 100).to_string()),
            3 => { let w: Vec<&str> = (0..4).map(|j| words[(seed + i + j * 3) % words.len()]).collect(); (format!("Write the third word of: {}.", w.join(" ")), w[2].to_string()) }
            _ => { let code = format!("QX-{}", 1000 + (seed * 61 + i * 397) % 9000); (format!("Copy this code exactly: {}", code), code) }
        };
        ask.push_str(&format!("{}. {}\n", i, task)); want.push(answer);
    }
    (ask, want)
}
fn tasks_passed(reply: &str, want: &[String]) -> bool {
    want.iter().enumerate().all(|(i, answer)| reply.lines().any(|line| {
        let line = line.trim().trim_start_matches('*');
        let Some(rest) = line.strip_prefix(&(i + 1).to_string()) else { return false };
        rest.starts_with([':', '.', ')']) && rest.split(|c: char| !c.is_alphanumeric() && c != '-').any(|w| w.eq_ignore_ascii_case(answer))
    }))
}
/// Largest number of instructions that passes every run; None if cancelled.
async fn probe_tasks(client: &reqwest::Client, terminal: &mut Term, app: &mut App, runs: usize) -> Result<Option<usize>> {
    let mut best = 0;
    for k in [1usize, 2, 4, 6, 8, 12, 16, 24] {
        let mut ok = true;
        for run in 0..runs {
            app.status = format!("Calibrating tasks: {} at once ({}/{})", k, run + 1, runs);
            let (ask, want) = task_probe(k, k + run * 5);
            let r = call_model_stream(client, terminal, app, &[ChatMessage::simple("user", ask)], &[], (k * 40 + 500) as u32, "").await?;
            if r.cancelled { return Ok(None); }
            ok = !r.looped && tasks_passed(&r.content, &want);
            if !ok { break; }
        }
        app.log(format!("  {:<2} tasks at once {}", k, if ok { "pass" } else { "fail" }));
        if !ok { break; }
        best = k;
    }
    Ok(Some(best))
}
/// Runs the task probe for the loaded model and saves the result under its fingerprint.
async fn calibrate_tasks(client: &reqwest::Client, terminal: &mut Term, app: &mut App, arg: &str) -> Result<()> {
    if !is_local(&app.config.endpoint) || !["", "full"].contains(&arg) { return Ok(()); }
    let Some(fp) = fingerprint(client, &app.config).await else { return Ok(()) };
    if !confirm(app, terminal, "Also measure how many tasks this model follows in one message?".to_string())? { return Ok(()); }
    let temperature = app.config.temperature; app.config.temperature = 0.0; app.busy = true; app.busy_since = Instant::now();
    let result = probe_tasks(client, terminal, app, if arg == "full" { 3 } else { 1 }).await;
    app.config.temperature = temperature; app.busy = false; app.live.clear(); app.status = "Ready".into();
    let Some(k) = result? else { app.log("[task calibration stopped; nothing saved]"); return Ok(()) };
    app.store.set_setting(&format!("tasks.{}", fp), &k.to_string())?;
    app.log(format!("[calibrated: {} tasks at once (0 = none passed; lists are then left whole)]", k));
    Ok(())
}
/// The saved task size of the loaded model; 0 if unknown.
async fn task_limit(client: &reqwest::Client, app: &App) -> usize {
    if !is_local(&app.config.endpoint) { return 0; }
    let Some(fp) = fingerprint(client, &app.config).await else { return 0 };
    app.store.setting(&format!("tasks.{}", fp)).and_then(|v| v.parse().ok()).unwrap_or(0)
}
fn is_item(line: &str) -> bool {
    if line.starts_with("- ") || line.starts_with("* ") { return true; }
    let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
    rest.len() < line.len() && (rest.starts_with(". ") || rest.starts_with(") "))
}
/// Splits a prompt holding more than `k` list items. Every part keeps the text before and after
/// the list, word for word. None when there is nothing to split or the layout is unclear.
fn split_tasks(text: &str, k: usize) -> Option<Vec<String>> {
    if k == 0 || text.contains("```") { return None; }
    let text = text.replace("\r\n", "\n");
    let (mut head, mut items, mut tail) = (String::new(), Vec::<String>::new(), String::new());
    let mut blank = false;
    for line in text.split_inclusive('\n') {
        if is_item(line) {
            if !tail.is_empty() { return None; } // a second list or section: do not guess
            items.push(line.to_string()); blank = false;
        } else if items.is_empty() { head.push_str(line); }
        else if line.trim().is_empty() { blank = true; if tail.is_empty() { items.last_mut()?.push_str(line); } else { tail.push_str(line); } }
        else if !tail.is_empty() || (blank && !line.starts_with([' ', '\t'])) { tail.push_str(line); }
        else { items.last_mut()?.push_str(line); }
    }
    if items.len() <= k { return None; }
    Some(items.chunks(k).map(|group| {
        let mut part = head.clone();
        for item in group { part.push_str(item); if !item.ends_with('\n') { part.push('\n'); } }
        part.push_str(&tail);
        part.trim_end().to_string()
    }).collect())
}
/// Shows the parts, asks for approval (all at once or one by one) and sends them in order.
async fn run_planned(client: &reqwest::Client, terminal: &mut Term, app: &mut App, parts: Vec<String>, k: usize) -> Result<()> {
    let n = parts.len();
    for (i, part) in parts.iter().enumerate() { app.log(format!("── part {}/{} ──\n{}", i + 1, n, part)); }
    if !confirm(app, terminal, format!("Your list is longer than this model handled in calibration ({} at once). Send it as the {} parts above? (N sends it unchanged or cancels)", k, n))? {
        return Err(anyhow!("Not sent. To send it unchanged, set /split off and send again."));
    }
    let all = confirm(app, terminal, "Approve all parts now? (N asks before each part)".to_string())?;
    for (i, part) in parts.into_iter().enumerate() {
        if !all && !confirm(app, terminal, format!("Send part {}/{}?", i + 1, n))? { app.log(format!("[part {} skipped]", i + 1)); continue; }
        run_one(client, terminal, app, format!("[part {}/{}]\n{}", i + 1, n, part)).await;
        if app.status == "Cancelled" || app.status.starts_with("Error") { app.log(format!("[stopped after part {}/{}]", i + 1, n)); break; }
    }
    Ok(())
}

#[cfg(test)]
mod plan_tests {
    use super::*;
    #[test]
    fn probe_answers_are_checked_line_by_line() {
        let (ask, want) = task_probe(8, 3);
        assert!(ask.contains("8. "));
        let good: String = want.iter().enumerate().map(|(i, a)| format!("{}: {}\n", i + 1, a)).collect();
        assert!(tasks_passed(&good, &want));
        assert!(!tasks_passed(&good.replace("8: ", "9: "), &want));
    }
    #[test]
    fn a_long_list_is_split_with_the_shared_rules_in_every_part() {
        let text = "Rules: do not delete files.\n\n1. one\n   detail of one\n2. two\n3. three\n\nAnswer briefly.";
        let parts = split_tasks(text, 2).unwrap();
        assert_eq!(parts.len(), 2);
        for p in &parts { assert!(p.starts_with("Rules: do not delete files.") && p.ends_with("Answer briefly.")); }
        assert!(parts[0].contains("detail of one") && parts[0].contains("2. two") && parts[1].contains("3. three"));
        assert!(split_tasks(text, 3).is_none() && split_tasks(text, 0).is_none());
        assert!(split_tasks("- a\n- b\n\nThen:\n- c\n", 1).is_none());
    }
}
