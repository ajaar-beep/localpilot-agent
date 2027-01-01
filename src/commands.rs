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
    "  /memory [global|project|session] [add <text> | del <n>]",
    "  /note add [global|project|session] <summary>  keep the last reply · /notes · /note show|del <id>",
    "  /rollback [n]         restore the last n files the agent wrote",
    "  /partial [tokens|off] · /think [auto|on|off]",
    "  /bench · /bench make <dir> · /bench check <dir>",
    "  /cpu [quiet|balanced|full|default]   CPU use of the server LocalPilot starts",
    "  /calibrate [full|official] [redo]   benchmark the loaded model and set its limits",
    "  /calibrate <ifeval|rules|input|vars|bfcl|tools|rewrite|basic>   one part only",
    "  /split on|off         split a long list in your prompt to the calibrated task size",
    "  /pick on|off|report   a small model suggests skills; watches tool choice",
    "  /record on|off        keep your yes/no decisions in localpilot-data/decisions.jsonl (on)",
    "  /compact · /compact auto on|off   model-written summary replaces old context",
    "  /continue             resume an answer that stopped early · Tab completes commands",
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
        "/record" => {
            if !arg.is_empty() { app.store.set_setting("record", if arg == "off" { "off" } else { "on" })?; }
            let now = app.store.setting("record").unwrap_or_else(|| "on".into()); app.log(format!("[recording decisions: {} — {}/{}]", now, DATA_DIR, DECISIONS));
        }
        "/pick" => match arg {
            "report" => { let text = fs::read_to_string(Path::new(DATA_DIR).join(DECISIONS)).unwrap_or_default(); app.log(format!("[{}]", pick_report(&text))); }
            "on" => { app.store.set_setting("pick", "on")?; app.picker_broken = false; app.heads = None; app.log("[picker on: put all-MiniLM-L6-v2 (.gguf) in models/picker/, or run llama-server --embeddings on picker_endpoint]"); }
            "off" => { app.store.set_setting("pick", "off")?; if let Some(mut p) = app.picker_server.take() { let _ = p.kill(); let _ = p.wait(); } app.log("[picker off]"); }
            _ => app.log(format!("[picker: {} — /pick on|off|report]", if picking(app) { "on" } else { "off" })),
        },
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
            if confirm(app, terminal, format!("Permanently delete session {} — {}?", id, title))? { app.store.delete_session(&id)?; app.store.purge_extras(&id)?; app.reload()?; app.history = app.store.history(); app.log("[session deleted]"); }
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
            let (scope, rest) = match arg.split_once(' ').unwrap_or((arg, "")) { (s, r) if SCOPES.contains(&s) => (s, r.trim()), _ => ("global", arg) };
            let mut m = level_memory(app, scope);
            if let Some(t) = rest.strip_prefix("add ") { m.push(t.trim().to_string()); save_level_memory(app, scope, &m)?; }
            else if let Some(n) = rest.strip_prefix("del ") { let n: usize = n.trim().parse()?; if n == 0 || n > m.len() { return Err(anyhow!("No memory #{}", n)); } m.remove(n - 1); save_level_memory(app, scope, &m)?; }
            else if !rest.is_empty() { return Err(anyhow!("Usage: /memory [global|project|session] [add <text> | del <n>]")); }
            let shown: Vec<&str> = if arg.is_empty() { SCOPES.to_vec() } else { vec![scope] };
            for sc in shown { let m = level_memory(app, sc); app.log(format!("[{} memory: {} item(s)]", sc, m.len())); for (i, l) in m.iter().enumerate() { app.log(format!("  {}. {}", i + 1, l)); } }
        }
        "/notes" => {
            let notes = app.visible_notes();
            app.log(format!("[{} note(s)]", notes.len()));
            for n in notes { app.log(format!("  #{} ({}) {}", n.id, n.scope.split(':').next().unwrap_or(""), n.summary)); }
        }
        "/note" => {
            let (action, rest) = arg.split_once(' ').map(|(a, r)| (a, r.trim())).ok_or_else(|| anyhow!("Usage: /note add [scope] <summary> | show <id> | del <id>"))?;
            match action {
                "add" => {
                    let (scope, summary) = match rest.split_once(' ') { Some((s, r)) if SCOPES.contains(&s) => (s, r.trim()), _ => ("project", rest) };
                    let body = app.messages.iter().rev().find(|m| m.role == "assistant" && m.content.as_deref().map_or(false, |c| !c.trim().is_empty())).and_then(|m| m.content.clone()).ok_or_else(|| anyhow!("No reply to keep yet"))?;
                    let id = app.store.add_note(&scope_key(app, scope), summary, &body)?; app.log(format!("[note #{} saved ({})]", id, scope));
                }
                "show" => { let out = recall(app, &json!({"id": rest})); app.log(format!("[note]\n{}", out)); }
                "del" => { let id: i64 = rest.trim_start_matches('#').parse()?; if !app.visible_notes().iter().any(|n| n.id == id) { return Err(anyhow!("No note #{}", id)); } app.store.delete_note(id)?; app.log("[note deleted]"); }
                _ => return Err(anyhow!("Usage: /note <add|show|del> …")),
            }
        }
        "/rollback" => {
            let n: usize = if arg.is_empty() { 1 } else { arg.parse().context("Usage: /rollback [n]")? };
            let list = app.store.backups(n)?;
            if list.is_empty() { app.log("[nothing to roll back in this session]"); return Ok(()); }
            let names: Vec<&str> = list.iter().map(|b| b.1.as_str()).collect();
            if !confirm(app, terminal, format!("Restore, newest first: {}? (PowerShell changes are not covered)", names.join(", ")))? { return Ok(()); }
            for (id, path, before, after) in &list {
                if restore(path, before.as_deref(), after)? { app.store.drop_backup(*id)?; app.log(format!("[{} {}]", if before.is_some() { "restored" } else { "removed" }, path)); }
                else { app.log(format!("[warning: {} changed since the agent wrote it; left alone]", path)); break; }
            }
        }
        "/partial" => {
            if !arg.is_empty() {
                let v: u32 = if arg == "off" { 0 } else { arg.parse().context("Usage: /partial <tokens|off>")? };
                if v != 0 && v < 100 { return Err(anyhow!("Use at least 100 tokens")); }
                app.store.set_setting("partial", &v.to_string())?;
            }
            let v = app.partial(); app.log(if v == 0 { "[partial answers off]".into() } else { format!("[partial answers: {} tokens per part, up to {} parts, never above max_tokens {} per part]", v, app.config.partial_parts, app.config.max_tokens) });
        }
        "/think" => {
            if !arg.is_empty() { if !["auto", "on", "off"].contains(&arg) { return Err(anyhow!("Usage: /think <auto|on|off>")); } app.store.set_setting("think", arg)?; }
            app.log(format!("[thinking: {} — local servers only; some models ignore it, then start llama-server with --reasoning off]", app.thinking()));
        }
        "/compact" => {
            match arg { "auto on" => app.store.set_setting("auto_compact", "on")?, "auto off" => app.store.set_setting("auto_compact", "off")?, "auto" => {}, _ => return Err(anyhow!("Usage: /compact [auto on|off]")) }
            app.log(format!("[automatic compaction: {}]", if app.auto_compact() { "on" } else { "off" }));
        }
        "/bench" => {
            let (action, dir) = arg.split_once(' ').map(|(a, d)| (a, d.trim().trim_matches('"'))).ok_or_else(|| anyhow!("Usage: /bench | /bench make <dir> | /bench check <dir>"))?;
            let root = workspace_root(&app.config)?.join(dir);
            match action {
                "make" => { bench_make(&root)?; app.log(format!("[tasks written to {}; run each prompt with that task's folder as working directory, then /bench check]", plain(&root))); }
                "check" => for t in bench_tasks() { app.log(format!("  {:<9} {}", t.name, if bench_passed(&root.join(t.name), &t) { "PASS" } else { "FAIL" })); },
                _ => return Err(anyhow!("Usage: /bench | /bench make <dir> | /bench check <dir>")),
            }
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

