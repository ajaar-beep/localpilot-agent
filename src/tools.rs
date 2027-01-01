// ───────────────────────────── tools & dynamic exposure ─────────────────────────────
const GROUPS: [(&str, &[&str]); 3] = [
    ("read", &["workspace_list", "workspace_read", "workspace_search"]),
    ("write", &["workspace_write", "workspace_edit"]),
    ("shell", &["powershell"]),
];
fn tool_def(name: &str) -> Value {
    match name {
        "workspace_list" => json!({"type":"function","function":{"name":"workspace_list","description":"List a directory with file sizes in bytes. Relative paths resolve from the working directory; empty = the working directory.","parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":[]}}}),
        "workspace_read" => json!({"type":"function","function":{"name":"workspace_read","description":"Read a text file of any size in chunks. Reports total size; pass offset (bytes) to continue.","parameters":{"type":"object","properties":{"path":{"type":"string"},"offset":{"type":"integer"}},"required":["path"]}}}),
        "workspace_write" => json!({"type":"function","function":{"name":"workspace_write","description":"Create or replace a UTF-8 text file in the workspace.","parameters":{"type":"object","properties":{"path":{"type":"string"},"content":{"type":"string"}},"required":["path","content"]}}}),
        "workspace_edit" => json!({"type":"function","function":{"name":"workspace_edit","description":"Change part of an existing text file. old_text must appear exactly once; include enough surrounding lines to make it unique. Prefer this over rewriting a file.","parameters":{"type":"object","properties":{"path":{"type":"string"},"old_text":{"type":"string"},"new_text":{"type":"string"}},"required":["path","old_text","new_text"]}}}),
        "workspace_search" => json!({"type":"function","function":{"name":"workspace_search","description":"Search workspace text files for a literal case-insensitive string.","parameters":{"type":"object","properties":{"query":{"type":"string"}},"required":["query"]}}}),
        "powershell" => json!({"type":"function","function":{"name":"powershell","description":if cfg!(windows) { "Run a PowerShell command on Windows. Needs user approval each time." } else { "Run a POSIX sh command (not PowerShell syntax; this is not Windows). Needs user approval each time." },"parameters":{"type":"object","properties":{"command":{"type":"string"}},"required":["command"]}}}),
        _ => json!({"type":"function","function":{"name":"enable_tools","description":"Enable more tools. Groups: read (list/read/search files), write (write and edit files), shell (PowerShell).","parameters":{"type":"object","properties":{"groups":{"type":"array","items":{"type":"string"}}},"required":["groups"]}}}),
    }
}
fn groups_for_text(text: &str) -> Vec<&'static str> {
    let t = text.to_lowercase();
    let has = |ws: &[&str]| ws.iter().any(|w| t.contains(w));
    let shell = has(&["run ", "execute", "command", "powershell", "shell", "install", "build", "compile", "test", "git ", "cargo", "npm", "pip ", "python", "script", "process", "service", "winget", "ping", "curl", "terminal"]);
    let write = has(&["write", "create", "edit", "modify", "save", "fix", "implement", "add ", "update", "refactor", "generate", "rename", "patch", "append", "replace"]);
    let read = has(&["file", "folder", "directory", "workspace", "read", "open", "list", "search", "find", "look", "show", "code", "project", "repo", "src", "summar", "check", "review", "analy", ".rs", ".py", ".md", ".txt", ".toml", ".json"]);
    let mut g = Vec::new();
    if read || write || shell { g.push("read"); }
    if write { g.push("write"); }
    if shell { g.push("shell"); }
    g
}
fn exposed_tools(enabled: &HashSet<String>, all: bool) -> Vec<Value> {
    let mut v = Vec::new();
    for (g, names) in GROUPS.iter() { if all || enabled.contains(*g) { for n in names.iter() { v.push(tool_def(n)); } } }
    if !all && enabled.len() < GROUPS.len() { v.push(tool_def("enable_tools")); }
    v
}
fn tool_group(name: &str) -> Option<&'static str> { GROUPS.iter().find(|(_, ns)| ns.contains(&name)).map(|(g, _)| *g) }

