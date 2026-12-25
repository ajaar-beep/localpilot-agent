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
    input: String, cursor: usize, history: Vec<String>, hist_pos: Option<usize>, draft: String,
    lines: Vec<(Kind, String)>, messages: Vec<ChatMessage>, status: String, busy: bool, busy_since: Instant, quit: bool,
    config: Config, store: Store, approval: Option<String>,
    live: String, scroll: usize, enabled: HashSet<String>, skills: Vec<String>, n_ctx: usize, cpt: f32, ctx_tokens: usize,
}
impl App {
    fn new(mut config: Config, store: Store, n_ctx: usize, notes: Vec<String>) -> Result<Self> {
        if let Some(w) = store.setting("workspace") { if Path::new(&w).is_dir() { config.workspace = w; } }
        if let Some(d) = store.setting("extra_dirs").and_then(|v| serde_json::from_str(&v).ok()) { config.extra_dirs = d; }
        let history = store.history();
        let mut app = Self { input: String::new(), cursor: 0, history, hist_pos: None, draft: String::new(), lines: Vec::new(), messages: Vec::new(), status: "Ready".into(), busy: false, busy_since: Instant::now(), quit: false, config, store, approval: None, live: String::new(), scroll: 0, enabled: HashSet::new(), skills: Vec::new(), n_ctx, cpt: CHARS_PER_TOKEN_DEFAULT, ctx_tokens: 0 };
        app.log(format!("[LocalPilot {} — /help for commands · Up/Down history · PgUp/PgDn scroll · Ctrl-C cancel/quit]", VERSION));
        let wd = workspace_root(&app.config).map(|p| plain(&p)).unwrap_or_else(|e| e.to_string()); app.log(format!("[working directory: {}]", wd));
        for n in notes { app.log(n); }
        app.reload()?;
        Ok(app)
    }
    fn log(&mut self, s: impl Into<String>) {
        let s: String = s.into();
        let k = kind_of(&s, Kind::Plain);
        for l in clean(&s).split('\n') { self.lines.push((k, l.to_string())); }
        if self.lines.len() > MAX_LIVE_LINES { let excess = self.lines.len() - MAX_LIVE_LINES; self.lines.drain(0..excess); }
    }
    fn reload(&mut self) -> Result<()> {
        self.messages = self.store.load_messages()?;
        if self.messages.is_empty() { let sys = ChatMessage::simple("system", self.config.system_prompt.clone()); self.store.save_message(&sys)?; self.messages.push(sys); }
        self.enabled.clear(); self.scroll = 0;
        Ok(())
    }
    fn push_message(&mut self, msg: ChatMessage) -> Result<()> { self.store.save_message(&msg)?; self.messages.push(msg); Ok(()) }
    /// "allow" | "ask" | "deny". Shell can never be silently defaulted to allow.
    fn perm(&self, tool: &str) -> String {
        self.store.setting(&format!("perm.{}", tool)).unwrap_or_else(|| if tool == "powershell" || tool == "workspace_write" { "ask".into() } else { "allow".into() })
    }
    fn tools(&self) -> Vec<Value> {
        let mut v = exposed_tools(&self.enabled, self.config.tool_exposure == "all");
        v.retain(|t| self.perm(t["function"]["name"].as_str().unwrap_or("")) != "deny");
        let names = skill_names();
        if !names.is_empty() { v.push(json!({"type":"function","function":{"name":"skill_load","description":format!("Load instructions for a skill. Available: {}", names.join(", ")),"parameters":{"type":"object","properties":{"name":{"type":"string"}},"required":["name"]}}})); }
        v
    }
    /// Added to the system message on every request (never stored in history).
    fn environment(&self) -> String {
        let wd = workspace_root(&self.config).map(|p| plain(&p)).unwrap_or_default();
        let mut s = format!("\n\nEnvironment: OS={}. Working directory: {}\nRelative paths in file tools and PowerShell resolve from it; prefer relative paths.", std::env::consts::OS, wd);
        if !self.config.extra_dirs.is_empty() { s.push_str(&format!("\nAlso allowed: {}", self.config.extra_dirs.join(", "))); }
        let mem = memory_lines(); if !mem.is_empty() { s.push_str(&format!("\nMemory:\n- {}", mem.join("\n- "))); }
        for n in &self.skills { if let Ok(body) = skill_body(n) { s.push_str(&format!("\nSkill {}:\n{}", n, body)); } }
        s
    }
    fn budget_chars(&self, tools_chars: usize) -> usize {
        let t = prompt_budget_tokens(self.n_ctx, self.config.max_tokens);
        ((t as f32 * self.cpt) as usize).saturating_sub(tools_chars)
    }
}
fn memory_path() -> PathBuf { Path::new(DATA_DIR).join("memory.md") }
fn memory_lines() -> Vec<String> { fs::read_to_string(memory_path()).unwrap_or_default().lines().map(|l| l.trim().trim_start_matches("- ").to_string()).filter(|l| !l.is_empty()).collect() }
fn save_memory(v: &[String]) -> Result<()> { fs::create_dir_all(DATA_DIR)?; fs::write(memory_path(), v.iter().map(|l| format!("- {}\n", l)).collect::<String>())?; Ok(()) }
fn skill_names() -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(Path::new(DATA_DIR).join("skills")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "md")).filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().to_string())).collect();
    v.sort(); v
}
fn skill_body(name: &str) -> Result<String> {
    if !skill_names().iter().any(|n| n == name) { return Err(anyhow!("No skill '{}'", name)); }
    let body = fs::read_to_string(Path::new(DATA_DIR).join("skills").join(format!("{}.md", name)))?;
    Ok(head(&body, READ_CHUNK).to_string())
}
fn byte_at(s: &str, chars: usize) -> usize { s.char_indices().nth(chars).map_or(s.len(), |(i, _)| i) }
fn draw(terminal: &mut Term, app: &App) -> Result<()> {
    terminal.draw(|f| {
        let chunks = Layout::default().direction(Direction::Vertical).constraints([Constraint::Min(4), Constraint::Length(3), Constraint::Length(1)]).split(f.area());
        let w = (chunks[0].width.saturating_sub(2) as usize).max(1); let h = chunks[0].height.saturating_sub(2) as usize;
        let mut src: Vec<(Kind, String)> = app.lines.iter().rev().take(600).rev().cloned().collect();
        if !app.live.is_empty() { let live = clean(&format!("Assistant: {}", app.live)); src.extend(live.split('\n').map(|l| (Kind::Agent, l.to_string()))); }
        let mut rows: Vec<(Kind, String)> = Vec::new();
        for (k, l) in &src { for r in wrap_rows(std::slice::from_ref(l), w) { rows.push((*k, r)); } }
        let sc = app.scroll.min(rows.len().saturating_sub(h)); let end = rows.len() - sc; let start = end.saturating_sub(h);
        let title = if sc > 0 { format!(" LocalPilot — ↑{} rows (Ctrl-End = latest) ", sc) } else { " LocalPilot ".to_string() };
        let text: Vec<Line> = rows[start..end].iter().map(|(k, l)| Line::from(Span::styled(l.clone(), style_of(*k)))).collect();
        f.render_widget(Paragraph::new(text).block(Block::default().title(title).borders(Borders::ALL)), chunks[0]);
        let secs = app.busy_since.elapsed().as_secs();
        let spin = ['|', '/', '-', '\\'][(app.busy_since.elapsed().as_millis() / 150 % 4) as usize];
        let (badge, color, title) = if app.approval.is_some() { ("? YOUR APPROVAL".to_string(), Color::Yellow, " Y approve / N deny (PgUp to review) ") }
            else if app.busy { (format!("{} WORKING {}s", spin, secs), Color::Magenta, " Working… (you can type; Ctrl-C cancels) ") }
            else { ("● READY".to_string(), Color::Green, " Message ") };
        let iw = (chunks[1].width.saturating_sub(2) as usize).max(1);
        let off = app.cursor.saturating_sub(iw.saturating_sub(1));
        let shown: String = app.input.chars().skip(off).take(iw).collect();
        f.render_widget(Paragraph::new(shown).block(Block::default().title(title).borders(Borders::ALL).border_style(Style::default().fg(color))), chunks[1]);
        f.set_cursor_position((chunks[1].x + 1 + (app.cursor - off) as u16, chunks[1].y + 1));
        let tools: Vec<&str> = GROUPS.iter().filter(|(g, _)| app.config.tool_exposure == "all" || app.enabled.contains(*g)).map(|(g, _)| *g).collect();
        f.render_widget(Paragraph::new(Line::from(vec![Span::styled(format!(" {} ", badge), Style::default().fg(Color::Black).bg(color).add_modifier(Modifier::BOLD)), Span::raw(format!(" {} | ctx ~{}/{} | tools: {} ", app.status, app.ctx_tokens, app.n_ctx, if tools.is_empty() { "-".to_string() } else { tools.join("+") }))])), chunks[2]);
    })?; Ok(())
}
/// Line editing, history and scrolling; usable in every state. Returns true if consumed.
fn edit_key(app: &mut App, k: &KeyEvent) -> bool {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL); let alt = k.modifiers.contains(KeyModifiers::ALT);
    let len = app.input.chars().count(); app.cursor = app.cursor.min(len);
    let chars: Vec<char> = app.input.chars().collect();
    match k.code {
        KeyCode::Char(c) if !ctrl || alt => { let i = byte_at(&app.input, app.cursor); app.input.insert(i, c); app.cursor += 1; } // ctrl+alt = AltGr
        KeyCode::Backspace => { if app.cursor > 0 { app.cursor -= 1; let i = byte_at(&app.input, app.cursor); app.input.remove(i); } }
        KeyCode::Delete => { if app.cursor < len { let i = byte_at(&app.input, app.cursor); app.input.remove(i); } }
        KeyCode::Left if ctrl => { while app.cursor > 0 && chars[app.cursor - 1] == ' ' { app.cursor -= 1; } while app.cursor > 0 && chars[app.cursor - 1] != ' ' { app.cursor -= 1; } }
        KeyCode::Right if ctrl => { while app.cursor < len && chars[app.cursor] != ' ' { app.cursor += 1; } while app.cursor < len && chars[app.cursor] == ' ' { app.cursor += 1; } }
        KeyCode::Left => app.cursor = app.cursor.saturating_sub(1),
        KeyCode::Right => app.cursor = (app.cursor + 1).min(len),
        KeyCode::Home => app.cursor = 0,
        KeyCode::End if ctrl => app.scroll = 0,
        KeyCode::End => app.cursor = len,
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
fn is_ctrl_c(k: &KeyEvent) -> bool { k.kind == KeyEventKind::Press && k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL) }
/// Drains pending input while a long operation runs. Returns true if the user pressed Ctrl-C.
fn pump_ui(terminal: &mut Term, app: &mut App) -> Result<bool> {
    let mut cancel = false;
    while event::poll(Duration::ZERO)? {
        if let Event::Key(k) = event::read()? { if k.kind != KeyEventKind::Press { continue; } if is_ctrl_c(&k) { cancel = true; } else { edit_key(app, &k); } }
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

