// ───────────────────────────── process runner (tree-aware) ─────────────────────────────
trait Host {
    fn data(&mut self, stream: &'static str, bytes: &[u8]);
    /// Called repeatedly while the process runs; return true to request cancellation.
    fn tick(&mut self) -> Result<bool>;
}
struct RunOut { stdout: Vec<u8>, stderr: Vec<u8>, code: Option<i32>, ms: u128, status: &'static str, truncated: bool, leftover_killed: bool }
/// The first and last part of one output stream. Errors are usually at the end.
#[derive(Default)]
struct Capture { head: Vec<u8>, tail: std::collections::VecDeque<u8>, omitted: usize }
impl Capture {
    fn push(&mut self, bytes: &[u8]) {
        let n = bytes.len().min((MAX_TOOL_OUTPUT / 2).saturating_sub(self.head.len()));
        self.head.extend_from_slice(&bytes[..n]);
        self.tail.extend(&bytes[n..]);
        let extra = self.tail.len().saturating_sub(MAX_TOOL_OUTPUT / 2);
        self.tail.drain(..extra); self.omitted += extra;
    }
    fn finish(self) -> Vec<u8> {
        let mut out = self.head;
        if self.omitted > 0 { out.extend_from_slice(format!("\n...[{} bytes left out]...\n", self.omitted).as_bytes()); }
        out.extend(self.tail); out
    }
}
enum PipeEvent { Data(&'static str, Vec<u8>), Closed }
fn spawn_reader<R: Read + Send + 'static>(mut reader: R, stream: &'static str, tx: mpsc::Sender<PipeEvent>) {
    thread::spawn(move || { let mut buf = [0u8; 4096]; loop { match reader.read(&mut buf) { Ok(0) | Err(_) => break, Ok(n) => { if tx.send(PipeEvent::Data(stream, buf[..n].to_vec())).is_err() { return; } } } } let _ = tx.send(PipeEvent::Closed); });
}
/// Runs `cmd` inside its own process group (Unix) / Job Object (Windows, via command-group), so cancellation,
/// timeout and cleanup act on the whole tree, not only the direct child.
fn run_group(mut cmd: Command, timeout: Duration, host: &mut dyn Host) -> Result<RunOut> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child: GroupChild = cmd.group_spawn().context("Starting process")?;
    let so = child.inner().stdout.take().ok_or_else(|| anyhow!("Missing stdout pipe"))?;
    let se = child.inner().stderr.take().ok_or_else(|| anyhow!("Missing stderr pipe"))?;
    let (tx, rx) = mpsc::channel(); spawn_reader(so, "stdout", tx.clone()); spawn_reader(se, "stderr", tx);
    let start = Instant::now();
    let (mut stdout, mut stderr, mut shown, mut closed) = (Capture::default(), Capture::default(), 0usize, 0u8);
    let mut outcome = "completed"; let mut exit: Option<Option<i32>> = None; let mut exited_at = start; let mut leftover_killed = false;
    let absorb = |ev: PipeEvent, host: &mut dyn Host, stdout: &mut Capture, stderr: &mut Capture, shown: &mut usize, closed: &mut u8| match ev {
        PipeEvent::Closed => *closed += 1,
        PipeEvent::Data(s, b) => {
            if s == "stdout" { stdout.push(&b); } else { stderr.push(&b); }
            // The live view stops after a while; the capture goes on.
            let n = b.len().min(MAX_TOOL_OUTPUT.saturating_sub(*shown)); *shown += n;
            if n > 0 { host.data(s, &b[..n]); }
        }
    };
    loop {
        while let Ok(ev) = rx.try_recv() { absorb(ev, host, &mut stdout, &mut stderr, &mut shown, &mut closed); }
        if outcome == "completed" {
            if host.tick()? { outcome = "cancelled"; let _ = child.kill(); }
            else if start.elapsed() > timeout { outcome = "timed_out"; let _ = child.kill(); }
        }
        if exit.is_none() { if let Some(s) = child.try_wait()? { exit = Some(s.code()); exited_at = Instant::now(); } }
        if outcome != "completed" { let _ = child.wait(); break; }
        // Main process gone: allow 1 s for pipes to drain, then end (and clean up) even if descendants hold the pipes.
        if exit.is_some() && (closed >= 2 || exited_at.elapsed() > Duration::from_secs(1)) { if closed < 2 { leftover_killed = true; let _ = child.kill(); } break; }
        thread::sleep(Duration::from_millis(15));
    }
    thread::sleep(Duration::from_millis(30));
    while let Ok(ev) = rx.try_recv() { absorb(ev, host, &mut stdout, &mut stderr, &mut shown, &mut closed); }
    let truncated = stdout.omitted + stderr.omitted > 0;
    Ok(RunOut { stdout: stdout.finish(), stderr: stderr.finish(), code: exit.flatten(), ms: start.elapsed().as_millis(), status: outcome, truncated, leftover_killed })
}
/// UTF-8 output, and the failing program's own exit code instead of a plain 1.
#[cfg(windows)]
fn windows_script(command: &str) -> String {
    format!("[Console]::OutputEncoding = $OutputEncoding = [System.Text.UTF8Encoding]::new($false); $ProgressPreference = 'SilentlyContinue'\n{}\nif (-not $?) {{ if ($LASTEXITCODE) {{ exit $LASTEXITCODE }}; exit 1 }}", command)
}
fn powershell_command(command: &str) -> Result<Command> {
    #[cfg(windows)] { let mut c = Command::new("powershell.exe"); c.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &windows_script(command)]); Ok(c) }
    #[cfg(not(windows))] { let mut c = Command::new("sh"); c.args(["-c", command]); Ok(c) }
}

