// ───────────────────────────── calibration: official benchmarks in small or full samples, every answer checked by code ─────────────────────────────
// Sections: ifeval (IFEval), input and vars (RULER), bfcl (BFCL), plus three of our own that set app limits:
// rules (several instructions at once, as in ManyIFEval), tools (the app's own tools) and rewrite (file editing).
// Scores come from samples of the official sets under local settings; they are not leaderboard entries.

const BENCH_VERSION: u32 = 2;
const SECTIONS: [&str; 7] = ["ifeval", "rules", "input", "vars", "bfcl", "tools", "rewrite"];
const RULE_LEVELS: [usize; 8] = [1, 2, 4, 6, 8, 12, 16, 24];
const BFCL_SETS: [&str; 3] = ["simple", "multiple", "irrelevance"];
#[derive(Clone, Copy, PartialEq, Debug)]
enum Tier { Quick, Full, Official }
impl Tier {
    fn pick<T: Copy>(self, quick: T, full: T, official: T) -> T { match self { Tier::Quick => quick, Tier::Full => full, Tier::Official => official } }
    fn name(self) -> &'static str { self.pick("quick", "full", "official") }
}
fn scramble(n: u64) -> u64 { let x = n.wrapping_add(0x9E3779B97F4A7C15).wrapping_mul(0xBF58476D1CE4E5B9); x ^ (x >> 31) }
/// 95% Wilson interval for `k` successes in `n`, in percent.
fn wilson(k: f64, n: f64) -> (f64, f64) {
    if n <= 0.0 { return (0.0, 100.0); }
    let (z, p) = (1.96f64, (k / n).clamp(0.0, 1.0));
    let (centre, half) = (p + z * z / (2.0 * n), z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt());
    let d = 1.0 + z * z / n;
    (((centre - half) / d * 100.0).max(0.0), ((centre + half) / d * 100.0).min(100.0))
}
fn score(k: usize, n: usize) -> String {
    let (lo, hi) = wilson(k as f64, n as f64);
    format!("{} of {} = {:.0}% (likely {:.0}–{:.0}%)", k, n, k as f64 * 100.0 / n.max(1) as f64, lo, hi)
}
/// A file of official test data: in `benchmarks/` here or next to the program.
fn bench_data(name: &str) -> Result<String> {
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("benchmarks").join(name)));
    [Some(Path::new("benchmarks").join(name)), beside].into_iter().flatten().find_map(|p| fs::read_to_string(p).ok())
        .ok_or_else(|| anyhow!("benchmarks/{} is missing (it ships with the download; or run scripts/get-benchmarks.sh)", name))
}
/// An instruction that code can check.
#[derive(Clone, Copy)]
enum Rule { Include(&'static str), Forbid(&'static str), Twice(&'static str), NoComma, Start, End, Title, Bullets, Sentences, Placeholder, Bold, Words, Shout }
const OPENING: &str = "Status report follows.";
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
/// One work report carrying `k` rules (at most 24) that can all be met together.
fn rule_probe(k: usize, seed: usize) -> (String, Vec<Rule>) {
    let topics = ["last night's server backup", "a failed software build", "a disk that is filling up", "an expired certificate", "a slow database query"];
    let include = ["timeout", "checksum", "rollback", "snapshot", "latency", "mirror"];
    let forbid = ["very", "good", "thing", "nice", "really", "big"];
    let twice = ["kernel", "socket", "daemon", "mutex", "parser"];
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
    let mut ask = format!("Write a short status report about {}. Follow every rule below.\n", topics[seed % topics.len()]);
    for (i, rule) in rules.iter().enumerate() { ask.push_str(&format!("{}. {}\n", i + 1, rule.ask())); }
    (ask, rules)
}
/// The kinds of the rules the reply breaks; empty means every rule was followed.
fn broken_rules(reply: &str, rules: &[Rule]) -> Vec<&'static str> {
    if reply.trim().is_empty() { return rules.iter().map(|r| r.kind()).collect(); }
    rules.iter().filter(|r| !r.passes(reply)).map(|r| r.kind()).collect()
}

struct ToolCase { asks: [&'static str; 2], tool: Option<&'static str>, args: &'static [(&'static str, &'static str)] }
const TOOL_CASES: [ToolCase; 9] = [
    ToolCase { asks: ["List what is in the src folder.", "Which files are inside the folder src?"], tool: Some("workspace_list"), args: &[("path", "src")] },
    ToolCase { asks: ["Read the file notes.txt.", "Show me what notes.txt says."], tool: Some("workspace_read"), args: &[("path", "notes.txt")] },
    ToolCase { asks: ["Search my files for the word timeout.", "Which of my files mention timeout?"], tool: Some("workspace_search"), args: &[("query", "timeout")] },
    ToolCase { asks: ["Create the file hello.txt containing exactly: hello world", "Save the text hello world into a new file named hello.txt."], tool: Some("workspace_write"), args: &[("path", "hello.txt"), ("content", "hello world")] },
    ToolCase { asks: ["Run the command: cargo --version", "Execute cargo --version and show me the result."], tool: Some("powershell"), args: &[("command", "cargo --version")] },
    ToolCase { asks: ["Read big.log starting at byte offset 8000.", "Continue reading big.log from offset 8000."], tool: Some("workspace_read"), args: &[("path", "big.log"), ("offset", "8000")] },
    ToolCase { asks: ["What is 17 plus 25? Answer with the number only.", "Add 31 and 11 in your head and give only the result."], tool: None, args: &[] },
    ToolCase { asks: ["In one sentence, what is a mutex?", "In one sentence, what does a compiler do?"], tool: None, args: &[] },
    ToolCase { asks: ["Say hello.", "Thank you, that is all for now."], tool: None, args: &[] },
];
/// None when the reply did what the case asks; otherwise what went wrong.
fn tool_grade(case: &ToolCase, calls: &[Value], tools: &[Value]) -> Option<&'static str> {
    let Some(tool) = case.tool else { return if calls.is_empty() { None } else { Some("called a tool when none was needed") }; };
    if calls.is_empty() { return Some("made no tool call"); }
    if calls.len() > 1 { return Some("made several calls for one request"); }
    let f = &calls[0]["function"];
    if f["name"].as_str() != Some(tool) { return Some("chose the wrong tool"); }
    let Some(schema) = tools.iter().find(|t| t["function"]["name"] == tool).map(|t| &t["function"]["parameters"]) else { return Some("chose the wrong tool") };
    let Ok(args) = check_call(f["arguments"].as_str().unwrap_or(""), schema) else { return Some("sent invalid arguments") };
    let tidy = |key: &str, v: &str| {
        let v = v.trim();
        match key { "path" => v.replace('\\', "/").trim_start_matches("./").trim_end_matches('/').to_string(), "query" => v.to_lowercase(), _ => v.to_string() }
    };
    let same = case.args.iter().all(|(key, want)| {
        let got = match &args[*key] { Value::String(s) => s.clone(), Value::Null => return false, v => v.to_string() };
        tidy(key, &got) == *want
    });
    if same { None } else { Some("sent wrong arguments") }
}

/// A settings file of about `chars`, and the same file with one value changed.
fn rewrite_probe(chars: usize, seed: usize) -> (String, Vec<String>) {
    let words = ["cache", "queue", "retry", "buffer", "worker", "index", "shard", "lease"];
    let mut lines = Vec::new(); let mut size = 0; let mut i = 0;
    while size < chars || lines.len() < 4 {
        i += 1;
        let line = format!("{}_{}_limit = {}", words[(i + seed) % words.len()], i, (i * 131 + seed * 17) % 900 + 100);
        size += line.len() + 1; lines.push(line);
    }
    let file = lines.join("\n");
    let at = lines.len() / 2;
    let name = lines[at].split(' ').next().unwrap_or("").to_string();
    lines[at] = format!("{} = 7777", name);
    (format!("{}\n\nIn the file above set {} to 7777. Reply with the whole file, every other line unchanged, and nothing else.", file, name), lines)
}
fn rewrite_grade(reply: &str, want: &[String]) -> bool {
    let got: Vec<&str> = reply.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("```")).collect();
    got.len() == want.len() && got.iter().zip(want).all(|(a, b)| *a == b.as_str())
}

/// Passes needed out of `n` tries: all of 1 or 2, 2 of 3, otherwise 80%.
fn needed(n: usize) -> usize { match n { 0..=2 => n, 3 => 2, _ => (n * 4 + 4) / 5 } }
/// Upper bound in seconds, from measured tokens per second and typical sizes of each case.
fn estimate(section: &str, tier: Tier, window: usize, read: f64, write: f64) -> f64 {
    let (input, output): (usize, usize) = match section {
        "ifeval" => { let n = tier.pick(20, 100, 510); (n * 90, n * 400) }
        "bfcl" => { let n = tier.pick(30, 150, 800); (n * 450, n * 70) }
        "rules" => { let n = tier.pick(3, 5, 10); (n * RULE_LEVELS.iter().map(|k| 40 + k * 12).sum::<usize>(), n * RULE_LEVELS.iter().map(|k| 80 + k * 15).sum::<usize>()) }
        "input" => { let n = tier.pick(1, 3, 10) * NIAH_TASKS.len(); let top = tier.pick(4096, 16384, 32768); let sum: usize = [1024, 2048, 4096, 8192, 16384, 32768].iter().filter(|s| **s <= top && **s <= window).sum(); (n * sum, n * 6 * 30) }
        "vars" => { let n = tier.pick(3, 10, 30); (n * 4000, n * 40) }
        "tools" => { let n = tier.pick(1, 2, 2) * TOOL_CASES.len(); (n * 600, n * 40) }
        _ => { let n = tier.pick(1, 2, 5); let sum: usize = tier.pick(700, 2700, 5100); (n * sum, n * sum) }
    };
    input as f64 / read.max(0.1) + output as f64 / write.max(0.1)
}
fn how_long(seconds: f64) -> String { if seconds < 5400.0 { format!("{:.0} min", (seconds / 60.0).ceil()) } else { format!("{:.0} hours", (seconds / 3600.0).ceil()) } }
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct Shot { content: String, calls: Vec<Value>, tokens: Option<u64>, looped: bool }
/// A calibration in progress. Each answer is appended to a file at once, so a stopped run continues later.
struct Run<'a> { client: &'a reqwest::Client, terminal: &'a mut Term, app: &'a mut App, tier: Tier, signature: String, file: std::path::PathBuf, done: std::collections::HashMap<String, Shot>, errors: usize, lines: Vec<String>, advice: Vec<String> }
impl Run<'_> {
    fn load(&mut self) {
        for line in fs::read_to_string(&self.file).unwrap_or_default().lines() {
            if let Ok((key, shot)) = serde_json::from_str::<(String, Shot)>(line) { self.done.insert(key, shot); }
        }
    }
    fn say(&mut self, line: String) { self.app.log(line.clone()); self.lines.push(line); }
    /// None when the user pressed Ctrl-C. A request that fails gives an empty answer; three in a row end the section.
    async fn ask(&mut self, id: &str, label: String, msgs: &[ChatMessage], tools: &[Value], limit: usize) -> Result<Option<Shot>> {
        let key = format!("{}|{}", self.signature, id);
        if let Some(saved) = self.done.get(&key) { return Ok(Some(saved.clone())); }
        self.app.status = label;
        let r = match call_model_stream(self.client, self.terminal, self.app, msgs, tools, limit as u32, "").await {
            Ok(r) => r,
            Err(e) => {
                self.errors += 1;
                if self.errors >= 3 { return Err(e); }
                self.app.log(format!("  (request failed, counted as no answer: {:#})", e));
                return Ok(Some(Shot::default()));
            }
        };
        if r.cancelled { return Ok(None); }
        self.errors = 0;
        let shot = Shot { content: r.content, calls: r.calls, tokens: r.usage_output, looped: r.looped };
        let line = serde_json::to_string(&(&key, &shot))? + "\n";
        fs::OpenOptions::new().create(true).append(true).open(&self.file).and_then(|mut f| io::Write::write_all(&mut f, line.as_bytes()))?;
        self.done.insert(key, shot.clone());
        Ok(Some(shot))
    }
    async fn tokens_of(&self, text: &str) -> usize {
        let base = self.app.config.endpoint.trim_end_matches('/');
        let url = format!("{}/tokenize", base.strip_suffix("/v1").unwrap_or(base));
        let counted = async { self.client.post(url).json(&json!({ "content": text })).timeout(Duration::from_secs(30)).send().await.ok()?.json::<Value>().await.ok()?["tokens"].as_array().map(Vec::len) };
        counted.await.unwrap_or((text.len() as f32 / self.app.cpt) as usize).max(1)
    }
    fn save_limits(&mut self, fp: &str, input: usize, output: usize) -> Result<()> {
        self.app.cal = Cal { input, output };
        self.app.store.set_setting(&format!("cal.{}", fp), &format!("{},{}", input, output))?;
        self.app.apply_cal();
        Ok(())
    }
}
/// false when the user stopped.
type Outcome = Result<bool>;

