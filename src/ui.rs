// ───────────────────────────── UI ─────────────────────────────
/// Strips ANSI escape sequences and control characters (they corrupt the TUI); keeps '\n', expands tabs.
fn clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len()); let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\x1b' => { match it.peek() { Some('[') => { it.next(); while let Some(&n) = it.peek() { it.next(); if n.is_ascii_alphabetic() || n == '~' { break; } } }
                Some(']') => { it.next(); while let Some(n) = it.next() { if n == '\x07' { break; } if n == '\x1b' { it.next(); break; } } }
                _ => { it.next(); } } }
            '\t' => out.push_str("    "),
            '\n' => out.push('\n'),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}
fn wrap_rows(lines: &[String], width: usize) -> Vec<String> {
    let w = width.max(1); let mut rows = Vec::new();
    for l in lines {
        let chars: Vec<char> = l.chars().collect();
        if chars.is_empty() { rows.push(String::new()); continue; }
        for ch in chars.chunks(w) { rows.push(ch.iter().collect()); }
    }
    rows
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Plain, User, Agent, Tool, Out, Err, Approval, Cmd, System }
fn kind_of(s: &str, prev: Kind) -> Kind {
    let starts = |p: &[&str]| p.iter().any(|x| s.starts_with(x));
    if starts(&["You: "]) { Kind::User } else if starts(&["Assistant: "]) { Kind::Agent }
    else if starts(&["[stdout]"]) { Kind::Out } else if starts(&["[stderr]", "[error]", "[tool error", "[command failed", "[tool blocked", "[warning"]) { Kind::Err }
    else if starts(&["┌", "│", "└", "[APPROVAL", "[command denied"]) { Kind::Approval }
    else if starts(&["[tool", "[enable_tools", "[process", "[captured", "[skill"]) { Kind::Tool }
    else if starts(&["  /"]) { Kind::Cmd } else if starts(&["["]) { Kind::System } else { prev }
}
fn style_of(k: Kind) -> Style {
    let s = Style::default();
    match k {
        Kind::Plain => s, Kind::User => s.fg(Color::Green).add_modifier(Modifier::BOLD), Kind::Agent => s.fg(Color::Cyan),
        Kind::Tool => s.fg(Color::Blue), Kind::Out => s.fg(Color::Gray), Kind::Err => s.fg(Color::Red),
        Kind::Approval => s.fg(Color::Yellow).add_modifier(Modifier::BOLD), Kind::Cmd => s.fg(Color::Magenta), Kind::System => s.fg(Color::DarkGray),
    }
}
struct App {
    cal: Cal,
    /// The picker: its server if we started it, vectors already computed.
    picker_server: Option<Child>, vectors: std::collections::HashMap<String, Vec<f32>>,
    heads: Option<Heads>, picker_broken: bool,
    read_log: ReadLog,
    bench: bool, compacted: bool,
    input: String, cursor: usize, history: Vec<String>, hist_pos: Option<usize>, draft: String,
    lines: Vec<(Kind, String)>, messages: Vec<ChatMessage>, status: String, busy: bool, busy_since: Instant, quit: bool,
    config: Config, store: Store, approval: Option<String>,
    live: String, scroll: usize, anchor: Option<(usize, usize)>, seen: usize, no_mouse: bool, enabled: HashSet<String>, skills: Vec<String>, once: Vec<String>, stats: Stats, profile: String, home: (Config, usize), n_ctx: usize, cpt: f32, ctx_tokens: usize,
}
impl App {
    fn new(mut config: Config, store: Store, n_ctx: usize, notes: Vec<String>) -> Result<Self> {
        if let Some(w) = store.setting("workspace") { if Path::new(&w).is_dir() { config.workspace = w; } }
        if let Some(d) = store.setting("extra_dirs").and_then(|v| serde_json::from_str(&v).ok()) { config.extra_dirs = d; }
        let history = store.history();
        let home = (config.clone(), n_ctx);
        let mut app = Self { cal: Cal::default(), picker_server: None, vectors: Default::default(), heads: None, picker_broken: false, read_log: Default::default(), anchor: None, seen: 0, no_mouse: false, bench: false, compacted: false, stats: Stats::default(), once: Vec::new(), profile: "local".into(), home, input: String::new(), cursor: 0, history, hist_pos: None, draft: String::new(), lines: Vec::new(), messages: Vec::new(), status: "Ready".into(), busy: false, busy_since: Instant::now(), quit: false, config, store, approval: None, live: String::new(), scroll: 0, enabled: HashSet::new(), skills: Vec::new(), n_ctx, cpt: CHARS_PER_TOKEN_DEFAULT, ctx_tokens: 0 };
        app.log(format!("[LocalPilot {} — /help for commands · Up/Down history · wheel, PgUp/PgDn, Ctrl-Up/Down scroll · F2 mouse · Ctrl-C cancel/quit]", VERSION));
        let wd = workspace_root(&app.config).map(|p| plain(&p)).unwrap_or_else(|e| e.to_string()); app.log(format!("[working directory: {}]", wd));
        for n in notes { app.log(n); }
        app.reload()?;
        Ok(app)
    }
    fn log(&mut self, s: impl Into<String>) {
        let s: String = s.into();
        let k = kind_of(&s, Kind::Plain);
        for l in clean(&s).split('\n') { self.lines.push((k, l.to_string())); }
        if self.lines.len() > MAX_LIVE_LINES { let excess = self.lines.len() - MAX_LIVE_LINES; self.lines.drain(0..excess); if let Some(a) = self.anchor.as_mut() { a.0 = a.0.saturating_sub(excess); } }
    }
    fn reload(&mut self) -> Result<()> {
        self.messages = self.store.load_messages()?;
        if self.messages.is_empty() { let sys = ChatMessage::simple("system", self.config.system_prompt.clone()); self.store.save_message(&sys)?; self.messages.push(sys); }
        self.enabled.clear(); self.scroll = 0; self.compacted = false; self.read_log = Default::default();
        Ok(())
    }
    fn push_message(&mut self, msg: ChatMessage) -> Result<()> { self.store.save_message(&msg)?; self.messages.push(msg); Ok(()) }
    /// "allow" | "ask" | "deny". Shell can never be silently defaulted to allow.
    fn perm(&self, tool: &str) -> String {
        if self.bench { return if tool == "powershell" { "deny".into() } else { "allow".into() }; }
        self.store.setting(&format!("perm.{}", tool)).unwrap_or_else(|| if tool == "powershell" || tool == "workspace_write" || tool == "workspace_edit" { "ask".into() } else { "allow".into() })
    }
    fn tools(&self) -> Vec<Value> {
        let mut v = exposed_tools(&self.enabled, self.config.tool_exposure == "all");
        v.retain(|t| self.perm(t["function"]["name"].as_str().unwrap_or("")) != "deny");
        let names: Vec<String> = skills(&self.config).into_iter().map(|s| s.name).collect();
        if !self.bench && (self.compacted || !self.visible_notes().is_empty()) { v.push(recall_def()); }
        if !names.is_empty() && !self.bench { v.push(json!({"type":"function","function":{"name":"skill_load","description":format!("Load instructions for a skill. Available: {}", names.join(", ")),"parameters":{"type":"object","properties":{"name":{"type":"string"}},"required":["name"]}}})); }
        v
    }
    /// Added to the system message on every request (never stored in history).
    fn environment(&self) -> String {
        let wd = workspace_root(&self.config).map(|p| plain(&p)).unwrap_or_default();
        let mut s = format!("\n\nEnvironment: OS={}. Working directory: {}\nRelative paths in file tools and PowerShell resolve from it; prefer relative paths.", std::env::consts::OS, wd);
        if !self.config.extra_dirs.is_empty() { s.push_str(&format!("\nAlso allowed: {}", self.config.extra_dirs.join(", "))); }
        if self.bench { return s; }
        s.push_str(&self.memory_block());
        for n in self.active_skills() { if let Ok(body) = skill_body(&self.config, &n) { s.push_str(&format!("\nSkill {}:\n{}", n, body)); } }
        s
    }
    /// Largest single message: about half of the prompt budget.
    fn chunk_chars(&self) -> usize { if self.cal.input > 0 && is_local(&self.config.endpoint) { return ((self.cal.input as f32 * self.cpt) as usize).clamp(1_000, 24_000); } ((prompt_budget_tokens(self.n_ctx, self.config.max_tokens) as f32 * self.cpt) as usize / 2).clamp(1_000, 24_000) }
    fn default_skills(&self) -> Vec<String> { self.store.setting("default_skills").and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default() }
    /// Defaults + session + this-message skills, without duplicates.
    fn active_skills(&self) -> Vec<String> {
        let mut v = self.default_skills();
        for n in self.skills.iter().chain(&self.once) { if !v.contains(n) { v.push(n.clone()); } }
        v
    }
    /// Switches model profile. "local" restores the settings from the top of localpilot.toml.
    fn use_profile(&mut self, name: &str) -> Result<()> {
        let (home, home_ctx) = self.home.clone();
        let (endpoint, model, key, ctx, max) = if name == "local" { (home.endpoint, home.model, home.api_key_env, home_ctx, home.max_tokens) } else {
            let p = home.profiles.get(name).ok_or_else(|| anyhow!("No profile '{}' (see /model)", name))?.clone();
            if !is_local(&p.endpoint) && !p.endpoint.starts_with("https://") { return Err(anyhow!("Online endpoints must use https://")); }
            if let Some(k) = &p.api_key_env { if std::env::var(k).map_or(true, |v| v.is_empty()) { return Err(anyhow!("Environment variable {} is not set", k)); } }
            (p.endpoint, p.model, p.api_key_env, p.context_tokens.unwrap_or(32_000), p.max_tokens.unwrap_or(home.max_tokens))
        };
        self.config.endpoint = endpoint; self.config.model = model; self.config.api_key_env = key; self.config.max_tokens = max; self.n_ctx = ctx;
        self.profile = name.to_string(); self.cpt = CHARS_PER_TOKEN_DEFAULT;
        Ok(())
    }
    fn budget_chars(&self, tools_chars: usize) -> usize {
        let t = prompt_budget_tokens(self.n_ctx, self.config.max_tokens);
        ((t as f32 * self.cpt) as usize).saturating_sub(tools_chars)
    }
}
fn memory_path() -> PathBuf { Path::new(DATA_DIR).join("memory.md") }
fn memory_lines() -> Vec<String> { fs::read_to_string(memory_path()).unwrap_or_default().lines().map(|l| l.trim().trim_start_matches("- ").to_string()).filter(|l| !l.is_empty()).collect() }
fn save_memory(v: &[String]) -> Result<()> { fs::create_dir_all(DATA_DIR)?; fs::write(memory_path(), v.iter().map(|l| format!("- {}\n", l)).collect::<String>())?; Ok(()) }
struct Skill { category: String, name: String, description: String, body: String }
/// Agent Skills format: <skills_dir>/<category>/<name>/SKILL.md with name/description frontmatter.
fn skills(cfg: &Config) -> Vec<Skill> {
    let dirs = |p: &Path| -> Vec<PathBuf> { fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect() };
    let mut v = Vec::new();
    for c in dirs(Path::new(&cfg.skills_dir)) {
        for d in dirs(&c) {
            let Ok(raw) = fs::read_to_string(d.join("SKILL.md")) else { continue };
            let raw = raw.replace("\r\n", "\n");
            let (front, body) = raw.strip_prefix("---\n").and_then(|r| r.split_once("\n---")).unwrap_or(("", raw.as_str()));
            let field = |k: &str| front.lines().find_map(|l| l.strip_prefix(k)).map(|x| x.trim().to_string()).unwrap_or_default();
            let part = |p: &Path| p.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            v.push(Skill { category: part(&c), name: part(&d), description: field("description:"), body: head(body.trim(), READ_CHUNK).to_string() });
        }
    }
    v.sort_by(|a, b| (&a.category, &a.name).cmp(&(&b.category, &b.name)));
    v
}
fn skill_body(cfg: &Config, name: &str) -> Result<String> {
    skills(cfg).into_iter().find(|s| s.name == name).map(|s| s.body).ok_or_else(|| anyhow!("No skill '{}' (see /skills)", name))
}
fn byte_at(s: &str, chars: usize) -> usize { s.char_indices().nth(chars).map_or(s.len(), |(i, _)| i) }
/// Moves a (line, wrapped row) position by `delta` rows (positive = up). Returns the position and rows moved.
fn shift(rows_of: &dyn Fn(usize) -> usize, n: usize, mut pos: (usize, usize), delta: isize) -> ((usize, usize), isize) {
    let mut moved = 0;
    while moved < delta { if pos.1 > 0 { pos.1 -= 1; } else if pos.0 > 0 { pos.0 -= 1; pos.1 = rows_of(pos.0) - 1; } else { break; } moved += 1; }
    while moved > delta { if pos.1 + 1 < rows_of(pos.0) { pos.1 += 1; } else if pos.0 + 1 < n { pos = (pos.0 + 1, 0); } else { break; } moved -= 1; }
    (pos, moved)
}
/// Signed number of rows from `from` up to `to` (negative when `to` is below).
fn shift_len(rows_of: &dyn Fn(usize) -> usize, from: (usize, usize), to: (usize, usize)) -> isize {
    let index = |p: (usize, usize)| (0..p.0).map(|i| rows_of(i)).sum::<usize>() + p.1;
    index(from) as isize - index(to) as isize
}
fn mouse_scroll(app: &mut App, m: &MouseEvent) {
    match m.kind { MouseEventKind::ScrollUp => app.scroll = app.scroll.saturating_add(3), MouseEventKind::ScrollDown => app.scroll = app.scroll.saturating_sub(3), _ => {} }
}
/// F2: wheel scrolling (on) or normal text selection (off).
fn toggle_mouse(app: &mut App) {
    app.no_mouse = !app.no_mouse;
    let done = if app.no_mouse { execute!(io::stdout(), DisableMouseCapture) } else { execute!(io::stdout(), EnableMouseCapture) };
    if done.is_ok() { app.log(if app.no_mouse { "[mouse off: select and copy text normally; F2 turns wheel scrolling back on]" } else { "[mouse on: wheel scrolls; F2 (or Shift-drag) to select text]" }); }
}
fn draw(terminal: &mut Term, app: &mut App) -> Result<()> {
    terminal.draw(|f| {
        let input_rows = app.input.split('\n').count().min(6) as u16;
        let chunks = Layout::default().direction(Direction::Vertical).constraints([Constraint::Min(4), Constraint::Length(input_rows + 2), Constraint::Length(1)]).split(f.area());
        let w = (chunks[0].width.saturating_sub(2) as usize).max(1); let h = chunks[0].height.saturating_sub(2) as usize;
        let live: Vec<(Kind, String)> = if app.live.is_empty() { Vec::new() } else { clean(&format!("Assistant: {}", app.live)).split('\n').map(|l| (Kind::Agent, l.to_string())).collect() };
        let kept = app.lines.len(); let n = kept + live.len();
        let at = |i: usize| if i < kept { &app.lines[i] } else { &live[i - kept] };
        let rows_of = |i: usize| wrap_rows(std::slice::from_ref(&at(i).1), w).len();
        // While scrolled, the view is pinned to a line, so new output never moves it.
        let mut end = None;
        if app.scroll > 0 && n > 0 {
            let last = (n - 1, rows_of(n - 1) - 1);
            let from = app.anchor.map_or(last, |(i, r)| { let i = i.min(n - 1); (i, r.min(rows_of(i) - 1)) });
            let (mut pos, moved) = shift(&rows_of, n, from, app.scroll as isize - app.seen as isize);
            // Never scroll above the first full screen.
            let (mut first, mut left) = (0, h.max(1));
            while first + 1 < n && rows_of(first) < left { left -= rows_of(first); first += 1; }
            let floor = (first, (left - 1).min(rows_of(first) - 1));
            let mut used = app.seen as isize + moved;
            if pos < floor { pos = floor; used = app.seen as isize + shift_len(&rows_of, from, floor); }
            if used > 0 && pos != last { app.scroll = used as usize; app.anchor = Some(pos); end = Some(pos); } else { app.scroll = 0; }
        }
        if app.scroll == 0 { app.anchor = None; }
        app.seen = app.scroll;
        let (mut i, mut r) = match end { Some((i, r)) => (i + 1, Some(r)), None => (n, None) };
        let mut rows: Vec<(Kind, String)> = Vec::new();
        while i > 0 && rows.len() < h {
            i -= 1;
            let (kind, line) = at(i);
            let mut part = wrap_rows(std::slice::from_ref(line), w);
            if let Some(r) = r.take() { part.truncate(r + 1); }
            for row in part.into_iter().rev() { if rows.len() < h { rows.push((*kind, row)); } }
        }
        rows.reverse();
        let title = if app.scroll > 0 { " LocalPilot — scrolled back (PgDn, wheel; Ctrl-End = latest) ".to_string() } else { " LocalPilot ".to_string() };
        let text: Vec<Line> = rows.iter().map(|(k, l)| Line::from(Span::styled(l.clone(), style_of(*k)))).collect();
        f.render_widget(Paragraph::new(text).block(Block::default().title(title).borders(Borders::ALL)), chunks[0]);
        let secs = app.busy_since.elapsed().as_secs();
        let spin = ['|', '/', '-', '\\'][(app.busy_since.elapsed().as_millis() / 150 % 4) as usize];
        let online = !is_local(&app.config.endpoint);
        let (badge, color, title) = if app.approval.is_some() { ("? YOUR APPROVAL".to_string(), Color::Yellow, " Y approve / N deny (PgUp to review) ") }
            else if app.busy { (format!("{} WORKING {}s", spin, secs), Color::Magenta, " Working… (you can type; Ctrl-C cancels) ") }
            else { ("● READY".to_string(), Color::Green, " Message ") };
        let iw = (chunks[1].width.saturating_sub(2) as usize).max(1);
        let before: String = app.input.chars().take(app.cursor).collect();
        let row = before.matches('\n').count(); let col = before.rsplit('\n').next().unwrap_or("").chars().count();
        let top = row.saturating_sub(input_rows as usize - 1); let off = col.saturating_sub(iw.saturating_sub(1));
        let shown: Vec<Line> = app.input.split('\n').enumerate().skip(top).take(input_rows as usize).map(|(i, l)| Line::from(l.chars().skip(if i == row { off } else { 0 }).take(iw).collect::<String>())).collect();
        f.render_widget(Paragraph::new(shown).block(Block::default().title(hint(&app.input).filter(|_| app.approval.is_none()).unwrap_or_else(|| title.to_string())).borders(Borders::ALL).border_style(Style::default().fg(color))), chunks[1]);
        f.set_cursor_position((chunks[1].x + 1 + (col - off) as u16, chunks[1].y + 1 + (row - top) as u16));
        let tools: Vec<&str> = GROUPS.iter().filter(|(g, _)| app.config.tool_exposure == "all" || app.enabled.contains(*g)).map(|(g, _)| *g).collect();
        f.render_widget(Paragraph::new(Line::from(vec![Span::styled(format!(" {} ", badge), Style::default().fg(Color::Black).bg(color).add_modifier(Modifier::BOLD)), Span::styled(if online { format!(" ONLINE: {} ", app.profile) } else { String::new() }, Style::default().fg(Color::White).bg(Color::Red).add_modifier(Modifier::BOLD)), Span::raw(format!(" {} | ctx ~{}/{} | tools: {} ", app.status, app.ctx_tokens, app.n_ctx, if tools.is_empty() { "-".to_string() } else { tools.join("+") }))])), chunks[2]);
    })?; Ok(())
}
/// Line editing, history and scrolling; usable in every state. Returns true if consumed.
fn edit_key(app: &mut App, k: &KeyEvent) -> bool {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL); let alt = k.modifiers.contains(KeyModifiers::ALT);
    let len = app.input.chars().count(); app.cursor = app.cursor.min(len);
    let chars: Vec<char> = app.input.chars().collect();
    match k.code {
        // Newline: Alt+Enter, Ctrl+J, or Enter inside a paste (the caller only passes those here).
        KeyCode::Enter => { let i = byte_at(&app.input, app.cursor); app.input.insert(i, '\n'); app.cursor += 1; }
        KeyCode::Char('j') if ctrl => { let i = byte_at(&app.input, app.cursor); app.input.insert(i, '\n'); app.cursor += 1; }
        KeyCode::Char(c) if !ctrl || alt => { let i = byte_at(&app.input, app.cursor); app.input.insert(i, c); app.cursor += 1; } // ctrl+alt = AltGr
        KeyCode::Backspace => { if app.cursor > 0 { app.cursor -= 1; let i = byte_at(&app.input, app.cursor); app.input.remove(i); } }
        KeyCode::Delete => { if app.cursor < len { let i = byte_at(&app.input, app.cursor); app.input.remove(i); } }
        KeyCode::Left if ctrl => { while app.cursor > 0 && chars[app.cursor - 1] == ' ' { app.cursor -= 1; } while app.cursor > 0 && chars[app.cursor - 1] != ' ' { app.cursor -= 1; } }
        KeyCode::Right if ctrl => { while app.cursor < len && chars[app.cursor] != ' ' { app.cursor += 1; } while app.cursor < len && chars[app.cursor] == ' ' { app.cursor += 1; } }
        KeyCode::Left => app.cursor = app.cursor.saturating_sub(1),
        KeyCode::Right => app.cursor = (app.cursor + 1).min(len),
        KeyCode::Home => app.cursor = 0,
        KeyCode::End if ctrl => app.scroll = 0,
        KeyCode::Up if ctrl => app.scroll = app.scroll.saturating_add(1),
        KeyCode::Down if ctrl => app.scroll = app.scroll.saturating_sub(1),
        KeyCode::F(2) => toggle_mouse(app),
        KeyCode::End => app.cursor = len,
        KeyCode::Tab => tab(app),
        KeyCode::Esc => { app.input.clear(); app.cursor = 0; app.hist_pos = None; }
        KeyCode::Up => {
            if app.history.is_empty() { return true; }
            let p = match app.hist_pos { None => { app.draft = app.input.clone(); app.history.len() - 1 } Some(p) => p.saturating_sub(1) };
            app.hist_pos = Some(p); app.input = app.history[p].clone(); app.cursor = app.input.chars().count();
        }
        KeyCode::Down => {
            if let Some(p) = app.hist_pos {
                if p + 1 < app.history.len() { app.hist_pos = Some(p + 1); app.input = app.history[p + 1].clone(); } else { app.hist_pos = None; app.input = app.draft.clone(); }
                app.cursor = app.input.chars().count();
            }
        }
        KeyCode::PageUp => app.scroll = app.scroll.saturating_add(10),
        KeyCode::PageDown => app.scroll = app.scroll.saturating_sub(10),
        _ => return false,
    }
    true
}
fn next_press() -> Result<Option<KeyEvent>> {
    while event::poll(Duration::from_millis(15))? { if let Event::Key(k) = event::read()? { if k.kind == KeyEventKind::Press { return Ok(Some(k)); } } }
    Ok(None)
}
fn is_ctrl_c(k: &KeyEvent) -> bool { k.kind == KeyEventKind::Press && k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL) }
/// Drains pending input while a long operation runs. Returns true if the user pressed Ctrl-C.
fn pump_ui(terminal: &mut Term, app: &mut App) -> Result<bool> {
    let mut cancel = false;
    while event::poll(Duration::ZERO)? {
        match event::read()? {
            Event::Key(k) if k.kind == KeyEventKind::Press => { if is_ctrl_c(&k) { cancel = true; } else { edit_key(app, &k); } }
            Event::Mouse(m) => mouse_scroll(app, &m),
            _ => {}
        }
    }
    draw(terminal, app)?; Ok(cancel)
}
async fn with_ui<F: std::future::Future>(fut: F, terminal: &mut Term, app: &mut App, idle: Duration) -> Result<Option<F::Output>> {
    tokio::pin!(fut); let start = Instant::now();
    loop {
        tokio::select! {
            r = &mut fut => return Ok(Some(r)),
            _ = tokio::time::sleep(Duration::from_millis(50)) => {
                if pump_ui(terminal, app)? { return Ok(None); }
                if start.elapsed() > idle { return Err(anyhow!("No data from model server for {} seconds", idle.as_secs())); }
            }
        }
    }
}

