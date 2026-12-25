// ───────────────────────────── store (SQLite) ─────────────────────────────
struct SessionInfo { id: String, title: String, updated: String, msgs: i64, runs: i64 }
struct ToolRun { id: i64, created_at: String, tool: String, call_id: Option<String>, command: Option<String>, approved: Option<bool>, stdout: String, stderr: String, exit: Option<i64>, ms: Option<i64>, status: String }

struct Store { conn: Connection, session_id: String, notes: Vec<String> }
fn new_session_id() -> String { format!("{}-{}", Utc::now().format("%Y%m%dT%H%M%S%.3fZ"), std::process::id()) }
impl Store {
    fn open(path: &str) -> Result<Self> {
        let p = Path::new(path);
        if let Some(parent) = p.parent() { if !parent.as_os_str().is_empty() { fs::create_dir_all(parent).context("Creating database directory")?; } }
        let conn = Connection::open(p).context("Opening SQLite database")?;
        Self::init(conn)
    }
    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;
          CREATE TABLE IF NOT EXISTS sessions(id TEXT PRIMARY KEY, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, title TEXT NOT NULL, context_start_seq INTEGER NOT NULL DEFAULT 1);
          CREATE TABLE IF NOT EXISTS messages(id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL REFERENCES sessions(id), seq INTEGER NOT NULL, message_json TEXT NOT NULL, UNIQUE(session_id,seq));
          CREATE TABLE IF NOT EXISTS tool_runs(id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL REFERENCES sessions(id), created_at TEXT NOT NULL, tool_name TEXT NOT NULL, command TEXT, approved INTEGER, stdout TEXT, stderr TEXT, exit_code INTEGER, duration_ms INTEGER, status TEXT NOT NULL, tool_call_id TEXT);
          CREATE INDEX IF NOT EXISTS idx_messages_session_seq ON messages(session_id,seq);
          CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);")?;
        // Migration: 0.3.0 databases lack tool_runs.tool_call_id.
        let cols: Vec<String> = { let mut st = conn.prepare("PRAGMA table_info(tool_runs)")?; let rows = st.query_map([], |r| r.get::<_, String>(1))?; rows.collect::<std::result::Result<_, _>>()? };
        if !cols.iter().any(|c| c == "tool_call_id") { conn.execute("ALTER TABLE tool_runs ADD COLUMN tool_call_id TEXT", [])?; }
        conn.execute_batch("CREATE INDEX IF NOT EXISTS idx_tool_runs_session ON tool_runs(session_id,id);")?;
        let mut notes = Vec::new();
        let check: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0)).unwrap_or_else(|e| e.to_string());
        if check != "ok" { notes.push(format!("[database integrity check FAILED: {} — use /backup now and consider restoring]", check)); }
        let interrupted = conn.execute("UPDATE tool_runs SET status='interrupted' WHERE status='running'", [])?;
        if interrupted > 0 { notes.push(format!("[recovery: {} tool run(s) were interrupted by a previous crash and are marked 'interrupted']", interrupted)); }
        let latest: Option<String> = conn.query_row("SELECT id FROM sessions ORDER BY updated_at DESC LIMIT 1", [], |r| r.get(0)).ok();
        let session_id = latest.unwrap_or_else(new_session_id);
        let now = Utc::now().to_rfc3339();
        conn.execute("INSERT OR IGNORE INTO sessions(id,created_at,updated_at,title) VALUES(?1,?2,?2,?3)", params![session_id, now, DEFAULT_TITLE])?;
        Ok(Self { conn, session_id, notes })
    }
    fn setting(&self, key: &str) -> Option<String> { self.conn.query_row("SELECT value FROM settings WHERE key=?1", params![key], |r| r.get(0)).ok() }
    fn set_setting(&self, key: &str, value: &str) -> Result<()> { self.conn.execute("INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2", params![key, value])?; Ok(()) }
    /// Deletes the last `n` user turns (prompt + everything after it) from the current context.
    fn undo(&self, n: usize) -> Result<usize> {
        let seq: Option<i64> = self.conn.query_row("SELECT seq FROM messages WHERE session_id=?1 AND seq>=(SELECT context_start_seq FROM sessions WHERE id=?1) AND json_extract(message_json,'$.role')='user' ORDER BY seq DESC LIMIT 1 OFFSET ?2", params![self.session_id, n.saturating_sub(1) as i64], |r| r.get(0)).ok();
        let Some(seq) = seq else { return Err(anyhow!("Not that many turns in the current context")) };
        Ok(self.conn.execute("DELETE FROM messages WHERE session_id=?1 AND seq>=?2", params![self.session_id, seq])?)
    }
    fn delete_session(&mut self, id: &str) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM tool_runs WHERE session_id=?1", params![id])?;
        tx.execute("DELETE FROM messages WHERE session_id=?1", params![id])?;
        tx.execute("DELETE FROM sessions WHERE id=?1", params![id])?;
        tx.commit()?;
        if id == self.session_id {
            match self.list_sessions(1)?.into_iter().next() { Some(s) => self.session_id = s.id, None => self.new_session()? }
        }
        Ok(())
    }
    fn history(&self) -> Vec<String> {
        let q = || -> Result<Vec<String>> {
            let mut st = self.conn.prepare("SELECT json_extract(message_json,'$.content') FROM messages WHERE json_extract(message_json,'$.role')='user' ORDER BY id DESC LIMIT 200")?;
            let rows = st.query_map([], |r| r.get::<_, String>(0))?;
            Ok(rows.filter_map(|r| r.ok()).collect())
        };
        let mut v = q().unwrap_or_default(); v.reverse(); v
    }
    fn load_messages(&self) -> Result<Vec<ChatMessage>> {
        let mut stmt = self.conn.prepare("SELECT message_json FROM messages WHERE session_id=?1 AND seq >= (SELECT context_start_seq FROM sessions WHERE id=?1) ORDER BY seq")?;
        let rows = stmt.query_map(params![self.session_id], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows { let raw = row?; if let Ok(v) = serde_json::from_str::<Value>(&raw) { out.push(ChatMessage::from_value(&v)); } }
        Ok(out)
    }
    fn next_seq(&self) -> Result<i64> { Ok(self.conn.query_row("SELECT COALESCE(MAX(seq),0)+1 FROM messages WHERE session_id=?1", params![self.session_id], |r| r.get(0))?) }
    fn save_message(&self, msg: &ChatMessage) -> Result<()> {
        let seq = self.next_seq()?;
        self.conn.execute("INSERT INTO messages(session_id,seq,message_json) VALUES(?1,?2,?3)", params![self.session_id, seq, msg.to_value().to_string()])?;
        self.touch()
    }
    fn touch(&self) -> Result<()> { self.conn.execute("UPDATE sessions SET updated_at=?1 WHERE id=?2", params![Utc::now().to_rfc3339(), self.session_id])?; Ok(()) }
    fn new_session(&mut self) -> Result<()> {
        self.session_id = new_session_id();
        self.conn.execute("INSERT INTO sessions(id,created_at,updated_at,title,context_start_seq) VALUES(?1,?2,?2,?3,1)", params![self.session_id, Utc::now().to_rfc3339(), DEFAULT_TITLE])?;
        Ok(())
    }
    fn clear_context(&self) -> Result<()> {
        let next = self.next_seq()?;
        self.conn.execute("UPDATE sessions SET context_start_seq=?1,updated_at=?2 WHERE id=?3", params![next, Utc::now().to_rfc3339(), self.session_id])?;
        Ok(())
    }
    fn title(&self) -> String { self.conn.query_row("SELECT title FROM sessions WHERE id=?1", params![self.session_id], |r| r.get(0)).unwrap_or_default() }
    fn set_title(&self, t: &str) -> Result<()> { self.conn.execute("UPDATE sessions SET title=?1 WHERE id=?2", params![t, self.session_id])?; Ok(()) }
    fn auto_title(&self, first_user_text: &str) -> Result<()> {
        if self.title() == DEFAULT_TITLE {
            let t: String = first_user_text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect();
            if !t.is_empty() { self.set_title(&t)?; }
        }
        Ok(())
    }
    fn begin_tool(&self, call_id: &str, name: &str, command: Option<&str>, approved: Option<bool>, status: &str) -> Result<i64> {
        self.conn.execute("INSERT INTO tool_runs(session_id,created_at,tool_name,command,approved,stdout,stderr,status,tool_call_id) VALUES(?1,?2,?3,?4,?5,'','',?6,?7)",
            params![self.session_id, Utc::now().to_rfc3339(), name, command, approved.map(|v| v as i32), status, call_id])?;
        self.touch()?;
        Ok(self.conn.last_insert_rowid())
    }
    fn finish_tool(&self, id: i64, stdout: &str, stderr: &str, exit: Option<i32>, ms: u128, status: &str) -> Result<()> {
        self.conn.execute("UPDATE tool_runs SET stdout=?1,stderr=?2,exit_code=?3,duration_ms=?4,status=?5 WHERE id=?6", params![stdout, stderr, exit, ms as i64, status, id])?;
        self.touch()
    }
    fn list_sessions(&self, limit: usize) -> Result<Vec<SessionInfo>> {
        let mut st = self.conn.prepare("SELECT s.id,s.title,s.updated_at,(SELECT COUNT(*) FROM messages m WHERE m.session_id=s.id),(SELECT COUNT(*) FROM tool_runs t WHERE t.session_id=s.id) FROM sessions s ORDER BY s.updated_at DESC LIMIT ?1")?;
        let rows = st.query_map(params![limit as i64], |r| Ok(SessionInfo { id: r.get(0)?, title: r.get(1)?, updated: r.get(2)?, msgs: r.get(3)?, runs: r.get(4)? }))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }
    /// `arg`: 1-based index from /sessions, or a unique id prefix. Empty → current session.
    fn resolve_session(&self, arg: &str) -> Result<String> {
        let arg = arg.trim();
        if arg.is_empty() { return Ok(self.session_id.clone()); }
        if let Ok(n) = arg.parse::<usize>() {
            if n == 0 { return Err(anyhow!("Session numbers start at 1")); }
            return self.list_sessions(n)?.into_iter().nth(n - 1).map(|s| s.id).ok_or_else(|| anyhow!("No session #{}", n));
        }
        let mut st = self.conn.prepare("SELECT id FROM sessions WHERE substr(id,1,?2)=?1 LIMIT 3")?;
        let ids: Vec<String> = st.query_map(params![arg, arg.chars().count() as i64], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        match ids.len() { 0 => Err(anyhow!("No session matches '{}'", arg)), 1 => Ok(ids[0].clone()), _ => Err(anyhow!("'{}' is ambiguous; use more characters", arg)) }
    }
    fn switch_session(&mut self, id: String) -> Result<()> { self.session_id = id; self.touch() }
    fn all_messages(&self, id: &str) -> Result<Vec<(i64, Value)>> {
        let mut st = self.conn.prepare("SELECT seq,message_json FROM messages WHERE session_id=?1 ORDER BY seq")?;
        let rows = st.query_map(params![id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = Vec::new();
        for r in rows { let (seq, raw) = r?; out.push((seq, serde_json::from_str(&raw).unwrap_or_else(|_| json!({"role":"unknown","content":raw})))); }
        Ok(out)
    }
    fn tool_runs(&self, id: &str) -> Result<Vec<ToolRun>> {
        let mut st = self.conn.prepare("SELECT id,created_at,tool_name,tool_call_id,command,approved,COALESCE(stdout,''),COALESCE(stderr,''),exit_code,duration_ms,status FROM tool_runs WHERE session_id=?1 ORDER BY id")?;
        let rows = st.query_map(params![id], |r| Ok(ToolRun { id: r.get(0)?, created_at: r.get(1)?, tool: r.get(2)?, call_id: r.get(3)?, command: r.get(4)?, approved: r.get::<_, Option<i64>>(5)?.map(|v| v != 0), stdout: r.get(6)?, stderr: r.get(7)?, exit: r.get(8)?, ms: r.get(9)?, status: r.get(10)? }))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }
    fn session_meta(&self, id: &str) -> Result<(String, String, String)> {
        Ok(self.conn.query_row("SELECT title,created_at,updated_at FROM sessions WHERE id=?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?)
    }
    fn export_json(&self, id: &str) -> Result<String> {
        let (title, created, updated) = self.session_meta(id)?;
        let runs: Vec<Value> = self.tool_runs(id)?.into_iter().map(|t| json!({"id":t.id,"created_at":t.created_at,"tool":t.tool,"tool_call_id":t.call_id,"command":t.command,"approved":t.approved,"stdout":t.stdout,"stderr":t.stderr,"exit_code":t.exit,"duration_ms":t.ms,"status":t.status})).collect();
        let msgs: Vec<Value> = self.all_messages(id)?.into_iter().map(|(s, m)| json!({"seq":s,"message":m})).collect();
        Ok(serde_json::to_string_pretty(&json!({"localpilot_export":1,"session":{"id":id,"title":title,"created_at":created,"updated_at":updated},"messages":msgs,"tool_runs":runs}))?)
    }
    fn export_markdown(&self, id: &str) -> Result<String> {
        let (title, created, updated) = self.session_meta(id)?;
        let mut o = format!("# {}\n\n- session: `{}`\n- created: {}\n- updated: {}\n- exported: {}\n\n> May contain sensitive prompts, commands and output.\n\n## Conversation\n\n", title, id, created, updated, Utc::now().to_rfc3339());
        for (seq, m) in self.all_messages(id)? {
            let role = m["role"].as_str().unwrap_or("?");
            o.push_str(&format!("### #{} {}", seq, role));
            if let Some(cid) = m["tool_call_id"].as_str() { o.push_str(&format!(" (result of `{}`)", cid)); }
            o.push_str("\n\n");
            if let Some(c) = m["content"].as_str() { if !c.is_empty() { o.push_str(&fenced(c)); } }
            for call in m["tool_calls"].as_array().into_iter().flatten() {
                o.push_str(&format!("**tool call** `{}` id `{}`\n\n{}", call["function"]["name"].as_str().unwrap_or("?"), call["id"].as_str().unwrap_or("?"), fenced(call["function"]["arguments"].as_str().unwrap_or(""))));
            }
        }
        o.push_str("## Tool runs\n\n");
        for t in self.tool_runs(id)? {
            o.push_str(&format!("### run {} — {} — {} ({})\n\n- approved: {:?}\n- exit: {:?}\n- duration_ms: {:?}\n- call id: {}\n\n", t.id, t.tool, t.status, t.created_at, t.approved, t.exit, t.ms, t.call_id.as_deref().unwrap_or("-")));
            if let Some(c) = &t.command { o.push_str(&format!("command:\n\n{}", fenced(c))); }
            if !t.stdout.is_empty() { o.push_str(&format!("stdout:\n\n{}", fenced(&t.stdout))); }
            if !t.stderr.is_empty() { o.push_str(&format!("stderr:\n\n{}", fenced(&t.stderr))); }
        }
        Ok(o)
    }
    /// Consistent online snapshot (safe with WAL).
    fn backup(&self, path: &str) -> Result<()> {
        if Path::new(path).exists() { return Err(anyhow!("{} already exists; refusing to overwrite", path)); }
        if let Some(parent) = Path::new(path).parent() { if !parent.as_os_str().is_empty() { fs::create_dir_all(parent)?; } }
        self.conn.execute("VACUUM INTO ?1", params![path])?;
        Ok(())
    }
}
fn fenced(s: &str) -> String {
    let mut longest = 0; let mut run = 0;
    for c in s.chars() { if c == '`' { run += 1; longest = longest.max(run); } else { run = 0; } }
    let f = "`".repeat((longest + 1).max(3));
    format!("{}\n{}\n{}\n\n", f, s.trim_end_matches('\n'), f)
}