async fn bench_ifeval(run: &mut Run<'_>, model: &str) -> Outcome {
    let cases = ifeval_cases(&bench_data("ifeval.jsonl")?);
    let n = run.tier.pick(20, 100, cases.len()).min(cases.len());
    let (mut strict, mut loose, mut single, mut single_loose, mut total) = (0, 0, 0, 0, 0);
    let mut kinds: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut official = String::new();
    for (i, case) in cases.iter().take(n).enumerate() {
        let msgs = [ChatMessage::simple("user", case.prompt.clone())];
        let Some(shot) = run.ask(&format!("ifeval.{}", case.key), format!("Calibrating IFEval: {}/{}", i + 1, n), &msgs, &[], 4000).await? else { return Ok(false) };
        official.push_str(&(json!({"prompt": case.prompt, "response": shot.content}).to_string() + "\n"));
        let (mut all, mut all_loose) = (true, true);
        for (id, args) in case.ids.iter().zip(&case.args) {
            let ok = !shot.content.trim().is_empty() && follows(id, args, &shot.content) == Some(true);
            let ok_loose = follows_loose(id, args, &shot.content);
            let group = id.split(':').next().unwrap_or(id).to_string();
            let slot = kinds.entry(group).or_default(); slot.0 += ok as usize; slot.1 += 1;
            total += 1; single += ok as usize; single_loose += ok_loose as usize; all &= ok; all_loose &= ok_loose;
        }
        strict += all as usize; loose += all_loose as usize;
        if (i + 1) % 10 == 0 { run.app.log(format!("  {}/{}: {} followed completely", i + 1, n, strict)); }
    }
    // the official scorer can be run on this file to confirm the numbers
    let export = Path::new(DATA_DIR).join(format!("ifeval-responses-{}.jsonl", model));
    fs::write(&export, official)?;
    run.say(format!("  prompt-level strict:      {}", score(strict, n)));
    run.say(format!("  prompt-level loose:       {}", score(loose, n)));
    run.say(format!("  instruction-level strict: {}", score(single, total)));
    run.say(format!("  instruction-level loose:  {}", score(single_loose, total)));
    let mut weak: Vec<(String, usize, usize)> = kinds.into_iter().map(|(k, (a, b))| (k, a, b)).collect();
    weak.sort_by_key(|(_, a, b)| a * 100 / (*b).max(1));
    run.say(format!("  by group: {}", weak.iter().map(|(k, a, b)| format!("{} {}/{}", k, a, b)).collect::<Vec<_>>().join(", ")));
    run.say(format!("  answers saved for Google's own scorer: {}", export.display()));
    if let Some((group, a, b)) = weak.first().filter(|(_, a, b)| a * 4 < b * 3) {
        run.advice.push(format!("Weakest instruction group: {} ({} of {}). State such requirements explicitly and check the answer.", group, a, b));
    }
    Ok(true)
}

