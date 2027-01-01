// ───────────────────────────── managed engine: engine/ and models/ next to the app ─────────────────────────────
fn app_roots() -> Vec<PathBuf> {
    let mut v = vec![std::env::current_dir().unwrap_or_default()];
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) { if !v.contains(&d) { v.push(d); } }
    v
}
fn find_in(roots: &[PathBuf], wanted: Option<&str>) -> Result<Option<(PathBuf, PathBuf)>> {
    let exe = if cfg!(windows) { "llama-server.exe" } else { "llama-server" };
    let Some(root) = roots.iter().find(|r| r.join("engine").join(exe).is_file()) else { return Ok(None) };
    let models = root.join("models");
    if let Some(name) = wanted {
        let p = models.join(name);
        return if p.is_file() { Ok(Some((root.join("engine").join(exe), p))) } else { Err(anyhow!("server_model '{}' not found in {}", name, models.display())) };
    }
    let found: Vec<PathBuf> = fs::read_dir(&models).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x.eq_ignore_ascii_case("gguf"))).collect();
    match found.as_slice() {
        [one] => Ok(Some((root.join("engine").join(exe), one.clone()))),
        // No chat model yet: a server may already be running, so this is not an error.
        [] => Ok(None),
        _ => Err(anyhow!("Several models in {}; set server_model = \"file.gguf\" in localpilot.toml", models.display())),
    }
}
/// (threads, batch threads, priority, poll) for a CPU mode, assuming two logical processors per core.
fn cpu_args(mode: &str, logical: usize) -> Option<Vec<String>> {
    let cores = (logical / 2).max(1);
    let (t, tb, prio, poll) = match mode { "quiet" => ((cores / 2).max(1), (cores / 2).max(1), -1, 0), "balanced" => (cores, cores, 0, 50), "full" => (cores, logical.max(1), 1, 50), _ => return None };
    Some(["-t".to_string(), t.to_string(), "-tb".into(), tb.to_string(), "--prio".into(), prio.to_string(), "--poll".into(), poll.to_string()].to_vec())
}
fn with_cpu(args: &[String], mode: &str, logical: usize) -> Vec<String> {
    let Some(extra) = cpu_args(mode, logical) else { return args.to_vec() };
    let ours = ["-t", "--threads", "-tb", "--threads-batch", "--prio", "--poll"];
    let mut out = Vec::new(); let mut skip = false;
    for a in args { if skip { skip = false; continue; } if ours.contains(&a.as_str()) { skip = true; continue; } out.push(a.clone()); }
    out.extend(extra); out
}
/// The configuration used to launch the server: your server_command, or the bundled engine if there is one.
fn launch_config(config: &Config, cpu: Option<&str>) -> Result<Config> {
    let mut c = config.clone();
    if c.server_command.as_ref().map_or(true, |s| s.trim().is_empty()) {
        if !is_local(&c.endpoint) { return Ok(c); }
        let Some((exe, model)) = find_in(&app_roots(), c.server_model.as_deref())? else { return Ok(c) };
        let port = reqwest::Url::parse(&c.endpoint)?.port_or_known_default().unwrap_or(8080);
        let mut args: Vec<String> = vec!["-m".into(), model.display().to_string(), "-c".into(), c.context_tokens.unwrap_or(4096).to_string(), "-np".into(), "1".into(), "--host".into(), "127.0.0.1".into(), "--port".into(), port.to_string()];
        if let Some(s) = c.server_sleep_idle_secs { args.push("--sleep-idle-seconds".into()); args.push(s.to_string()); }
        c.server_command = Some(exe.display().to_string()); c.server_args = Some(args);
        // Loading several GB from a slow disk takes longer than the default wait.
        c.server_startup_wait_secs = c.server_startup_wait_secs.max(300);
    }
    if let Some(mode) = cpu { let logical = std::thread::available_parallelism().map_or(4, |n| n.get()); c.server_args = Some(with_cpu(c.server_args.as_deref().unwrap_or(&[]), mode, logical)); }
    Ok(c)
}
async fn set_cpu(client: &reqwest::Client, terminal: &mut Term, app: &mut App, server: &mut Option<Child>, arg: &str) -> Result<()> {
    if arg.is_empty() { let m = app.store.setting("cpu").filter(|m| !m.is_empty()).unwrap_or_else(|| "not set".into()); app.log(format!("[CPU mode: {} — /cpu quiet|balanced|full|default]", m)); return Ok(()); }
    if !["quiet", "balanced", "full", "default"].contains(&arg) { return Err(anyhow!("Usage: /cpu <quiet|balanced|full|default>")); }
    app.store.set_setting("cpu", if arg == "default" { "" } else { arg })?;
    let home = app.home.0.clone();
    let launch = launch_config(&home, (arg != "default").then_some(arg))?;
    if launch.server_command.as_ref().map_or(true, |s| s.trim().is_empty()) { app.log("[saved; it applies when LocalPilot starts the server (engine/ folder or server_command)]"); return Ok(()); }
    if server.is_none() && server_ready(client, &launch).await { app.log("[saved; this server was not started by this LocalPilot. /shutdown it, then /cpu again]"); return Ok(()); }
    if !confirm(app, terminal, format!("(Re)start the model server in {} mode? Loading can take minutes.", arg))? { return Ok(()); }
    if let Some(mut p) = server.take() { p.kill()?; let _ = p.wait(); }
    app.status = "Starting model server…".into(); app.busy = true; app.busy_since = Instant::now(); draw(terminal, app)?;
    *server = maybe_start_managed_server(&launch)?;
    let ready = wait_for_server(client, &launch, server).await;
    app.busy = false; app.status = "Ready".into();
    if let Err(e) = ready { if let Some(mut p) = server.take() { let _ = p.kill(); } return Err(anyhow!("{} (see {}/server.log)", e, DATA_DIR)); }
    app.log(format!("[server running in {} mode]", arg));
    Ok(())
}

