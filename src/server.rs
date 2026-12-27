// ───────────────────────────── model server management ─────────────────────────────
fn maybe_start_managed_server(cfg: &Config) -> Result<Option<Child>> {
    let command = match &cfg.server_command { Some(c) if !c.trim().is_empty() => c, _ => return Ok(None) };
    let mut cmd = Command::new(command); if let Some(args) = &cfg.server_args { cmd.args(args); }
    if let Some(dir) = &cfg.server_working_dir { cmd.current_dir(dir); }
    fs::create_dir_all(DATA_DIR)?;
    let log = fs::File::create(Path::new(DATA_DIR).join("server.log"))?;
    cmd.stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log);
    Ok(Some(cmd.spawn().with_context(|| format!("Starting configured model server: {}", command))?))
}
async fn server_ready(client: &reqwest::Client, cfg: &Config) -> bool {
    client.get(format!("{}/models", cfg.endpoint.trim_end_matches('/'))).timeout(Duration::from_secs(5)).send().await.map(|r| r.status().is_success()).unwrap_or(false)
}
async fn wait_for_server(client: &reqwest::Client, cfg: &Config, child: &mut Option<Child>) -> Result<()> {
    let wait = Duration::from_secs(cfg.server_startup_wait_secs); let start = Instant::now();
    loop {
        if server_ready(client, cfg).await { return Ok(()); }
        if let Some(proc) = child.as_mut() { if let Some(status) = proc.try_wait()? { return Err(anyhow!("Managed model server exited during startup: {}", status)); } }
        if start.elapsed() >= wait { return Err(anyhow!("Model server did not become ready at {}/models within {} seconds", cfg.endpoint.trim_end_matches('/'), wait.as_secs())); }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
}
/// llama-server reports the context size in /props → default_generation_settings.n_ctx.
async fn detect_n_ctx(client: &reqwest::Client, cfg: &Config) -> Option<usize> {
    let base = cfg.endpoint.trim_end_matches('/'); let base = base.strip_suffix("/v1").unwrap_or(base);
    let r = client.get(format!("{}/props", base)).timeout(Duration::from_secs(5)).send().await.ok()?;
    if !r.status().is_success() { return None; }
    let v: Value = r.json().await.ok()?;
    v["default_generation_settings"]["n_ctx"].as_u64().map(|n| n as usize).filter(|n| *n > 0)
}