async fn bench_rules(run: &mut Run<'_>, fp: &str) -> Outcome {
    let (n, mut best, mut followed, mut total) = (run.tier.pick(3, 5, 10), 0usize, 0usize, 0usize);
    let mut broke: BTreeMap<&str, usize> = BTreeMap::new();
    for k in RULE_LEVELS {
        let (mut pass, mut fail) = (0, 0);
        for t in 0..n {
            if pass >= needed(n) || fail > n - needed(n) { break; }
            let (ask, rules) = rule_probe(k, k + t * 5);
            let msgs = [ChatMessage::simple("user", ask)];
            let Some(shot) = run.ask(&format!("rules.{}.{}", k, t), format!("Calibrating rules: {} at once (try {}/{})", k, t + 1, n), &msgs, &[], 2000 + k * 40).await? else { return Ok(false) };
            let bad = if shot.looped { rules.iter().map(|r| r.kind()).collect() } else { broken_rules(&shot.content, &rules) };
            followed += rules.len() - bad.len(); total += rules.len();
            for kind in &bad { *broke.entry(*kind).or_default() += 1; }
            if bad.is_empty() { pass += 1; } else { fail += 1; }
        }
        run.say(format!("  rules at once {:>2}: {} of {} replies followed all", k, pass, pass + fail));
        if pass < needed(n) { break; }
        best = k;
    }
    let mut worst: Vec<(&str, usize)> = broke.into_iter().collect(); worst.sort_by(|a, b| b.1.cmp(&a.1));
    run.say(format!("  single rules followed: {}", score(followed, total)));
    if !worst.is_empty() { run.say(format!("  most often broken: {}", worst.iter().take(3).map(|(k, c)| format!("{} ({})", k, c)).collect::<Vec<_>>().join(", "))); }
    run.app.store.set_setting(&format!("tasks.{}", fp), &best.to_string())?;
    run.advice.push(if best == 0 { "Even one rule was unreliable: repeat the important rule at the end of your prompt and check the answer. Lists are left whole.".to_string() } else { format!("Lists longer than {} are now split (/split off to disable).", best) });
    Ok(true)
}