// ───────────────────────────── long output: keep the start and the end ─────────────────────────────
static TOOL_LIMIT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(MAX_TOOL_OUTPUT);
fn trim_ends(s: &str, max: usize) -> String {
    if s.len() <= max { return s.to_string(); }
    let first = head(s, max * 6 / 10);
    let mut from = s.len() - max * 4 / 10; while !s.is_char_boundary(from) { from += 1; }
    format!("{}\n...[{} bytes left out of the middle]...\n{}", first, from - first.len(), &s[from..])
}

// ───────────────────────────── calibration ─────────────────────────────
#[derive(Clone, Default)]
struct Cal { input: usize, output: usize }
/// Model file name, size and context window, as the server reports them.
async fn fingerprint(client: &reqwest::Client, cfg: &Config) -> Option<String> {
    let base = cfg.endpoint.trim_end_matches('/');
    let root = base.strip_suffix("/v1").unwrap_or(base);
    let get = |url: String| async move { client.get(url).timeout(Duration::from_secs(5)).send().await.ok()?.json::<Value>().await.ok() };
    let props = get(format!("{}/props", root)).await?;
    let name = props["model_path"].as_str()?.rsplit(|c| c == '/' || c == '\\').next()?.to_string();
    let size = get(format!("{}/models", base)).await.and_then(|v| v["data"][0]["meta"]["size"].as_u64()).unwrap_or(0);
    Some(format!("{}|{}|{}", name, size, props["default_generation_settings"]["n_ctx"].as_u64().unwrap_or(0)))
}
impl App {
    async fn load_cal(&mut self, client: &reqwest::Client) {
        self.cal = Cal::default();
        if !is_local(&self.config.endpoint) { return; }
        let Some(fp) = fingerprint(client, &self.config).await else { return };
        let saved = self.store.setting(&format!("cal.{}", fp)).unwrap_or_default();
        let mut it = saved.split(',').map(|v| v.parse().unwrap_or(0));
        self.cal = Cal { input: it.next().unwrap_or(0), output: it.next().unwrap_or(0) };
        self.apply_cal();
    }
    fn apply_cal(&mut self) {
        let limit = if self.cal.input > 0 { (self.cal.input as f32 * self.cpt) as usize } else { self.chunk_chars() };
        TOOL_LIMIT.store(limit.clamp(2_000, MAX_TOOL_OUTPUT), std::sync::atomic::Ordering::Relaxed);
    }
}
/// Filler text of about `chars` with three codes hidden at 10%, 50% and 90%.
fn input_probe(chars: usize, seed: usize) -> (String, [String; 3]) {
    let codes = [format!("KIV-{}", 1000 + seed * 37 % 9000), format!("MOR-{}", 1000 + seed * 91 % 9000), format!("TEL-{}", 1000 + seed * 53 % 9000)];
    let names = ["blue", "green", "red"];
    let (mut s, mut i, mut next) = (String::new(), 0usize, 0usize);
    while s.len() < chars || next < 3 {
        if next < 3 && s.len() >= chars * [10, 50, 90][next] / 100 { s.push_str(&format!("The {} code is {}.\n", names[next], codes[next])); next += 1; continue; }
        i += 1; s.push_str(&format!("Log {}: sector {} was checked and nothing unusual was found.\n", i, i * 7 % 97));
    }
    (format!("{}\nList the three codes mentioned in the text above and nothing else.", s), codes)
}
fn counted_to(text: &str, k: usize) -> bool {
    let got: Vec<&str> = text.split(|c: char| !c.is_ascii_digit()).filter(|w| !w.is_empty()).collect();
    got.len() >= k && got[got.len() - k..].iter().enumerate().all(|(i, w)| w.parse() == Ok(i + 1))
}
async fn calibrate(client: &reqwest::Client, terminal: &mut Term, app: &mut App, arg: &str) -> Result<()> {
    if !is_local(&app.config.endpoint) { return Err(anyhow!("Calibration is for local servers only")); }
    let runs = match arg { "" => 1, "full" => 3, _ => return Err(anyhow!("Usage: /calibrate [full]")) };
    let fp = fingerprint(client, &app.config).await.ok_or_else(|| anyhow!("The server did not report its model (/props)"))?;
    if !confirm(app, terminal, format!("Calibrate {} ({} run(s) per size)? This can take a long time on a slow CPU; Ctrl-C stops it.", fp.split('|').next().unwrap_or(""), runs))? { return Ok(()); }
    let temperature = app.config.temperature; app.config.temperature = 0.0; app.busy = true; app.busy_since = Instant::now();
    let result = probe(client, terminal, app, runs).await;
    app.config.temperature = temperature; app.busy = false; app.live.clear(); app.status = "Ready".into();
    let Some((input, output)) = result? else { app.log("[calibration stopped; nothing saved]"); return Ok(()) };
    app.store.set_setting(&format!("cal.{}", fp), &format!("{},{}", input, output))?;
    app.cal = Cal { input, output }; app.apply_cal();
    app.log(format!("[calibrated: input {} · output {} tokens · partial answers now {} (0 = no size passed)]", input, output, app.partial()));
    Ok(())
}
/// Largest input and output sizes that pass every run; None if cancelled.
async fn probe(client: &reqwest::Client, terminal: &mut Term, app: &mut App, runs: usize) -> Result<Option<(usize, usize)>> {
    let (mut input, mut output) = (0, 0);
    let window = app.n_ctx;
    for size in [500usize, 1000, 2000, 3000, 4000, 6000, 8000, 12000, 16000].into_iter().filter(|s| s + 600 <= window) {
        let mut ok = true;
        for run in 0..runs {
            let (text, codes) = input_probe((size as f32 * app.cpt) as usize, size + run);
            app.status = format!("Calibrating input ~{} tokens ({}/{})", size, run + 1, runs);
            let r = call_model_stream(client, terminal, app, &[ChatMessage::simple("user", text)], &[], 500, "").await?;
            if r.cancelled { return Ok(None); }
            ok = codes.iter().all(|c| r.content.contains(c.as_str()));
            if !ok { break; }
        }
        app.log(format!("  input ~{:<6} {}", size, if ok { "pass" } else { "fail" }));
        if !ok { break; }
        input = size;
    }
    for k in [100usize, 200, 400, 800, 1200] {
        let (mut ok, mut tokens) = (true, 0);
        for run in 0..runs {
            app.status = format!("Calibrating output: count to {} ({}/{})", k, run + 1, runs);
            let ask = format!("Write the integers from 1 to {}, one per line. Digits only, no other text.", k);
            let r = call_model_stream(client, terminal, app, &[ChatMessage::simple("user", ask)], &[], (k * 5 + 500) as u32, "").await?;
            if r.cancelled { return Ok(None); }
            ok = !r.looped && counted_to(&r.content, k);
            tokens = r.usage_output.map_or(k * 3, |v| v as usize);
            if !ok { break; }
        }
        app.log(format!("  count to {:<5} {}", k, if ok { "pass" } else { "fail" }));
        if !ok { break; }
        output = tokens;
    }
    Ok(Some((input, output)))
}
