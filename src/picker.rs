// ───────────────────────────── your decisions, and the picker: a small embedding model that proposes; you decide ─────────────────────────────
const DECISIONS: &str = "decisions.jsonl";
const PICKER_CHARS: usize = 800; // MiniLM reads about 256 word pieces
const SKILL_MIN: f32 = 0.35; // a starting value; tune it from the scores kept in decisions.jsonl
fn kind_groups(kind: &str) -> Vec<&'static str> { match kind { "read" => vec!["read"], "write" => vec!["read", "write"], "shell" => vec!["read", "shell"], _ => Vec::new() } }
/// Secrets removed, long text cut.
fn kept(text: &str) -> String { head(&redact(text), PICKER_CHARS).to_string() }
/// Appends one decision to localpilot-data/decisions.jsonl. The file stays on this computer; /record off stops it.
fn record(app: &App, kind: &str, mut data: Value) {
    if app.bench || app.store.setting("record").as_deref() == Some("off") { return; }
    data["kind"] = json!(kind); data["time"] = json!(Utc::now().to_rfc3339()); data["session"] = json!(app.store.session_id); data["model"] = json!(app.config.model);
    let line = data.to_string() + "\n";
    let _ = fs::create_dir_all(DATA_DIR);
    let _ = fs::OpenOptions::new().create(true).append(true).open(Path::new(DATA_DIR).join(DECISIONS)).and_then(|mut f| io::Write::write_all(&mut f, line.as_bytes()));
}
/// On when you said so, or by default when a model is in models/picker/.
fn picking(app: &App) -> bool {
    !app.bench && match app.store.setting("pick").as_deref() { Some("on") => true, Some("off") => false, _ => picker_model().is_some() }
}
fn picker_model() -> Option<PathBuf> {
    app_roots().iter().flat_map(|r| fs::read_dir(r.join("models").join("picker")).into_iter().flatten().flatten().map(|e| e.path()))
        .find(|p| p.extension().map_or(false, |x| x.eq_ignore_ascii_case("gguf")))
}
/// Makes sure the embedding server answers; starts it from models/picker/ when it can.
async fn ensure_picker(client: &reqwest::Client, endpoint: &str, server_command: Option<String>, server: &mut Option<Child>) -> Result<()> {
    let endpoint = endpoint.trim_end_matches('/').to_string();
    if !is_local(&endpoint) { return Err(anyhow!("picker_endpoint must be on this computer")); }
    let health = format!("{}/health", endpoint.strip_suffix("/v1").unwrap_or(&endpoint));
    let ready = || client.get(&health).timeout(Duration::from_secs(2)).send();
    if ready().await.map_or(false, |r| r.status().is_success()) { return Ok(()); }
    if server.as_mut().map_or(true, |c| !matches!(c.try_wait(), Ok(None))) {
        let model = picker_model().ok_or_else(|| anyhow!("no server at {} and no .gguf in models/picker/", endpoint))?;
        let exe = if cfg!(windows) { "llama-server.exe" } else { "llama-server" };
        let exe_path = server_command.filter(|c| !c.trim().is_empty()).map(PathBuf::from)
            .or_else(|| app_roots().iter().map(|r| r.join("engine").join(exe)).find(|p| p.is_file())).unwrap_or_else(|| PathBuf::from(exe));
        let port = reqwest::Url::parse(&endpoint)?.port_or_known_default().unwrap_or(8081).to_string();
        fs::create_dir_all(DATA_DIR)?;
        let log = fs::File::create(Path::new(DATA_DIR).join("picker.log"))?;
        let child = Command::new(&exe_path).arg("-m").arg(&model).args(["--embeddings", "-t", "2", "--host", "127.0.0.1", "--port", &port])
            .stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log).spawn().with_context(|| format!("starting {}", exe_path.display()))?;
        *server = Some(child);
    }
    for _ in 0..150 {
        tokio::time::sleep(Duration::from_millis(200)).await;
        if ready().await.map_or(false, |r| r.status().is_success()) { return Ok(()); }
        if server.as_mut().map_or(false, |c| !matches!(c.try_wait(), Ok(None))) { break; }
    }
    Err(anyhow!("the picker server did not start (see {}/picker.log)", DATA_DIR))
}
/// Unit-length vectors, in the order of the texts.
async fn embed(client: &reqwest::Client, endpoint: &str, texts: &[String]) -> Result<Vec<Vec<f32>>> {
    let url = format!("{}/embeddings", endpoint.trim_end_matches('/'));
    let v: Value = client.post(url).json(&json!({ "input": texts, "model": "picker" })).timeout(Duration::from_secs(60)).send().await?.error_for_status()?.json().await?;
    let mut out = vec![Vec::new(); texts.len()];
    for item in v["data"].as_array().into_iter().flatten() {
        let e: Vec<f32> = item["embedding"].as_array().into_iter().flatten().filter_map(|x| x.as_f64()).map(|x| x as f32).collect();
        let norm = e.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
        if let Some(slot) = out.get_mut(item["index"].as_u64().unwrap_or(0) as usize) { *slot = e.into_iter().map(|x| x / norm).collect(); }
    }
    if out.iter().any(Vec::is_empty) { return Err(anyhow!("the picker server sent no embedding")); }
    Ok(out)
}
fn similarity(a: &[f32], b: &[f32]) -> f32 { a.iter().zip(b).map(|(x, y)| x * y).sum() }
/// The label whose vector is closest.
fn closest<'a>(query: &[f32], labelled: impl Iterator<Item = (&'a str, &'a Vec<f32>)>) -> Option<(&'a str, f32)> {
    labelled.map(|(name, v)| (name, similarity(query, v))).max_by(|a, b| a.1.total_cmp(&b.1))
}
struct Proposal { kind: String, score: f32, skill: Option<(String, f32)> }
async fn propose(client: &reqwest::Client, app: &mut App, text: &str) -> Result<Proposal> {
    let endpoint = app.config.picker_endpoint.clone();
    ensure_picker(client, &endpoint, app.home.0.server_command.clone(), &mut app.picker_server).await?;
    if app.heads.is_none() {
        let mut own = own_examples(&fs::read_to_string(Path::new(DATA_DIR).join(DECISIONS)).unwrap_or_default());
        let (mine, mine_risk) = (approved("route"), approved("risk"));
        // Retrain after every 20 new examples of your own, or when the model or the data changes.
        let mut hash = std::collections::hash_map::DefaultHasher::new(); std::hash::Hash::hash(&(&mine, &mine_risk), &mut hash);
        let key = format!("{:x}|{}|{}|{}|{}", std::hash::Hasher::finish(&hash), picker_model().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_else(|| endpoint.clone()), ROUTE_DATA.len(), RISK_DATA.len(), own.len() / 20);
        app.status = "Training the picker (first time only)".into();
        own.extend(read_extra(&mine, ROUTE_DATA, "text", &ROUTES).0);
        app.heads = Some(load_heads(client, &endpoint, key, own, read_extra(&mine_risk, RISK_DATA, "command", &RISKS).0, &Path::new(DATA_DIR).join("heads.json")).await?);
    }
    let active = app.active_skills();
    let skills: Vec<(String, String)> = skills(&app.config).into_iter().filter(|s| !active.contains(&s.name)).map(|s| { let about = format!("{}: {}", s.name, s.description); (s.name, about) }).collect();
    let missing: Vec<String> = skills.iter().map(|(_, about)| about.clone()).filter(|t| !app.vectors.contains_key(t)).collect();
    for batch in missing.chunks(16) {
        let found = embed(client, &endpoint, batch).await?;
        app.vectors.extend(batch.iter().cloned().zip(found));
    }
    let query = embed(client, &endpoint, &[kept(text)]).await?.remove(0);
    let (index, score) = app.heads.as_ref().map_or((0, 0.0), |h| h.route.predict(&query));
    let known = &app.vectors;
    let skill = closest(&query, skills.iter().filter_map(|(name, about)| known.get(about).map(|v| (name.as_str(), v)))).map(|(n, s)| (n.to_string(), s));
    Ok(Proposal { kind: ROUTES[index].to_string(), score, skill })
}
/// A warning for a command that looks destructive. It never says a command is safe.
async fn command_warning(client: &reqwest::Client, app: &App, command: &str) -> Option<String> {
    let heads = app.heads.as_ref()?;
    let v = embed(client, &app.config.picker_endpoint, &[kept(command)]).await.ok()?.pop()?;
    let deny = heads.risk.probs(&v)[2];
    (deny >= 0.5).then(|| format!("[picker warning: this command looks destructive or sensitive ({:.0}%). This is a hint, read it yourself.]", deny * 100.0))
}
/// What really happened in this turn, from the tool records, not from what the model says.
fn evidence(app: &App, skip: usize, wanted_action: bool) -> Option<String> {
    let runs: Vec<ToolRun> = app.store.tool_runs(&app.store.session_id).unwrap_or_default().into_iter().skip(skip).collect();
    let changes = runs.iter().filter(|t| (t.tool == "workspace_write" || t.tool == "workspace_edit") && t.status == "completed").count();
    let commands = runs.iter().filter(|t| t.tool == "powershell" && matches!(t.status.as_str(), "completed" | "failed")).count();
    let failed = runs.iter().filter(|t| !matches!(t.status.as_str(), "completed")).count();
    if changes + commands + failed > 0 { return Some(format!("[check: {} file change(s), {} command(s) run, {} call(s) not successful]", changes, commands, failed)); }
    wanted_action.then(|| "[check: no file was changed and no command was run in this turn]".to_string())
}
/// Tool groups the model asked for in these messages (a request to enable a group counts too).
fn used_groups(messages: &[ChatMessage]) -> Vec<&'static str> {
    let mut used = Vec::new();
    for call in messages.iter().filter_map(|m| m.tool_calls.as_ref().and_then(Value::as_array)).flatten() {
        let name = call["function"]["name"].as_str().unwrap_or("");
        used.extend(tool_group(name));
        if name != "enable_tools" { continue; }
        let args: Value = serde_json::from_str(call["function"]["arguments"].as_str().unwrap_or("")).unwrap_or_default();
        used.extend(args["groups"].as_array().into_iter().flatten().filter_map(Value::as_str).filter_map(|g| tool_group(g).or_else(|| GROUPS.iter().map(|x| x.0).find(|x| *x == g))));
    }
    used.sort_unstable(); used.dedup(); used
}
/// Records the tool requests you were asked about, from the stored runs after `skip`.
fn record_tools(app: &App, skip: usize, text: &str) {
    for t in app.store.tool_runs(&app.store.session_id).unwrap_or_default().into_iter().skip(skip) {
        if tool_group(&t.tool).is_none() || app.perm(&t.tool) != "ask" { continue; }
        let ran = t.approved == Some(true) || matches!(t.status.as_str(), "completed" | "failed");
        if !ran && t.status != "denied" { continue; }
        let detail = t.command.clone().or_else(|| app.messages.iter().rev().filter_map(|m| m.tool_calls.as_ref().and_then(Value::as_array)).flatten()
            .find(|c| c["id"].as_str() == t.call_id.as_deref()).and_then(|c| c["function"]["arguments"].as_str().map(str::to_string))).unwrap_or_default();
        record(app, "tool", json!({"tool": t.tool, "detail": kept(&detail), "text": kept(text), "approved": ran}));
    }
}
/// One message: the picker's proposal before it, and a record of what was really used after it.
async fn run_labelled(client: &reqwest::Client, terminal: &mut Term, app: &mut App, text: String) {
    let mut proposal = None;
    if picking(app) {
        app.status = "Asking the picker".into(); app.busy = true; app.busy_since = Instant::now(); let _ = draw(terminal, app);
        if app.picker_broken { } else { match propose(client, app, &text).await { Ok(p) => proposal = Some(p), Err(e) => { app.picker_broken = true; app.log(format!("[picker unavailable: {:#}. /pick on tries again]", e)) } } }
        app.busy = false;
    }
    // A confident guess makes those tools ready at once. Approvals stay as they are.
    if let Some(p) = proposal.as_ref().filter(|p| p.score >= ROUTE_SURE && p.kind != "none") {
        for group in kind_groups(&p.kind) { app.enabled.insert(group.to_string()); }
        app.log(format!("[picker: {} tools ready ({:.0}%)]", p.kind, p.score * 100.0));
    }
    let mut added = None;
    if let Some((name, score)) = proposal.as_ref().and_then(|p| p.skill.clone()).filter(|s| s.1 >= SKILL_MIN) {
        let ask = format!("Picker: skill '{}' looks relevant ({:.2}). Load it for this message? (N sends without it)", name, score);
        app.log(format!("[APPROVAL NEEDED] {}", ask)); app.approval = Some(ask); app.scroll = 0;
        let yes = wait_for_approval(terminal, app).unwrap_or(false); app.approval = None;
        record(app, "skill", json!({"text": kept(&text), "skill": name, "score": score, "accepted": yes}));
        if yes { app.once.push(name.clone()); added = Some(name); }
    }
    let (before, runs) = (app.messages.len(), app.store.tool_runs(&app.store.session_id).map_or(0, |r| r.len()));
    let message = text.clone();
    run_one(client, terminal, app, text).await;
    if let Some(name) = added { app.once.retain(|n| *n != name); }
    record_tools(app, runs, &message);
    let wanted = groups_for_text(&message).iter().any(|g| *g != "read") || proposal.as_ref().is_some_and(|p| p.score >= ROUTE_SURE && (p.kind == "write" || p.kind == "shell"));
    if let Some(line) = evidence(app, runs, wanted) { app.log(line); }
    record(app, "turn", json!({"text": kept(&message), "rules": groups_for_text(&message), "used": used_groups(app.messages.get(before..).unwrap_or_default()),
        "picker": proposal.as_ref().map(|p| kind_groups(&p.kind)), "picker_score": proposal.as_ref().map(|p| p.score), "status": app.status}));
}
/// Compares the keyword rules with the picker on the tools that were really used.
fn pick_report(log: &str) -> String {
    let (mut n, mut ok, mut extra, mut offered, mut accepted) = (0, [0usize; 2], [0usize; 2], 0, 0);
    for v in log.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        let list = |key: &str| -> Vec<String> { v[key].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect() };
        if v["kind"] == "skill" { offered += 1; accepted += v["accepted"].as_bool().unwrap_or(false) as usize; }
        if v["kind"] != "turn" || !v["picker"].is_array() { continue; }
        n += 1;
        let used = list("used");
        for (i, guess) in [list("rules"), list("picker")].iter().enumerate() {
            ok[i] += used.iter().all(|g| guess.contains(g)) as usize;
            extra[i] += guess.iter().filter(|g| !used.contains(*g)).count();
        }
    }
    format!("{} messages compared. All used tool groups foreseen: keyword rules {}, picker {}. Groups offered but unused: rules {}, picker {}. Skill suggestions accepted: {} of {}. (The model can mostly use only what the rules offered, so this favours the rules.)", n, ok[0], ok[1], extra[0], extra[1], accepted, offered)
}