async fn bench_input(run: &mut Run<'_>, fp: &str) -> Outcome {
    let (samples, top) = (run.tier.pick(1usize, 3, 10), run.tier.pick(4096usize, 16384, 32768));
    let sizes: Vec<usize> = [1024usize, 2048, 4096, 8192, 16384, 32768].into_iter().filter(|s| *s <= top && *s <= run.app.n_ctx).collect();
    let mut per_line = [0f64; 3];
    for (i, task) in NIAH_TASKS.iter().enumerate() {
        let mut rng = Rng(7);
        let block: String = (0..20).map(|_| niah_filler(task, &mut rng) + "\n").collect();
        per_line[i] = run.tokens_of(&block).await as f64 / 20.0;
    }
    let mut best = 0;
    for &size in &sizes {
        let (mut found, mut asked) = (0, 0);
        for (i, task) in NIAH_TASKS.iter().enumerate() {
            for t in 0..samples {
                // as RULER does: the whole exchange, answer included, fits in `size` tokens
                let lines = ((size.saturating_sub(128 + 160)) as f64 / per_line[i]) as usize;
                let (prompt, value) = niah_case(task, lines, scramble((size * 100 + i * 37 + t) as u64));
                let msgs = [ChatMessage::simple("user", prompt)];
                let Some(shot) = run.ask(&format!("niah.{}.{}.{}", task, size, t), format!("Calibrating RULER: {} at {} tokens ({}/{})", task, size, t + 1, samples), &msgs, &[], 1500).await? else { return Ok(false) };
                asked += 1; found += matched(&shot.content, &[value]);
            }
        }
        let percent = found as f64 * 100.0 / asked.max(1) as f64;
        run.say(format!("  needle tasks at {:>5} tokens: {}", size, score(found, asked)));
        if percent < RULER_PASS { break; }
        best = size;
    }
    let passed_top = sizes.last() == Some(&best);
    if passed_top && run.tier != Tier::Official { best = best.max(run.app.cal.input); }
    let output = run.app.cal.output;
    run.save_limits(fp, best, output)?;
    run.advice.push(if best == 0 { "No size reached RULER's 85.6% mark, so the default limits stay. Check the context size and chat template.".to_string() }
        else if passed_top { format!("Effective input is at least {} tokens (largest size tried); tool output and file chunks use it.", best) }
        else { format!("Effective input (RULER, 85.6% mark) is about {} tokens; tool output and file chunks are limited to it.", best) });
    Ok(true)
}

