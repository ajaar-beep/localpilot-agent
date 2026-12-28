// ───────────────────────────── memory levels, notes, recall ─────────────────────────────
const SCOPES: [&str; 3] = ["global", "project", "session"];
fn scope_key(app: &App, scope: &str) -> String {
    match scope {
        "project" => format!("project:{}", workspace_root(&app.config).map(|p| plain(&p)).unwrap_or_default()),
        "session" => format!("session:{}", app.store.session_id),
        _ => "global".into(),
    }
}
fn level_memory(app: &App, scope: &str) -> Vec<String> {
    if scope == "global" { return memory_lines(); }
    app.store.setting(&format!("mem.{}", scope_key(app, scope))).and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default()
}
fn save_level_memory(app: &App, scope: &str, v: &[String]) -> Result<()> {
    if scope == "global" { return save_memory(v); }
    app.store.set_setting(&format!("mem.{}", scope_key(app, scope)), &serde_json::to_string(v)?)
}
/// Masks common secret shapes before text is stored as a note or handed back by recall. Not a full secret scanner.
fn redact(s: &str) -> String {
    let mut out = Vec::new();
    for line in strip(s).split('\n') {
        let (mut hide_next, mut after_key) = (false, false);
        let mut segments = Vec::new();
        for segment in line.split('\t') {
            let mut words: Vec<String> = segment.split(' ').map(str::to_string).collect();
            for w in words.iter_mut() {
                let l = w.to_lowercase();
                let bare = l.trim_start_matches(|c: char| !c.is_alphanumeric());
                if after_key && (l == "=" || l == ":") { after_key = false; hide_next = true; continue; }
                if !w.is_empty() { after_key = false; }
                if hide_next && !w.is_empty() { if l == "=" || l == ":" { continue; } *w = "[redacted]".into(); hide_next = false; continue; }
                if ["sk-", "ghp_", "gho_", "github_pat_", "hf_", "xoxb-", "akia"].iter().any(|p| bare.starts_with(p)) && w.len() > 12 { *w = "[redacted]".into(); continue; }
                if ["password", "passwd", "api_key", "apikey", "secret", "token"].iter().any(|k| l.contains(k)) {
                    if let Some(i) = w.find(|c| c == '=' || c == ':') { if i + 1 < w.len() { w.truncate(i + 1); w.push_str("[redacted]"); } else { hide_next = true; } }
                    else { after_key = true; }
                }
                if l == "bearer" { hide_next = true; }
            }
            segments.push(words.join(" "));
        }
        out.push(segments.join("\t"));
    }
    out.join("\n")
}
struct Note { id: i64, scope: String, summary: String, body: String }
impl Store {
    fn init_extras(&self) -> Result<()> {
        self.conn.execute_batch("CREATE TABLE IF NOT EXISTS notes(id INTEGER PRIMARY KEY AUTOINCREMENT, scope TEXT NOT NULL, summary TEXT NOT NULL, body TEXT NOT NULL, created_at TEXT NOT NULL);
          CREATE TABLE IF NOT EXISTS backups(id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL, path TEXT NOT NULL, before BLOB, after BLOB NOT NULL);")?;
        Ok(())
    }
    /// What a deleted session leaves behind.
    fn purge_extras(&self, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM backups WHERE session_id=?1", params![id])?;
        self.conn.execute("DELETE FROM notes WHERE scope=?1", params![format!("session:{}", id)])?;
        self.conn.execute("DELETE FROM settings WHERE key IN (?1,?2)", params![format!("mem.session:{}", id), format!("task.{}", id)])?;
        Ok(())
    }
    fn add_note(&self, scope: &str, summary: &str, body: &str) -> Result<i64> {
        self.conn.execute("INSERT INTO notes(scope,summary,body,created_at) VALUES(?1,?2,?3,?4)", params![scope, redact(summary), redact(body), Utc::now().to_rfc3339()])?;
        Ok(self.conn.last_insert_rowid())
    }
    fn notes_in(&self, scopes: &[String]) -> Vec<Note> {
        let q = || -> Result<Vec<Note>> {
            let mut st = self.conn.prepare("SELECT id,scope,summary,body FROM notes ORDER BY id")?;
            let rows = st.query_map([], |r| Ok(Note { id: r.get(0)?, scope: r.get(1)?, summary: r.get(2)?, body: r.get(3)? }))?;
            Ok(rows.filter_map(|r| r.ok()).collect())
        };
        q().unwrap_or_default().into_iter().filter(|n| scopes.contains(&n.scope)).collect()
    }
    fn delete_note(&self, id: i64) -> Result<usize> { Ok(self.conn.execute("DELETE FROM notes WHERE id=?1", params![id])?) }
    /// Every message of this session, including ones cleared or compacted out of the model context.
    fn all_texts(&self) -> Vec<(String, String)> {
        let q = || -> Result<Vec<(String, String)>> {
            let mut st = self.conn.prepare("SELECT json_extract(message_json,'$.role'), json_extract(message_json,'$.content') FROM messages WHERE session_id=?1 AND json_extract(message_json,'$.role')<>'system' ORDER BY seq DESC")?;
            let rows = st.query_map(params![self.session_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default())))?;
            Ok(rows.filter_map(|r| r.ok()).collect())
        };
        q().unwrap_or_default()
    }
    fn add_backup(&self, path: &str, before: Option<&[u8]>, after: &[u8]) -> Result<()> {
        self.conn.execute("INSERT INTO backups(session_id,path,before,after) VALUES(?1,?2,?3,?4)", params![self.session_id, path, before, after])?;
        Ok(())
    }
    /// Newest first: (id, path, content before, content the agent wrote).
    fn backups(&self, n: usize) -> Result<Vec<(i64, String, Option<Vec<u8>>, Vec<u8>)>> {
        let mut st = self.conn.prepare("SELECT id,path,before,after FROM backups WHERE session_id=?1 ORDER BY id DESC LIMIT ?2")?;
        let rows = st.query_map(params![self.session_id, n as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }
    fn drop_backup(&self, id: i64) -> Result<()> { self.conn.execute("DELETE FROM backups WHERE id=?1", params![id])?; Ok(()) }
}
impl App {
    fn visible_notes(&self) -> Vec<Note> { self.store.notes_in(&SCOPES.map(|s| scope_key(self, s))) }
    fn memory_block(&self) -> String {
        let mut s = String::new();
        for scope in SCOPES { let m = level_memory(self, scope); if !m.is_empty() { s.push_str(&format!("\nMemory ({}):\n- {}", scope, m.join("\n- "))); } }
        if let Ok(a) = workspace_root(&self.config).and_then(|w| Ok(fs::read_to_string(w.join("AGENTS.md"))?)) { s.push_str(&format!("\nProject instructions (AGENTS.md):\n{}{}", head(&a, 2000), if a.len() > 2000 { "\n[truncated; read the file for the rest]" } else { "" })); }
        let notes = self.visible_notes();
        if !notes.is_empty() {
            s.push_str("\nNotes (call recall with the id to read the full text):");
            for n in notes.iter().rev().take(20) { s.push_str(&format!("\n#{} {}", n.id, head(&n.summary, 100))); }
        }
        s
    }
}
fn recall(app: &App, args: &Value) -> String {
    if let Some(id) = args["id"].as_i64().or_else(|| args["id"].as_str().and_then(|v| v.trim_start_matches('#').parse().ok())) {
        return app.visible_notes().into_iter().find(|n| n.id == id).map(|n| format!("#{} {}\n{}", n.id, n.summary, n.body)).unwrap_or_else(|| format!("No note #{}", id));
    }
    let q = args["query"].as_str().unwrap_or("").trim().to_lowercase();
    if q.is_empty() { return "Give an id (note) or a query (search earlier messages).".into(); }
    let notes = app.visible_notes().into_iter().map(|n| (format!("note #{}", n.id), format!("{}\n{}", n.summary, n.body)));
    let hits: Vec<String> = notes.chain(app.store.all_texts()).filter_map(|(who, text)| {
        let text = redact(&text);
        let at = text.to_lowercase().find(&q)?;
        let mut a = at.saturating_sub(200).min(text.len()); while !text.is_char_boundary(a) { a -= 1; }
        Some(format!("[{}] {}", who, head(&text[a..], 500)))
    }).take(6).collect();
    if hits.is_empty() { "No matches.".into() } else { hits.join("\n---\n") }
}
fn recall_def() -> Value {
    json!({"type":"function","function":{"name":"recall","description":"Read a saved note by id, or search earlier messages of this session (also ones no longer in context) by query.","parameters":{"type":"object","properties":{"id":{"type":"integer"},"query":{"type":"string"}}}}})
}

// ───────────────────────────── file rollback ─────────────────────────────
const MAX_BACKUP_BYTES: u64 = 5_000_000;
/// Content of the target before a write: Ok(None) = did not exist; Err = too big to keep.
fn snapshot(cfg: &Config, raw: &str) -> Result<(PathBuf, Option<Vec<u8>>)> {
    let p = resolve(cfg, raw)?;
    match fs::metadata(&p) {
        Ok(m) if m.len() > MAX_BACKUP_BYTES => Err(anyhow!("file is over 5 MB")),
        Ok(_) => { let b = fs::read(&p)?; Ok((p, Some(b))) }
        Err(_) => Ok((p, None)),
    }
}
/// Puts one file back. Returns false (and leaves it alone) if something else changed it since the agent wrote it.
fn restore(path: &str, before: Option<&[u8]>, after: &[u8]) -> Result<bool> {
    if fs::read(path).ok().as_deref() != Some(after) { return Ok(false); }
    match before { Some(b) => fs::write(path, b)?, None => fs::remove_file(path)? }
    Ok(true)
}

// ───────────────────────────── partial answers ─────────────────────────────
/// Some templates put an empty <think></think> block in front of a continued reply (llama.cpp issue 21511).
fn strip_empty_think(s: &str) -> &str {
    let Some(rest) = s.trim_start().strip_prefix("<think>") else { return s };
    let Some(end) = rest.find("</think>") else { return s };
    if !rest[..end].trim().is_empty() { return s; }
    let after = &rest[end + "</think>".len()..];
    after.strip_prefix("\n\n").unwrap_or(after)
}
/// Appends a continuation to the text so far, dropping anything the model repeated at the seam.
fn join_parts(prev: &str, next: &str) -> String {
    let next = strip_empty_think(next);
    if !prev.is_empty() && next.starts_with(prev) { return next.to_string(); }
    let mut best = 0;
    for (i, _) in prev.char_indices().rev().take(300) {
        let tail = &prev[i..];
        if tail.len() >= 12 && next.starts_with(tail) { best = tail.len(); }
    }
    format!("{}{}", prev, &next[best..])
}
fn last_chars(s: &str, n: usize) -> &str { let i = s.char_indices().rev().nth(n.saturating_sub(1)).map_or(0, |x| x.0); &s[i..] }
impl App {
    /// Tokens per part; 0 = off.
    fn partial(&self) -> u32 {
        let measured = (self.cal.output > 0 && is_local(&self.config.endpoint)).then(|| (self.cal.output as u32 * 8 / 10).clamp(300, 4000));
        self.store.setting("partial").and_then(|v| v.parse().ok()).or(measured.filter(|_| self.config.partial_tokens > 0)).unwrap_or(self.config.partial_tokens)
    }
    fn thinking(&self) -> String { self.store.setting("think").unwrap_or_else(|| self.config.thinking.clone()) }
}

// ───────────────────────────── benchmark ─────────────────────────────
struct Task { name: &'static str, files: Vec<(String, String)>, prompt: &'static str, output: &'static str, expect: String }
fn bench_tasks() -> Vec<Task> {
    let nums = [12, 7, 93, 4, 58, 21, 66, 3, 40, 85, 17, 29, 71, 8, 54, 36, 90, 2, 63, 11];
    let log: String = (1..=600).map(|i| if i == 437 { "2026-01-01 ERROR id=QX-4471 disk write failed\n".to_string() } else { format!("2026-01-01 INFO request {} served ok\n", i) }).collect();
    let ini = |port: u32| format!("[server]\nhost=127.0.0.1\nport={}\nworkers=4\n[log]\nlevel=info\n", port);
    vec![
        Task { name: "create", files: vec![], prompt: "Create the file hello.txt containing exactly this line: LocalPilot OK", output: "hello.txt", expect: "LocalPilot OK".into() },
        Task { name: "sum", files: vec![("numbers.txt".into(), nums.iter().map(|n| format!("{}\n", n)).collect())], prompt: "numbers.txt holds one integer per line. Write only their sum to sum.txt.", output: "sum.txt", expect: nums.iter().sum::<i32>().to_string() },
        Task { name: "search", files: vec![("a.txt".into(), "nothing here\n".into()), ("docs/b.txt".into(), "the launch code is MANGO-52\n".into()), ("docs/c.txt".into(), "also nothing\n".into())], prompt: "One file in this folder states the launch code. Write only the code to answer.txt.", output: "answer.txt", expect: "MANGO-52".into() },
        Task { name: "edit", files: vec![("config.ini".into(), ini(8080))], prompt: "In config.ini change the port from 8080 to 9090. Keep every other line unchanged.", output: "config.ini", expect: ini(9090).trim().into() },
        Task { name: "longread", files: vec![("app.log".into(), log)], prompt: "app.log contains exactly one ERROR line. Write only its id value to error.txt.", output: "error.txt", expect: "QX-4471".into() },
    ]
}
fn bench_setup(root: &Path, t: &Task) -> Result<PathBuf> {
    let dir = root.join(t.name);
    if dir.exists() { return Err(anyhow!("{} already exists; choose a new folder", dir.display())); }
    fs::create_dir_all(&dir)?;
    for (f, c) in &t.files { let p = dir.join(f); if let Some(d) = p.parent() { fs::create_dir_all(d)?; } fs::write(p, c)?; }
    Ok(dir)
}
fn bench_passed(dir: &Path, t: &Task) -> bool {
    fs::read_to_string(dir.join(t.output)).map_or(false, |s| s.trim_start_matches('\u{feff}').replace("\r\n", "\n").trim() == t.expect)
}
/// Task folders for any other harness; grade them afterwards with `/bench check`.
fn bench_make(root: &Path) -> Result<()> {
    for t in bench_tasks() { bench_setup(root, &t)?; fs::write(root.join(format!("{}.prompt.txt", t.name)), t.prompt)?; }
    Ok(())
}
async fn run_bench(client: &reqwest::Client, terminal: &mut Term, app: &mut App) -> Result<()> {
    if !confirm(app, terminal, "Run 5 benchmark tasks with the current model? File writes inside the benchmark folders are not asked; PowerShell is blocked.".into())? { return Ok(()); }
    let root = std::env::current_dir()?.join(DATA_DIR).join("bench").join(Utc::now().format("%Y%m%dT%H%M%S").to_string());
    let home = (app.store.session_id.clone(), app.config.workspace.clone(), std::mem::take(&mut app.config.extra_dirs));
    let mut rows = Vec::new(); let mut failure = None;
    app.bench = true;
    for t in bench_tasks() {
        let step = bench_setup(&root, &t).and_then(|dir| { app.config.workspace = dir.display().to_string(); app.store.new_session()?; app.reload()?; Ok(dir) });
        let dir = match step { Ok(d) => d, Err(e) => { failure = Some(e); break; } };
        let (i0, o0, start) = (app.stats.prompt, app.stats.output, Instant::now());
        run_one(client, terminal, app, t.prompt.to_string()).await;
        if app.status == "Cancelled" { break; }
        rows.push((t.name, bench_passed(&dir, &t), app.stats.prompt - i0, app.stats.output - o0, start.elapsed().as_secs_f64()));
    }
    app.bench = false; app.config.workspace = home.1; app.config.extra_dirs = home.2;
    app.store.switch_session(home.0)?; app.reload()?;
    if let Some(e) = failure { return Err(e); }
    let csv = Path::new(DATA_DIR).join("bench.csv");
    let mut text = fs::read_to_string(&csv).unwrap_or_else(|_| "time,model,think,partial,temperature,task,pass,tokens_in,tokens_out,seconds\n".into());
    app.log(format!("[benchmark — {} · think {} · partial {}]", app.config.model, app.thinking(), app.partial()));
    for (name, ok, i, o, s) in &rows {
        app.log(format!("  {:<9} {}  in {} · out {} · {:.1}s", name, if *ok { "PASS" } else { "FAIL" }, i, o, s));
        text.push_str(&format!("{},{},{},{},{},{},{},{},{},{:.1}\n", Utc::now().to_rfc3339(), app.config.model.replace(',', " "), app.thinking(), app.partial(), app.config.temperature, name, ok, i, o, s));
    }
    app.log(format!("[passed {}/{} · appended to {}]", rows.iter().filter(|r| r.1).count(), rows.len(), csv.display()));
    fs::create_dir_all(DATA_DIR)?; fs::write(csv, text)?;
    Ok(())
}

// ───────────────────────────── model-written compaction ─────────────────────────────
const SUMMARY_PROMPT: &str = "Summarise this conversation so that work can continue without it. Use exactly these headings, short bullet points, no preamble:\nGoal\nInstructions from the user\nDiscoveries\nDone\nFiles\nNext step\nKeep exact names, paths, numbers and commands.";
/// Replaces the model context with a summary. The full history stays in the database (`recall` can search it).
async fn compact(client: &reqwest::Client, terminal: &mut Term, app: &mut App) -> Result<()> {
    if !app.messages.iter().any(|m| m.role == "assistant") { app.log("[nothing to compact yet]"); return Ok(()); }
    let (mut msgs, _) = build_context(&app.messages, app.budget_chars(SUMMARY_PROMPT.len()));
    msgs.push(ChatMessage::simple("user", SUMMARY_PROMPT));
    app.log("[compacting: asking the model for a summary]"); app.busy = true; app.busy_since = Instant::now();
    let reply = call_partial(client, terminal, app, &msgs, &[]).await;
    app.busy = false; app.live.clear();
    let reply = reply?;
    let summary = reply.content.trim();
    if reply.cancelled || reply.looped || summary.len() < 40 { app.log("[compaction abandoned; context unchanged]"); app.status = "Ready".into(); return Ok(()); }
    app.store.add_note(&scope_key(app, "session"), &format!("Summary made {}", Utc::now().format("%Y-%m-%d %H:%M UTC")), summary)?;
    app.store.clear_context()?; app.reload()?;
    app.push_message(ChatMessage::simple("user", format!("[Summary of the earlier conversation; use recall for details]\n{}", summary)))?;
    app.push_message(ChatMessage::simple("assistant", "Understood."))?;
    app.compacted = true; app.status = "Ready".into();
    app.log(format!("Assistant: {}", summary)); app.log("[context replaced by this summary; full history kept]");
    Ok(())
}
impl App {
    fn auto_compact(&self) -> bool { self.store.setting("auto_compact").as_deref() == Some("on") }
    /// True when older turns would soon be dropped from what the model sees.
    fn needs_compact(&self, next: usize) -> bool { total_chars(&self.messages) + next > self.budget_chars(3000) }
}
/// Prompt that resumes an answer which stopped early.
fn continue_prompt(messages: &[ChatMessage]) -> Option<String> {
    let last = messages.iter().rev().find(|m| m.role == "assistant").and_then(|m| m.content.as_deref())?;
    let last = last.trim_end().trim_end_matches("[generation cancelled by user]").trim_end();
    (!last.is_empty()).then(|| format!("Your last answer stopped early. Continue from exactly after these last characters, without repeating or commenting:\n«{}»", last_chars(last, 200)))
}

// ───────────────────────────── Tab completion ─────────────────────────────
const COMMANDS: &[&str] = &["/help", "/exit", "/quit", "/shutdown", "/new", "/clear", "/sessions", "/resume", "/title", "/delete", "/undo", "/export", "/backup", "/workdir", "/allow", "/disallow", "/tools", "/perm", "/memory", "/note", "/notes", "/rollback", "/partial", "/think", "/bench", "/compact", "/continue", "/cpu", "/calibrate", "/skills", "/skill", "/use", "/model", "/paste", "/stats", "/task"];
/// Completes the last word from `options`: returns the new input and the remaining candidates.
fn complete(input: &str, options: &[String]) -> (String, Vec<String>) {
    let start = input.rfind(|c| c == ' ' || c == ',').map_or(0, |i| i + 1);
    let word = &input[start..];
    let mut hits: Vec<String> = options.iter().filter(|o| o.starts_with(word)).cloned().collect();
    hits.sort(); hits.dedup();
    let Some(first) = hits.first() else { return (input.to_string(), hits) };
    let mut common = first.clone();
    for h in &hits { let mut n = common.bytes().zip(h.bytes()).take_while(|(a, b)| a == b).count(); while !common.is_char_boundary(n) { n -= 1; } common.truncate(n); }
    let end = if hits.len() == 1 && !common.ends_with(|c| c == '/' || c == '\\') { " " } else { "" };
    (format!("{}{}{}", &input[..start], common, end), hits)
}
fn path_options(app: &App, word: &str) -> Vec<String> {
    let cut = word.rfind(|c| c == '/' || c == '\\').map_or(0, |i| i + 1);
    let (dir, _) = word.split_at(cut);
    let Ok(root) = workspace_root(&app.config) else { return Vec::new() };
    fs::read_dir(root.join(dir)).into_iter().flatten().flatten().map(|e| format!("{}{}{}", dir, e.file_name().to_string_lossy(), if e.path().is_dir() { "/" } else { "" })).collect()
}
/// What may follow, given the words already typed.
fn options_for(app: &App, input: &str) -> Vec<String> {
    let words: Vec<&str> = input.split(' ').collect();
    let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    if words.len() == 1 { return list(COMMANDS); }
    let names = || skills(&app.config).into_iter().map(|s| s.name).collect::<Vec<_>>();
    match (words[0], words.len()) {
        ("/perm", 2) => GROUPS.iter().flat_map(|(g, ns)| std::iter::once(*g).chain(ns.iter().copied())).map(String::from).collect(),
        ("/perm", 3) => list(&["allow", "ask", "deny"]),
        ("/memory", 2) => list(&["global", "project", "session", "add", "del"]),
        ("/memory", 3) => list(&["add", "del"]),
        ("/note", 2) => list(&["add", "show", "del"]),
        ("/note", 3) if words[1] == "add" => list(&SCOPES),
        ("/cpu", 2) => list(&["quiet", "balanced", "full", "default"]),
        ("/calibrate", 2) => list(&["full"]),
        ("/think", 2) => list(&["auto", "on", "off"]),
        ("/partial", 2) => list(&["off"]),
        ("/compact", 2) => list(&["auto"]),
        ("/compact", 3) => list(&["on", "off"]),
        ("/bench", 2) => list(&["make", "check"]),
        ("/export", 2) => list(&["md", "json"]),
        ("/skill", 2) => list(&["load", "unload", "default"]),
        ("/skill", 3) | ("/use", 2) => names(),
        ("/skills", 2) => skills(&app.config).into_iter().map(|s| s.category).collect(),
        ("/model", 2) => app.home.0.profiles.keys().cloned().chain(std::iter::once("local".to_string())).collect(),
        ("/paste", 2) | ("/workdir", 2) | ("/allow", 2) | ("/disallow", 2) | ("/bench", 3) => path_options(app, words[1..].last().unwrap_or(&"")),
        _ => Vec::new(),
    }
}
fn tab(app: &mut App) {
    if !app.input.starts_with('/') || app.input.contains('\n') { return; }
    let options = options_for(app, &app.input);
    let (text, hits) = complete(&app.input, &options);
    if hits.len() > 1 && text == app.input { app.log(format!("[{}]", hits.iter().take(30).cloned().collect::<Vec<_>>().join("  "))); }
    app.input = text; app.cursor = app.input.chars().count();
}
/// Command names matching what is being typed, shown above the input box.
fn hint(input: &str) -> Option<String> {
    if !input.starts_with('/') || input.contains(' ') || input.contains('\n') { return None; }
    let hits: Vec<&str> = COMMANDS.iter().copied().filter(|c| c.starts_with(input)).collect();
    (!hits.is_empty()).then(|| format!(" Tab: {} ", hits.iter().take(10).copied().collect::<Vec<_>>().join(" ")))
}