#[cfg(test)]
mod picker_tests {
    use super::*;
    #[test]
    fn the_closest_label_wins_and_write_needs_read() {
        let (a, b) = (vec![1.0, 0.0], vec![0.0, 1.0]);
        let found = closest(&[0.2, 0.9], [("a", &a), ("b", &b)].into_iter()).unwrap();
        assert_eq!(found.0, "b");
        assert_eq!(kind_groups("write"), vec!["read", "write"]);
        assert!(kind_groups("none").is_empty());
    }
    #[test]
    fn used_groups_include_requested_ones() {
        let calls = json!([{"function":{"name":"workspace_write","arguments":"{}"}},{"function":{"name":"enable_tools","arguments":"{\"groups\":[\"shell\"]}"}}]);
        let mut m = ChatMessage::simple("assistant", ""); m.tool_calls = Some(calls);
        assert_eq!(used_groups(&[m]), vec!["shell", "write"]);
    }
    #[test]
    fn the_report_compares_rules_and_picker() {
        let log = concat!(
            r#"{"kind":"turn","rules":["read","write"],"picker":["read"],"used":["read"]}"#, "\n",
            r#"{"kind":"turn","rules":[],"picker":["read","shell"],"used":["shell"]}"#, "\n",
            r#"{"kind":"turn","rules":["read"],"picker":null,"used":[]}"#, "\n",
            r#"{"kind":"skill","accepted":true}"#, "\n", "not json\n");
        let r = pick_report(log);
        assert!(r.starts_with("2 messages compared."), "{r}");
        assert!(r.contains("keyword rules 1, picker 2.") && r.contains("rules 1, picker 1.") && r.contains("1 of 1."), "{r}");
    }
}