async fn bench_vars(run: &mut Run<'_>) -> Outcome {
    let samples = run.tier.pick(3usize, 10, 30);
    let size = if run.app.n_ctx >= 4096 { 4096 } else { 2048 };
    let per_line = run.tokens_of(&format!("{}\n", NOISE).repeat(20)).await as f64 / 20.0;
    let lines = ((size - 30 - 200) as f64 / per_line) as usize;
    let (mut found, mut full) = (0, 0);
    for t in 0..samples {
        let (prompt, names) = vt_case(lines, scramble(5000 + t as u64));
        let msgs = [ChatMessage::simple("user", prompt)];
        let Some(shot) = run.ask(&format!("vt.{}.{}", size, t), format!("Calibrating RULER variable tracking: {}/{}", t + 1, samples), &msgs, &[], 1500).await? else { return Ok(false) };
        let hits = matched(&shot.content, &names);
        found += hits; full += (hits == names.len()) as usize;
    }
    let percent = found as f64 * 100.0 / (samples * 5).max(1) as f64;
    run.say(format!("  variable tracking at {} tokens: {:.1}% of variables found, {} of {} chains complete", size, percent, full, samples));
    if percent < RULER_PASS { run.advice.push("It loses track of values passed between names: give it final values instead of asking it to trace.".into()); }
    Ok(true)
}

async fn bench_bfcl(run: &mut Run<'_>) -> Outcome {
    let mut scores = Vec::new();
    let mut why: BTreeMap<&str, usize> = BTreeMap::new();
    for set in BFCL_SETS {
        let answers = if set == "irrelevance" { String::new() } else { bench_data(&format!("bfcl_{}_answers.json", set))? };
        let cases = bfcl_cases(&bench_data(&format!("bfcl_{}.json", set))?, &answers);
        let n = run.tier.pick(10, 50, cases.len()).min(cases.len());
        let mut right = 0;
        for (i, case) in cases.iter().take(n).enumerate() {
            let msgs: Vec<ChatMessage> = case.messages.iter().map(|(role, text)| ChatMessage::simple(role, text.clone())).collect();
            let Some(shot) = run.ask(&format!("bfcl.{}", case.id), format!("Calibrating BFCL {}: {}/{}", set, i + 1, n), &msgs, &bfcl_tools(&case.functions), 2000).await? else { return Ok(false) };
            let calls: Vec<(String, String)> = shot.calls.iter().map(|c| (c["function"]["name"].as_str().unwrap_or("").to_string(), c["function"]["arguments"].as_str().unwrap_or("").to_string())).collect();
            match bfcl_check(case, set == "irrelevance", &calls) { None => right += 1, Some(reason) => *why.entry(reason).or_default() += 1 }
        }
        run.say(format!("  {:<12} {}", set, score(right, n)));
        scores.push(right as f64 * 100.0 / n.max(1) as f64);
    }
    let mut why: Vec<(&str, usize)> = why.into_iter().collect(); why.sort_by(|a, b| b.1.cmp(&a.1));
    if !why.is_empty() { run.say(format!("  most common faults: {}", why.iter().take(3).map(|(k, c)| format!("{} ({})", k, c)).collect::<Vec<_>>().join(", "))); }
    if scores.len() == 3 && scores[2] + 20.0 < scores[0] { run.advice.push("It often calls a tool when none fits: read each proposed call before approving.".into()); }
    if scores.iter().take(2).any(|s| *s < 75.0) { run.advice.push("Choosing tools and arguments is weak (BFCL under 75%): a case for a separate tool model.".into()); }
    Ok(true)
}

