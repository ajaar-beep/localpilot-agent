// ───────────────────────────── slash commands ─────────────────────────────
const HELP: &[&str] = &[
    "  Alt+Enter new line · /paste <file> [instruction] sends a big file in parts",
    "  /stats · /task [text|clear]   token totals · pin the current task",
    "  /exit, /quit          leave LocalPilot",
    "  /shutdown             stop the model server",
    "  /new · /clear         new session · empty the model context",
    "  /sessions · /resume <n|id> · /title <text>",
    "  /delete <n|id>        delete a session (asks first)",
    "  /undo [n]             delete the last n prompts and their replies",
    "  /export [md|json] [n|id] · /backup [path]",
    "  /workdir [path]       show or change the working directory",
    "  /allow <dir> · /disallow <dir>   extra directories for file tools",
    "  /tools                list tools and permissions",
    "  /perm <tool|read|write|shell> <allow|ask|deny>",
    "  /memory [add <text> | del <n>]",
    "  /skills [category]    categories, or the skills in one",
    "  /skill <load|unload|default> <name>   this session · every session (repeat to remove)",
    "  /use <name,name> <message>   skills for one message",
    "  /model [name|local]   list or switch model profiles (local or online)",
];
fn confirm(app: &mut App, terminal: &mut Term, what: String) -> Result<bool> {
    app.log(format!("[APPROVAL NEEDED] {}", what)); app.approval = Some(what); app.scroll = 0;
    let ok = wait_for_approval(terminal, app); app.approval = None;
    let ok = ok?; if !ok { app.log("[cancelled]"); } Ok(ok)
}
fn handle_command(app: &mut App, terminal: &mut Term, server: &mut Option<Child>, text: &str) -> Result<()> {
    let (cmd, arg) = match text.split_once(char::is_whitespace) { Some((c, a)) => (c, a.trim()), None => (text, "") };
    match cmd {
        "/help" => for l in HELP { app.log(*l); },
        "/exit" | "/quit" => app.quit = true,
        "/stats" => { let s = &app.stats; let line = format!("[since launch: {} requests · {} tokens in · {} out · {:.0}s waiting and generating]", s.requests, s.prompt, s.output, s.seconds); app.log(line); }
        "/task" => {
            let key = format!("task.{}", app.store.session_id);
            if arg == "clear" { app.store.set_setting(&key, "")?; } else if !arg.is_empty() { app.store.set_setting(&key, arg)?; }
            let now = app.store.setting(&key).unwrap_or_default(); app.log(format!("[pinned task: {}]", if now.is_empty() { "none".to_string() } else { now }));
        }
        "/shutdown" => {
            if let Some(mut p) = server.take() { if confirm(app, terminal, "Stop the model server LocalPilot started?".into())? { p.kill()?; let _ = p.wait(); app.log("[model server stopped]"); } else { *server = Some(p); } }
            else {
                if !cfg!(windows) { return Err(anyhow!("LocalPilot did not start this server; stop it from the shell")); }
                // An external server: stop whatever listens on the local endpoint port (llama.cpp has no shutdown API used here).
                let url = reqwest::Url::parse(&app.config.endpoint)?;
                if !matches!(url.host_str(), Some("127.0.0.1") | Some("localhost")) { return Err(anyhow!("Endpoint is not local; not stopping anything")); }
                let port = url.port_or_known_default().unwrap_or(8080);
                let script = format!("Get-NetTCPConnection -LocalPort {} -State Listen | Select-Object -ExpandProperty OwningProcess -Unique | ForEach-Object {{ Get-Process -Id $_ | ForEach-Object {{ $_.ProcessName; Stop-Process -Id $_.Id -Force }} }}", port);
                if confirm(app, terminal, format!("Kill the process listening on port {}:\n{}", port, script))? {
                    let out = powershell_command(&script)?.output()?;
                    app.log(format!("[server stop: exit {:?}] {}{}", out.status.code(), String::from_utf8_lossy(&out.stdout).trim(), String::from_utf8_lossy(&out.stderr).trim()));
                }
            }
        }
        "/delete" => {
            if arg.is_empty() { return Err(anyhow!("Usage: /delete <n|id> (see /sessions)")); }
            let id = app.store.resolve_session(arg)?; let title = app.store.session_meta(&id)?.0;
            if confirm(app, terminal, format!("Permanently delete session {} — {}?", id, title))? { app.store.delete_session(&id)?; app.reload()?; app.history = app.store.history(); app.log("[session deleted]"); }
        }
        "/undo" => {
            let n: usize = if arg.is_empty() { 1 } else { arg.parse().context("Usage: /undo [n]")? };
            if n == 0 { return Err(anyhow!("Usage: /undo [n]")); }
            let count = app.store.undo(n)?; app.reload()?; app.history = app.store.history(); app.log(format!("[removed {} message(s); files and commands already run are NOT reverted]", count));
        }
        "/workdir" => {
            if !arg.is_empty() {
                let p = Path::new(arg.trim_matches('"')).canonicalize().context("No such directory")?;
                if !p.is_dir() { return Err(anyhow!("Not a directory")); }
                app.config.workspace = plain(&p); app.store.set_setting("workspace", &app.config.workspace)?;
            }
            let wd = plain(&workspace_root(&app.config)?); app.log(format!("[working directory: {}]", wd));
        }
        "/allow" | "/disallow" => {
            if arg.is_empty() { return Err(anyhow!("Usage: {} <dir>", cmd)); }
            let raw = arg.trim_matches('"');
            if cmd == "/allow" { let p = Path::new(raw).canonicalize().context("No such directory")?; if !p.is_dir() { return Err(anyhow!("Not a directory")); } let p = plain(&p); if !app.config.extra_dirs.contains(&p) { app.config.extra_dirs.push(p); } }
            else { let p = Path::new(raw).canonicalize().map(|p| plain(&p)).unwrap_or_else(|_| raw.to_string()); app.config.extra_dirs.retain(|d| d != &p && d != raw); }
            app.store.set_setting("extra_dirs", &serde_json::to_string(&app.config.extra_dirs)?)?;
            let l = app.config.extra_dirs.join(", "); app.log(format!("[extra directories: {}]", if l.is_empty() { "none".into() } else { l }));
        }
        "/tools" => {
            for (g, names) in GROUPS.iter() { for n in names.iter() { let line = format!("  /perm {:<17} {:<5} ({} group)", n, app.perm(n), g); app.log(line); } }
            app.log(format!("[model may load skills: {}]", skills(&app.config).iter().map(|s| s.name.clone()).collect::<Vec<_>>().join(", ")));
        }
        "/perm" => {
            let v: Vec<&str> = arg.split_whitespace().collect();
            if v.len() != 2 || !["allow", "ask", "deny"].contains(&v[1]) { return Err(anyhow!("Usage: /perm <tool|read|write|shell> <allow|ask|deny>")); }
            let names: Vec<&str> = GROUPS.iter().flat_map(|(g, ns)| ns.iter().filter(|n| *g == v[0] || **n == v[0]).copied()).collect();
            if names.is_empty() { return Err(anyhow!("Unknown tool or group '{}'", v[0])); }
            if v[1] == "allow" && names.contains(&"powershell") && !confirm(app, terminal, "Allow PowerShell to run WITHOUT asking? The model can then do anything your account can.".into())? { return Ok(()); }
            for n in &names { app.store.set_setting(&format!("perm.{}", n), v[1])?; }
            app.log(format!("[{}: {}]", names.join(", "), v[1]));
        }
        "/memory" => {
            let mut m = memory_lines();
            if let Some(t) = arg.strip_prefix("add ") { m.push(t.trim().to_string()); save_memory(&m)?; }
            else if let Some(n) = arg.strip_prefix("del ") { let n: usize = n.trim().parse()?; if n == 0 || n > m.len() { return Err(anyhow!("No memory #{}", n)); } m.remove(n - 1); save_memory(&m)?; }
            else if !arg.is_empty() { return Err(anyhow!("Usage: /memory [add <text> | del <n>]")); }
            app.log(format!("[memory: {} item(s), file {}]", m.len(), memory_path().display()));
            for (i, l) in m.iter().enumerate() { app.log(format!("  {}. {}", i + 1, l)); }
        }
        "/skills" => {
            let all = skills(&app.config);
            if all.is_empty() { app.log(format!("[no skills found in '{}']", app.config.skills_dir)); }
            else if arg.is_empty() {
                let mut cats: BTreeMap<&str, usize> = BTreeMap::new();
                for s in &all { *cats.entry(&s.category).or_default() += 1; }
                for (c, n) in cats { app.log(format!("  /skills {:<10} {} skill(s)", c, n)); }
                let a = app.active_skills(); app.log(format!("[active: {}]", if a.is_empty() { "none".into() } else { a.join(", ") }));
            } else {
                let d = app.default_skills();
                for s in all.iter().filter(|s| s.category == arg) {
                    let mark = if d.contains(&s.name) { " [default]" } else if app.skills.contains(&s.name) { " [loaded]" } else { "" };
                    app.log(format!("  /skill load {} (~{} tokens){} — {}", s.name, est_tokens(s.body.len(), app.cpt), mark, s.description));
                }
            }
        }
        "/skill" => {
            let (action, n) = arg.split_once(' ').map(|(a, n)| (a, n.trim().to_string())).ok_or_else(|| anyhow!("Usage: /skill <load|unload|default> <name>"))?;
            match action {
                "load" => { skill_body(&app.config, &n)?; if !app.skills.contains(&n) { app.skills.push(n.clone()); } app.log(format!("[skill] {} loaded for this session", n)); }
                "unload" => { app.skills.retain(|s| s != &n); app.log(format!("[skill] {} unloaded", n)); }
                "default" => {
                    let mut d = app.default_skills();
                    if d.contains(&n) { d.retain(|s| s != &n); app.log(format!("[skill] {} removed from defaults", n)); }
                    else { skill_body(&app.config, &n)?; d.push(n.clone()); app.log(format!("[skill] {} is now loaded in every session", n)); }
                    app.store.set_setting("default_skills", &serde_json::to_string(&d)?)?;
                }
                _ => return Err(anyhow!("Usage: /skill <load|unload|default> <name>")),
            }
            if app.active_skills().len() > 2 { app.log("[warning: more than 2 skills active; small context windows suffer]"); }
        }
        "/model" => {
            if arg.is_empty() {
                app.log(format!("  /model local{}", if app.profile == "local" { "  [current]" } else { "" }));
                let lines: Vec<String> = app.home.0.profiles.iter().map(|(n, p)| format!("  /model {}{} — {} @ {}", n, if *n == app.profile { "  [current]" } else { "" }, p.model, p.endpoint)).collect();
                for l in lines { app.log(l); }
            } else {
                if let Some(p) = app.home.0.profiles.get(arg).cloned() {
                    if !is_local(&p.endpoint) && !confirm(app, terminal, format!("Go ONLINE? This whole conversation, memory, skills, file contents and command output will be sent to {}. It may cost money.", p.endpoint))? { return Ok(()); }
                }
                app.use_profile(arg)?; app.log(format!("[model profile: {} — {} @ {}]", app.profile, app.config.model, app.config.endpoint));
            }
        }
        "/clear" => { app.store.clear_context()?; app.reload()?; app.log("[model context cleared; earlier messages and tool records remain archived in SQLite]"); }
        "/new" => { app.store.new_session()?; app.skills.clear(); app.reload()?; app.log("[new persistent session started]"); }
        "/sessions" => {
            let cur = app.store.session_id.clone();
            for (i, s) in app.store.list_sessions(20)?.iter().enumerate() {
                app.log(format!("{}{:>2}. {} · {} msgs · {} tool runs · {} · {}", if s.id == cur { "*" } else { " " }, i + 1, s.updated.get(..16).unwrap_or(&s.updated).replace('T', " "), s.msgs, s.runs, s.id, s.title));
            }
            app.log("(* = current; /resume <n|id-prefix>)");
        }
        "/resume" => {
            if arg.is_empty() { return Err(anyhow!("Usage: /resume <n|id-prefix>")); }
            let id = app.store.resolve_session(arg)?; app.store.switch_session(id.clone())?; app.skills.clear(); app.reload()?;
            app.log(format!("[resumed session {} — {}]", id, app.store.title()));
            let recent: Vec<(String, String)> = app.messages.iter().filter(|m| (m.role == "user" || m.role == "assistant") && m.content.as_deref().map_or(false, |c| !c.trim().is_empty())).rev().take(6).map(|m| (m.role.clone(), head(m.content.as_deref().unwrap_or(""), 300).to_string())).collect();
            for (r, c) in recent.into_iter().rev() { app.log(format!("  {}: {}", r, c)); }
        }
        "/title" => { if arg.is_empty() { return Err(anyhow!("Usage: /title <text>")); } app.store.set_title(arg)?; app.log("[title updated]"); }
        "/export" => {
            let mut parts = arg.split_whitespace().collect::<Vec<_>>();
            let fmt = if matches!(parts.first(), Some(&"md") | Some(&"json")) { parts.remove(0) } else { "md" };
            let id = app.store.resolve_session(&parts.join(" "))?;
            let body = if fmt == "json" { app.store.export_json(&id)? } else { app.store.export_markdown(&id)? };
            fs::create_dir_all(&app.config.export_dir)?;
            let path = Path::new(&app.config.export_dir).join(format!("{}.{}", id, fmt));
            fs::write(&path, body)?; app.log(format!("[exported to {} — may contain sensitive data]", path.display()));
        }
        "/backup" => {
            let path = if arg.is_empty() { format!("localpilot-data/backups/localpilot-{}.sqlite3", Utc::now().format("%Y%m%dT%H%M%SZ")) } else { arg.to_string() };
            app.store.backup(&path)?; app.log(format!("[database snapshot written to {}]", path));
        }
        other => return Err(anyhow!("Unknown command {} (try /help)", other)),
    }
    Ok(())
}