fn truncate(s: String) -> String {
    trim_ends(&s, TOOL_LIMIT.load(std::sync::atomic::Ordering::Relaxed))
}
/// Drops the Windows verbatim prefix that canonicalize() adds (PowerShell and users dislike it).
fn plain(p: &Path) -> String { let s = p.display().to_string(); s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s) }
fn workspace_root(cfg: &Config) -> Result<PathBuf> {
    let p = PathBuf::from(&cfg.workspace); if !p.exists() { fs::create_dir_all(&p).context("Creating workspace")?; }
    p.canonicalize().context("Resolving workspace directory")
}
fn allowed(cfg: &Config, root: &Path, p: &Path) -> bool {
    p.starts_with(root) || cfg.extra_dirs.iter().filter_map(|d| Path::new(d).canonicalize().ok()).any(|d| p.starts_with(d))
}
/// Relative or absolute path → canonical path inside an allowed directory. `..` is rejected.
/// Missing trailing components are kept (for new files); the nearest existing ancestor is what gets checked.
fn resolve(cfg: &Config, raw: &str) -> Result<PathBuf> {
    let root = workspace_root(cfg)?;
    let p = Path::new(raw.trim());
    if p.components().any(|c| matches!(c, Component::ParentDir)) { return Err(anyhow!("'..' is not allowed in paths")); }
    let full = if p.is_absolute() { p.to_path_buf() } else { root.join(p) };
    let mut base = full.as_path(); let mut tail = Vec::new();
    while fs::symlink_metadata(base).is_err() {
        tail.push(base.file_name().ok_or_else(|| anyhow!("Invalid path"))?);
        base = base.parent().ok_or_else(|| anyhow!("Invalid path"))?;
    }
    let mut out = base.canonicalize().context("Resolving path")?;
    for t in tail.into_iter().rev() { out.push(t); }
    if !allowed(cfg, &root, &out) { return Err(anyhow!("'{}' is outside the allowed directories. Working directory: {}. The user can add one with /allow <dir>.", raw, plain(&root))); }
    Ok(out)
}
fn list_workspace(cfg: &Config, path: &str) -> Result<String> {
    let dir = resolve(cfg, path)?;
    if !dir.is_dir() { return Err(anyhow!("Not a directory: {}", plain(&dir))); }
    let mut entries = vec![format!("Directory: {}", plain(&dir))];
    for item in fs::read_dir(dir)?.take(300) { let item = item?; let m = item.metadata()?; let name = item.file_name().to_string_lossy().to_string(); entries.push(if m.is_dir() { format!("[DIR] {}", name) } else { format!("      {} ({} bytes)", name, m.len()) }); }
    if entries.len() == 1 { entries.push("(empty)".into()); }
    Ok(entries.join("\n"))
}
fn read_workspace(cfg: &Config, path: &str, offset: u64, seen: &mut ReadLog) -> Result<String> {
    let file = resolve(cfg, path)?; if !file.is_file() { return Err(anyhow!("Not a regular file: {}", plain(&file))); }
    let total = fs::metadata(&file)?.len();
    let mut f = fs::File::open(&file)?; f.seek(SeekFrom::Start(offset.min(total)))?;
    let mut data = Vec::new(); // Never larger than what reaches the model, or the middle of a chunk would be cut unseen.
    let chunk = READ_CHUNK.min(TOOL_LIMIT.load(std::sync::atomic::Ordering::Relaxed).saturating_sub(600));
    f.take(chunk as u64).read_to_end(&mut data)?;
    if data.contains(&0) { return Ok(format!("{}: {} bytes, binary (not shown)", plain(&file), total)); }
    // Do not split a UTF-8 character at the chunk end.
    if let Err(e) = std::str::from_utf8(&data) { if e.error_len().is_none() && e.valid_up_to() > 0 { data.truncate(e.valid_up_to()); } }
    let start = offset.min(total); let end = start + data.len() as u64;
    seen.read(&file, start, end);
    let more = if end < total { format!("; continue with offset={}", end) } else { String::new() };
    Ok(format!("[{}: {} bytes total; showing bytes {}..{}{}]\n{}", plain(&file), total, start, end, more, String::from_utf8_lossy(&data)))
}
fn write_workspace(cfg: &Config, path: &str, content: &str, seen: &mut ReadLog) -> Result<String> {
    if content.len() > 1_000_000 { return Err(anyhow!("Refusing write larger than 1 MB")); }
    let file = resolve(cfg, path)?;
    if let Some(parent) = file.parent() { fs::create_dir_all(parent)?; }
    if !seen.may_overwrite(&file) { return Err(anyhow!(UNREAD)); }
    fs::write(&file, content)?; seen.wrote(&file); Ok(format!("Wrote {} bytes to {}", content.len(), plain(&file)))
}
/// Replaces the single occurrence of `old`. Files with Windows line endings also match plain "\n" input.
fn edit_text(text: &str, old: &str, new: &str) -> Result<String> {
    if old.is_empty() { return Err(anyhow!("old_text cannot be empty")); }
    let (mut old, mut new) = (old.to_string(), new.to_string());
    if !text.contains(&old) && text.contains("\r\n") {
        let crlf = |s: &str| s.replace("\r\n", "\n").replace('\n', "\r\n");
        old = crlf(&old); new = crlf(&new);
    }
    if old == new { return Err(anyhow!("old_text and new_text are the same, so nothing would change.")); }
    // Counts overlapping matches too.
    match text.char_indices().filter(|(i, _)| text[*i..].starts_with(&old)).count() {
        1 => Ok(text.replacen(&old, &new, 1)),
        0 => Err(anyhow!("old_text was not found. Read the file and copy the text exactly, including spaces.")),
        n => Err(anyhow!("old_text appears {} times. Add surrounding lines so it appears once.", n)),
    }
}
fn edit_workspace(cfg: &Config, path: &str, old: &str, new: &str, seen: &mut ReadLog) -> Result<String> {
    let file = resolve(cfg, path)?; if !file.is_file() { return Err(anyhow!("Not a regular file: {}", plain(&file))); }
    if fs::metadata(&file)?.len() > 1_000_000 { return Err(anyhow!("Refusing to edit a file larger than 1 MB")); }
    let text = fs::read_to_string(&file).context("Only UTF-8 text files can be edited")?;
    let out = edit_text(&text, old, new)?;
    if out.len() > 1_000_000 { return Err(anyhow!("Refusing write larger than 1 MB")); }
    // An edit does not show the model the rest of the file.
    let knew = seen.may_overwrite(&file);
    fs::write(&file, &out)?; if knew { seen.wrote(&file); }
    Ok(format!("Edited {}: {} bytes are now {} bytes", plain(&file), text.len(), out.len()))
}
fn search_workspace(cfg: &Config, query: &str) -> Result<String> {
    if query.is_empty() { return Err(anyhow!("Search query cannot be empty")); }
    let q = query.to_lowercase();
    let root = workspace_root(cfg)?; let mut stack = vec![root.clone()]; let mut hits = Vec::new(); let mut visited = 0usize;
    while let Some(dir) = stack.pop() { for entry in fs::read_dir(dir)? { let entry = entry?; let path = entry.path(); let ty = entry.file_type()?;
        if ty.is_symlink() { continue; } if ty.is_dir() { stack.push(path); continue; } if !ty.is_file() { continue; }
        visited += 1; if visited > 2000 { return Ok(format!("Search stopped after 2000 files.\n{}", hits.join("\n"))); }
        if let Ok(data) = fs::read_to_string(&path) { for (i, line) in data.lines().enumerate() { if line.to_lowercase().contains(&q) { hits.push(format!("{}:{}: {}", path.strip_prefix(&root).unwrap_or(&path).display(), i + 1, line)); if hits.len() >= 100 { return Ok(hits.join("\n")); } } } }
    }}
    Ok(if hits.is_empty() {"No matches.".into()} else {hits.join("\n")})
}
fn execute_non_shell(cfg: &Config, name: &str, args: &Value, seen: &mut ReadLog) -> Result<String> {
    match name {
        "workspace_list" => list_workspace(cfg, args["path"].as_str().unwrap_or("")),
        "workspace_read" => read_workspace(cfg, args["path"].as_str().ok_or_else(|| anyhow!("Missing path"))?, args["offset"].as_u64().or_else(|| args["offset"].as_str().and_then(|v| v.parse().ok())).unwrap_or(0), seen),
        "workspace_edit" => edit_workspace(cfg, args["path"].as_str().ok_or_else(|| anyhow!("Missing path"))?, args["old_text"].as_str().ok_or_else(|| anyhow!("Missing old_text"))?, args["new_text"].as_str().ok_or_else(|| anyhow!("Missing new_text"))?, seen),
        "workspace_write" => write_workspace(cfg, args["path"].as_str().ok_or_else(|| anyhow!("Missing path"))?, args["content"].as_str().ok_or_else(|| anyhow!("Missing content"))?, seen),
        "workspace_search" => search_workspace(cfg, args["query"].as_str().ok_or_else(|| anyhow!("Missing query"))?),
        _ => Err(anyhow!("Unknown tool: {}", name)),
    }
}