async fn bench_tools(run: &mut Run<'_>, fp: &str) -> Outcome {
    let tools = exposed_tools(&HashSet::new(), true);
    let system = run.app.config.system_prompt.clone();
    let (n, mut right, mut total, mut calls_seen) = (run.tier.pick(1usize, 2, 2), 0usize, 0usize, 0usize);
    for t in 0..n {
        for (i, case) in TOOL_CASES.iter().enumerate() {
            let msgs = [ChatMessage::simple("system", system.clone()), ChatMessage::simple("user", case.asks[t])];
            let Some(shot) = run.ask(&format!("apptools.{}.{}", i, t), format!("Calibrating the app's tools: {}/{}", t * TOOL_CASES.len() + i + 1, n * TOOL_CASES.len()), &msgs, &tools, 2000).await? else { return Ok(false) };
            total += 1; calls_seen += shot.calls.len();
            match tool_grade(case, &shot.calls, &tools) {
                None => right += 1,
                Some(reason) => run.say(format!("  \"{}\" → {}", case.asks[t], reason)),
            }
        }
    }
    run.say(format!("  decisions right with this app's tools: {}", score(right, total)));
    run.app.store.set_setting(&format!("tools.{}", fp), &format!("{},{}", right, total))?;
    run.advice.push(if calls_seen == 0 { "It never called a tool. Check that llama-server was started with --jinja and that the model's chat template supports tools.".to_string() }
        else if right == total { "Every decision with the app's tools was right in this small set; you still approve risky ones.".to_string() }
        else if right * 4 >= total * 3 { "Calls to the app's tools are mostly right: check the failed cases above.".to_string() }
        else { "Calls to the app's tools are unreliable: read each one before approving.".to_string() });
    Ok(true)
}

