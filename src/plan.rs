// ───────────────────────────── enchantment: task size, and splitting a list to fit it ─────────────────────────────
/// An instruction that code can check. The kinds follow IFEval (Zhou et al. 2023, arXiv 2311.07911).
#[derive(Clone, Copy)]
enum Rule { Include(&'static str), Forbid(&'static str), Twice(&'static str), NoComma, Start, End, Title, Bullets, Sentences, Placeholder, Bold, Words, Shout }
const OPENING: &str = "Here is the note.";
const CLOSING: &str = "That is all.";
impl Rule {
    fn ask(self) -> String {
        match self {
            Rule::Include(w) => format!("Use the word \"{}\".", w),
            Rule::Forbid(w) => format!("Never use the word \"{}\".", w),
            Rule::Twice(w) => format!("Use the word \"{}\" exactly two times.", w),
            Rule::NoComma => "Do not use any commas.".into(),
            Rule::Start => format!("Begin your answer with exactly: {}", OPENING),
            Rule::End => format!("End your answer with exactly: {}", CLOSING),
            Rule::Title => "Include a title wrapped in double angle brackets like <<title>>.".into(),
            Rule::Bullets => "Include exactly 3 bullet lines that start with \"* \".".into(),
            Rule::Sentences => "Write at least 4 sentences.".into(),
            Rule::Placeholder => "Include the placeholder [name] with its square brackets.".into(),
            Rule::Bold => "Mark at least one phrase with **double asterisks**.".into(),
            Rule::Words => "Write at least 60 words.".into(),
            Rule::Shout => "Write the word URGENT in capital letters.".into(),
        }
    }
    fn passes(self, reply: &str) -> bool {
        let reply = reply.trim();
        let count = |word: &str| reply.split(|c: char| !c.is_alphanumeric()).filter(|w| w.eq_ignore_ascii_case(word)).count();
        match self {
            Rule::Include(w) => count(w) >= 1,
            Rule::Forbid(w) => count(w) == 0,
            Rule::Twice(w) => count(w) == 2,
            Rule::NoComma => !reply.contains(','),
            Rule::Start => reply.starts_with(OPENING),
            Rule::End => reply.ends_with(CLOSING),
            Rule::Title => reply.split("<<").nth(1).is_some_and(|r| r.split_once(">>").is_some_and(|(t, _)| !t.trim().is_empty())),
            Rule::Bullets => reply.lines().filter(|l| l.trim_start().starts_with("* ")).count() == 3,
            Rule::Sentences => reply.split_inclusive(['.', '!', '?']).filter(|p| p.ends_with(['.', '!', '?']) && p.chars().any(char::is_alphabetic)).count() >= 4,
            Rule::Placeholder => reply.contains("[name]"),
            Rule::Bold => reply.split("**").nth(2).is_some(),
            Rule::Words => reply.split_whitespace().count() >= 60,
            Rule::Shout => reply.contains("URGENT"),
        }
    }
    fn kind(self) -> &'static str {
        match self {
            Rule::Include(_) => "include", Rule::Forbid(_) => "forbid", Rule::Twice(_) => "twice", Rule::NoComma => "no-comma",
            Rule::Start => "start", Rule::End => "end", Rule::Title => "title", Rule::Bullets => "bullets", Rule::Sentences => "sentences",
            Rule::Placeholder => "placeholder", Rule::Bold => "bold", Rule::Words => "words", Rule::Shout => "capitals",
        }
    }
}
/// One writing request carrying `k` rules (at most 24) that can all be met together.
fn task_probe(k: usize, seed: usize) -> (String, Vec<Rule>) {
    let include = ["river", "lantern", "maple", "compass", "copper", "harbor"];
    let forbid = ["very", "good", "thing", "nice", "really", "big"];
    let twice = ["violin", "meadow", "anchor", "pepper", "saddle"];
    let mut words = Vec::new();
    for i in 0..6 {
        let j = (i + seed) % 6;
        words.push(Rule::Include(include[j])); words.push(Rule::Forbid(forbid[j]));
        if i < 5 { words.push(Rule::Twice(twice[(i + seed) % 5])); }
    }
    let mut shape = vec![Rule::NoComma, Rule::Title, Rule::Sentences, Rule::End, Rule::Bullets, Rule::Start, Rule::Placeholder, Rule::Words, Rule::Bold, Rule::Shout];
    let turn = seed % shape.len(); shape.rotate_left(turn);
    let (mut a, mut b) = if seed % 2 == 0 { (words.into_iter(), shape.into_iter()) } else { (shape.into_iter(), words.into_iter()) };
    let mut rules = Vec::new();
    while rules.len() < k {
        let (x, y) = (a.next(), b.next());
        if x.is_none() && y.is_none() { break; }
        rules.extend(x); rules.extend(y);
    }
    rules.truncate(k);
    let mut ask = String::from("Write a short note about a village market. Follow every rule below.\n");
    for (i, rule) in rules.iter().enumerate() { ask.push_str(&format!("{}. {}\n", i + 1, rule.ask())); }
    (ask, rules)
}
/// The kinds of the rules the reply breaks; empty means every rule was followed.
fn broken_rules(reply: &str, rules: &[Rule]) -> Vec<&'static str> {
    if reply.trim().is_empty() { return vec!["empty reply"]; }
    rules.iter().filter(|r| !r.passes(reply)).map(|r| r.kind()).collect()
}
/// Largest number of instructions that passes every run; None if cancelled.
async fn probe_tasks(client: &reqwest::Client, terminal: &mut Term, app: &mut App, runs: usize) -> Result<Option<usize>> {
    let mut best = 0;
    for k in [1usize, 2, 4, 6, 8, 12, 16, 24] {
        let mut ok = true;
        for run in 0..runs {
            app.status = format!("Calibrating rules: {} at once ({}/{})", k, run + 1, runs);
            let (ask, rules) = task_probe(k, k + run * 5);
            let r = call_model_stream(client, terminal, app, &[ChatMessage::simple("user", ask)], &[], (k * 40 + 500) as u32, "").await?;
            if r.cancelled { return Ok(None); }
            let broken = broken_rules(&r.content, &rules);
            ok = !r.looped && broken.is_empty();
            if !ok { app.log(format!("     broke: {}", if broken.is_empty() { "repeating output".to_string() } else { broken.join(" ") })); }
            if !ok { break; }
        }
        app.log(format!("  {:<2} rules at once {}", k, if ok { "pass" } else { "fail" }));
        if !ok { break; }
        best = k;
    }
    Ok(Some(best))
}
/// Runs the task probe for the loaded model and saves the result under its fingerprint.
async fn calibrate_tasks(client: &reqwest::Client, terminal: &mut Term, app: &mut App, arg: &str) -> Result<()> {
    if !is_local(&app.config.endpoint) || !["", "full"].contains(&arg) { return Ok(()); }
    let Some(fp) = fingerprint(client, &app.config).await else { return Ok(()) };
    if !confirm(app, terminal, "Also measure how many instructions this model follows in one message?".to_string())? { return Ok(()); }
    let temperature = app.config.temperature; app.config.temperature = 0.0; app.busy = true; app.busy_since = Instant::now();
    let result = probe_tasks(client, terminal, app, if arg == "full" { 3 } else { 1 }).await;
    app.config.temperature = temperature; app.busy = false; app.live.clear(); app.status = "Ready".into();
    let Some(k) = result? else { app.log("[instruction calibration stopped; nothing saved]"); return Ok(()) };
    app.store.set_setting(&format!("tasks.{}", fp), &k.to_string())?;
    app.log(format!("[calibrated: {} instructions at once (0 = none passed; lists are then left whole)]", k));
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
    /// A reply that meets every rule given.
    fn satisfy(rules: &[Rule]) -> String {
        let mut body = String::new();
        for rule in rules {
            match *rule { Rule::Include(w) => body.push_str(&format!("{} ", w)), Rule::Twice(w) => body.push_str(&format!("{w} {w} ")), _ => {} }
        }
        format!("{}\n<<Market>>\n{}URGENT [name] **fresh bread**.\n* one\n* two\n* three\n{} A. B. C. {}", OPENING, body, "stall ".repeat(60), CLOSING)
    }
    #[test]
    fn every_probe_can_be_satisfied_and_breaches_are_named() {
        for k in [1, 2, 4, 6, 8, 12, 16, 24] {
            for seed in 0..60 {
                let (ask, rules) = task_probe(k, seed);
                assert_eq!(rules.len(), k);
                assert!(ask.contains(&format!("\n{}. ", k)));
                assert_eq!(broken_rules(&satisfy(&rules), &rules), Vec::<&str>::new(), "k={k} seed={seed}");
            }
        }
        assert_eq!(broken_rules("a, b", &[Rule::NoComma, Rule::Forbid("good")]), vec!["no-comma"]);
        assert_eq!(broken_rules("Good violin", &[Rule::Forbid("good"), Rule::Twice("violin")]), vec!["forbid", "twice"]);
        assert_eq!(broken_rules("", &[Rule::NoComma]), vec!["empty reply"]);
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
