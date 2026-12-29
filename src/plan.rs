// ───────────────────────────── enchantment: task size, and splitting a list to fit it ─────────────────────────────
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
    let offered = confirm(app, terminal, format!("Your list is longer than this model handled in calibration ({} at once). Send it as the {} parts above? (N sends it unchanged or cancels)", k, n))?;
    record(app, "split", json!({"limit": k, "parts": n, "accepted": offered}));
    if !offered {
        return Err(anyhow!("Not sent. To send it unchanged, set /split off and send again."));
    }
    let all = confirm(app, terminal, "Approve all parts now? (N asks before each part)".to_string())?;
    for (i, part) in parts.into_iter().enumerate() {
        let send = all || confirm(app, terminal, format!("Send part {}/{}?", i + 1, n))?;
        record(app, "part", json!({"text": kept(&part), "index": i + 1, "parts": n, "sent": send, "approved_all": all}));
        if !send { app.log(format!("[part {} skipped]", i + 1)); continue; }
        run_labelled(client, terminal, app, format!("[part {}/{}]\n{}", i + 1, n, part)).await;
        if app.status == "Cancelled" || app.status.starts_with("Error") { app.log(format!("[stopped after part {}/{}]", i + 1, n)); break; }
    }
    Ok(())
}

#[cfg(test)]
mod plan_tests {
    use super::*;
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