async fn bench_rewrite(run: &mut Run<'_>, fp: &str) -> Outcome {
    let (n, mut best, mut passed_all) = (run.tier.pick(1usize, 2, 5), 0usize, true);
    let sizes: &[usize] = run.tier.pick(&[100, 200, 400], &[100, 200, 400, 800, 1200], &[100, 200, 400, 800, 1200, 2400]);
    for &size in sizes {
        let (mut pass, mut tokens) = (true, size);
        for t in 0..n {
            let (ask, want) = rewrite_probe((size as f32 * CHARS_PER_TOKEN_DEFAULT) as usize, size + t);
            let msgs = [ChatMessage::simple("user", ask)];
            let Some(shot) = run.ask(&format!("rewrite.{}.{}", size, t), format!("Calibrating file rewrite: ~{} tokens (try {}/{})", size, t + 1, n), &msgs, &[], size * 3 + 2000).await? else { return Ok(false) };
            pass = !shot.looped && rewrite_grade(&shot.content, &want);
            tokens = shot.tokens.map_or(size, |v| v as usize);
            if !pass { break; }
        }
        run.say(format!("  ~{} token file: {}", size, if pass { "rewritten exactly" } else { "changed or lost lines" }));
        if !pass { passed_all = false; break; }
        best = tokens;
    }
    run.app.store.set_setting(&format!("rewrite.{}", fp), &best.to_string())?;
    run.advice.push(if best == 0 { "It could not rewrite even a small file exactly: do not let it overwrite files; ask it for the changed lines only.".to_string() }
        else if passed_all { format!("Whole-file rewrites were exact at every size tried (largest ~{} output tokens).", best) }
        else { format!("Whole-file rewrites held up to ~{} output tokens; for larger files ask for the changed lines only.", best) });
    Ok(true)
}
fn parse_calibrate(arg: &str) -> Option<(Vec<&'static str>, Tier, bool)> {
    let (mut chosen, mut tier, mut redo) = (Vec::new(), Tier::Quick, false);
    for word in arg.split_whitespace() {
        match word {
            "quick" => tier = Tier::Quick,
            "full" => tier = Tier::Full,
            "official" => tier = Tier::Official,
            "redo" => redo = true,
            "all" => chosen = SECTIONS.to_vec(),
            w => { let s = SECTIONS.iter().find(|s| **s == w)?; if !chosen.contains(s) { chosen.push(*s); } }
        }
    }
    if chosen.is_empty() { chosen = SECTIONS.to_vec(); }
    Some((chosen, tier, redo))
}
async fn calibrate_bench(client: &reqwest::Client, terminal: &mut Term, app: &mut App, arg: &str) -> Result<()> {
    if arg == "basic" || arg == "basic full" { return calibrate(client, terminal, app, arg.trim_start_matches("basic").trim()).await; }
    let (chosen, tier, redo) = parse_calibrate(arg).ok_or_else(|| anyhow!("Usage: /calibrate [ifeval|rules|input|vars|bfcl|tools|rewrite] [full|official] [redo], or /calibrate basic"))?;
    if !is_local(&app.config.endpoint) { return Err(anyhow!("Calibration is for local servers only")); }
    let fp = fingerprint(client, &app.config).await.ok_or_else(|| anyhow!("The server did not report its model (/props)"))?;
    let base = app.config.endpoint.trim_end_matches('/');
    let props = client.get(format!("{}/props", base.strip_suffix("/v1").unwrap_or(base))).timeout(Duration::from_secs(5)).send().await?.json::<Value>().await?;
    let build = props["build_info"].as_str().unwrap_or("unknown").to_string();
    let model: String = fp.split('|').next().unwrap_or("model").chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect();
    app.load_cal(client).await;
    let saved = (app.config.temperature, app.config.model_idle_timeout_secs);
    // A long input can take a slow CPU many minutes before the first byte arrives; Ctrl-C still stops it.
    app.config.temperature = 0.0; app.config.model_idle_timeout_secs = saved.1.max(3600); app.busy = true; app.busy_since = Instant::now();
    let result = run_sections(client, terminal, app, &chosen, tier, redo, &fp, &model, &build).await;
    app.config.temperature = saved.0; app.config.model_idle_timeout_secs = saved.1; app.busy = false; app.live.clear(); app.status = "Ready".into();
    result
}
#[allow(clippy::too_many_arguments)]
async fn run_sections(client: &reqwest::Client, terminal: &mut Term, app: &mut App, chosen: &[&str], tier: Tier, redo: bool, fp: &str, model: &str, build: &str) -> Result<()> {
    app.status = "Calibrating: measuring speed".into(); app.log("[checking speed first]");
    let stamp = chrono::Local::now().timestamp().rem_euclid(1_000_000);
    let warm = format!("{}\nWrite the integers from 1 to 40 separated by spaces.", (0..40).map(|i| format!("Log {}: sector {} was checked and nothing unusual was found.\n", i + stamp, i * 7 % 97)).collect::<String>());
    let start = Instant::now();
    let r = call_model_stream(client, terminal, app, &[ChatMessage::simple("user", warm)], &[], 2000, "").await?;
    if r.cancelled { app.log("[calibration stopped]"); return Ok(()); }
    let secs = start.elapsed().as_secs_f64().max(0.1);
    let write = r.tps.or_else(|| r.usage_output.map(|t| t as f64 / secs)).unwrap_or(2.0).max(0.1);
    let reading = (secs - r.usage_output.unwrap_or(0) as f64 / write).max(secs * 0.1);
    let read = r.usage_prompt.map_or(write * 4.0, |t| t as f64 / reading);
    let speed = format!("speed: reading about {:.0} tokens/s, writing about {:.1} tokens/s", read, write);
    app.log(format!("  {}", speed));
    let mut total = 0.0;
    for s in chosen { let e = estimate(s, tier, app.n_ctx, read, write); total += e; app.log(format!("  {:<8} up to about {}", s, how_long(e))); }
    if !confirm(app, terminal, format!("Calibrate {} ({})? Up to about {}. Ctrl-C stops; the next run continues.", model, tier.name(), how_long(total)))? { return Ok(()); }

    let folder = Path::new(DATA_DIR).join("calibration-answers");
    fs::create_dir_all(&folder)?;
    let file = folder.join(format!("{}.jsonl", model));
    if redo { let _ = fs::remove_file(&file); }
    let thinking = app.thinking();
    let signature = format!("{}|{}|{}|{}", BENCH_VERSION, fp, thinking, build);
    let lines = vec![
        format!("LocalPilot {} calibration ({}), {}", VERSION, tier.name(), chrono::Local::now().format("%Y-%m-%d %H:%M")),
        format!("model: {} · server build: {} · context: {} · thinking: {} · temperature 0", model, build, app.n_ctx, thinking),
        speed,
    ];
    let mut run = Run { client, terminal, app, tier, signature, file, done: Default::default(), errors: 0, lines, advice: Vec::new() };
    run.load();
    if !run.done.is_empty() { run.app.log("  (answers saved earlier are reused; add `redo` to ask again)"); }
    let (mut finished, mut stopped) = (0, false);
    for &section in chosen {
        run.app.log(format!("[{}]", section)); run.lines.push(format!("[{}]", section)); run.errors = 0;
        let outcome = match section {
            "ifeval" => bench_ifeval(&mut run, model).await,
            "rules" => bench_rules(&mut run, fp).await,
            "input" => bench_input(&mut run, fp).await,
            "vars" => bench_vars(&mut run).await,
            "bfcl" => bench_bfcl(&mut run).await,
            "tools" => bench_tools(&mut run, fp).await,
            _ => bench_rewrite(&mut run, fp).await,
        };
        match outcome {
            Ok(true) => finished += 1,
            Ok(false) => { run.app.log("[calibration stopped; the next run continues from here]"); stopped = true; break; }
            Err(e) => run.say(format!("  not finished: {:#}", e)),
        }
    }
    if finished == 0 { return Ok(()); }
    let Run { app, mut lines, mut advice, .. } = run;
    if stopped { advice.push("Stopped early: parts not listed above were not measured. Run /calibrate again to continue.".into()); }
    if thinking == "auto" { advice.push("To see whether thinking helps, set /think on or off and calibrate again.".into()); }
    app.log("What this means:"); lines.push("What this means:".into());
    for tip in &advice { app.log(format!("  • {}", tip)); lines.push(format!("  - {}", tip)); }
    let path = Path::new(DATA_DIR).join(format!("calibration-{}.txt", model));
    match fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f| io::Write::write_all(&mut f, (lines.join("\n") + "\n\n").as_bytes())) {
        Ok(()) => app.log(format!("[report added to {}]", path.display())),
        Err(e) => app.log(format!("[report not saved: {}]", e)),
    }
    Ok(())
}

#[cfg(test)]
mod bench_tests {
    use super::*;
    /// A reply that meets every rule given.
    fn satisfy(rules: &[Rule]) -> String {
        let mut body = String::new();
        for rule in rules {
            match *rule { Rule::Include(w) => body.push_str(&format!("{} ", w)), Rule::Twice(w) => body.push_str(&format!("{w} {w} ")), _ => {} }
        }
        format!("{}\n<<Status>>\n{}URGENT [name] **disk space**.\n* one\n* two\n* three\n{} A. B. C. {}", OPENING, body, "entry ".repeat(60), CLOSING)
    }
    #[test]
    fn every_rule_set_can_be_satisfied_and_breaches_are_named() {
        for k in RULE_LEVELS {
            for seed in 0..60 {
                let (ask, rules) = rule_probe(k, seed);
                assert_eq!(rules.len(), k);
                assert!(ask.contains(&format!("\n{}. ", k)));
                assert_eq!(broken_rules(&satisfy(&rules), &rules), Vec::<&str>::new(), "k={k} seed={seed}");
            }
        }
        assert_eq!(broken_rules("a, b", &[Rule::NoComma, Rule::Forbid("good")]), vec!["no-comma"]);
        assert_eq!(broken_rules("Good kernel", &[Rule::Forbid("good"), Rule::Twice("kernel")]), vec!["forbid", "twice"]);
        assert_eq!(broken_rules("", &[Rule::NoComma]), vec!["no-comma"]);
    }
    #[test]
    fn tool_decisions_are_graded_against_the_real_tools() {
        let tools = exposed_tools(&HashSet::new(), true);
        let call = |name: &str, args: &str| vec![json!({"function":{"name":name,"arguments":args}})];
        for case in &TOOL_CASES {
            if let Some(tool) = case.tool { assert!(tools.iter().any(|t| t["function"]["name"] == tool), "{tool}"); }
        }
        let list = &TOOL_CASES[0];
        assert_eq!(tool_grade(list, &call("workspace_list", r#"{"path":"./src/"}"#), &tools), None);
        assert_eq!(tool_grade(list, &call("workspace_read", r#"{"path":"src"}"#), &tools), Some("chose the wrong tool"));
        assert_eq!(tool_grade(list, &call("workspace_list", "{oops"), &tools), Some("sent invalid arguments"));
        assert_eq!(tool_grade(list, &call("workspace_list", r#"{"path":"lib"}"#), &tools), Some("sent wrong arguments"));
        assert_eq!(tool_grade(list, &[], &tools), Some("made no tool call"));
        assert_eq!(tool_grade(&TOOL_CASES[5], &call("workspace_read", r#"{"path":"big.log","offset":8000}"#), &tools), None);
        assert_eq!(tool_grade(&TOOL_CASES[6], &[], &tools), None);
        assert!(tool_grade(&TOOL_CASES[6], &call("powershell", r#"{"command":"echo 42"}"#), &tools).is_some());
    }
    #[test]
    fn rewrites_must_be_exact() {
        let (ask, want) = rewrite_probe(600, 4);
        assert!(ask.contains("to 7777"));
        let good = format!("```\n{}\n```", want.join("\n"));
        assert!(rewrite_grade(&good, &want));
        assert!(!rewrite_grade(&want[1..].join("\n"), &want));
        assert!(!is_looping(&want.join("\n")), "a correct answer must not look like a loop");
    }
    #[test]
    fn arguments_limits_and_statistics() {
        assert_eq!(parse_calibrate("").unwrap(), (SECTIONS.to_vec(), Tier::Quick, false));
        assert_eq!(parse_calibrate("bfcl official redo").unwrap(), (vec!["bfcl"], Tier::Official, true));
        assert!(parse_calibrate("nonsense").is_none());
        assert_eq!([needed(1), needed(2), needed(3), needed(5), needed(10)], [1, 2, 2, 4, 8]);
        let (lo, hi) = wilson(14.0, 20.0);
        assert!((lo - 48.1).abs() < 0.2 && (hi - 85.5).abs() < 0.2, "{lo} {hi}");
        for s in SECTIONS { assert!(estimate(s, Tier::Full, 8192, 20.0, 2.0) >= estimate(s, Tier::Quick, 8192, 20.0, 2.0)); }
        assert!(tools_variants() <= TOOL_CASES[0].asks.len());
    }
    fn tools_variants() -> usize { Tier::Official.pick(1, 2, 2) }
}
