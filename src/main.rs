// LocalPilot 0.5.0 — offline-first local agent TUI.
// One module split across files with include!:
//   config · store(SQLite) · context(budget/compaction) · tools(+dynamic exposure) · stream(SSE)
//   · proc(process-tree runner) · ui · turn loop · slash commands · main
use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use command_group::{CommandGroup, GroupChild};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent, MouseEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use futures_util::StreamExt;
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Terminal,
};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::{Component, Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

type Term = Terminal<CrosstermBackend<io::Stdout>>;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_INPUT_PARTS: usize = 30;
const READ_CHUNK: usize = 8_000;
const DATA_DIR: &str = "localpilot-data";
const MAX_TOOL_OUTPUT: usize = 64_000;
const MAX_LIVE_LINES: usize = 20_000;
const DEFAULT_TITLE: &str = "LocalPilot session";
const CHARS_PER_TOKEN_DEFAULT: f32 = 3.0; // conservative; calibrated from server usage when reported
const CTX_SAFETY_TOKENS: usize = 128;

// ───────────────────────────── config ─────────────────────────────
#[derive(Clone, Deserialize)]
#[serde(default)]
struct Config {
    /// llama-server repetition controls; sent to local endpoints only, when set.
    /// Tokens per answer part before pausing and continuing (0 = off), and how many parts at most.
    partial_tokens: u32,
    partial_parts: u32,
    /// "auto" | "on" | "off" (local servers; only templates with enable_thinking obey).
    thinking: String,
    repeat_penalty: Option<f32>,
    dry_multiplier: Option<f32>,
    skills_dir: String,
    /// Name of the environment variable holding the API key (never the key itself).
    api_key_env: Option<String>,
    profiles: BTreeMap<String, Profile>,
    endpoint: String,
    model: String,
    system_prompt: String,
    workspace: String,
    temperature: f32,
    max_tokens: u32,
    max_tool_rounds: usize,
    database: String,
    command_timeout_secs: u64,
    /// Embedding server used by /pick (started from models/picker/ when nothing answers).
    picker_endpoint: String,
    server_command: Option<String>,
    /// Model file in models/ for the bundled engine, and its idle sleep.
    server_model: Option<String>,
    server_sleep_idle_secs: Option<u64>,
    server_args: Option<Vec<String>>,
    server_working_dir: Option<String>,
    server_startup_wait_secs: u64,
    keep_server_alive_after_exit: bool,
    /// Model context window in tokens. If unset, read from llama-server `/props`, else 4096.
    context_tokens: Option<usize>,
    /// "dynamic" (expose tools by relevance) or "all".
    tool_exposure: String,
    export_dir: String,
    /// Abort if the model server sends nothing for this long (prompt processing counts as waiting).
    model_idle_timeout_secs: u64,
    /// Extra directories (besides the workspace) the file tools may use.
    extra_dirs: Vec<String>,
}
#[derive(Clone, Deserialize, Default)]
#[serde(default)]
struct Profile { endpoint: String, model: String, api_key_env: Option<String>, context_tokens: Option<usize>, max_tokens: Option<u32> }
fn is_local(endpoint: &str) -> bool { reqwest::Url::parse(endpoint).ok().and_then(|u| u.host_str().map(|h| matches!(h, "127.0.0.1" | "localhost" | "[::1]"))).unwrap_or(false) }
impl Default for Config {
    fn default() -> Self {
        Self {
            endpoint: "http://127.0.0.1:8080/v1".into(),
            model: "local-model".into(),
            system_prompt: "You are LocalPilot, a careful local coding and research agent. Use tools only when useful. Work only inside the configured workspace when using file tools. PowerShell commands require explicit user approval. Never claim a tool succeeded unless its result confirms success. Prefer concise answers and small, reversible changes. When running commands, explain their purpose and inspect their actual output and exit code.".into(),
            workspace: "workspace".into(),
            temperature: 0.2,
            max_tokens: 2048,
            max_tool_rounds: 8,
            database: "localpilot-data/localpilot.sqlite3".into(),
            command_timeout_secs: 120,
            server_command: None,
            picker_endpoint: "http://127.0.0.1:8081/v1".into(),
            server_model: None,
            server_sleep_idle_secs: None,
            server_args: None,
            server_working_dir: None,
            server_startup_wait_secs: 20,
            keep_server_alive_after_exit: true,
            context_tokens: None,
            tool_exposure: "dynamic".into(),
            export_dir: "localpilot-data/exports".into(),
            model_idle_timeout_secs: 300,
            extra_dirs: Vec::new(),
            partial_tokens: 1500,
            partial_parts: 4,
            thinking: "auto".into(),
            repeat_penalty: None,
            dry_multiplier: None,
            skills_dir: "skills".into(),
            api_key_env: None,
            profiles: BTreeMap::new(),
        }
    }
}
/// Returns the config and an optional warning (a broken file must not be silently ignored).
fn load_config(path: &str) -> (Config, Option<String>) {
    match fs::read_to_string(path) {
        Ok(raw) => match toml::from_str::<Config>(&raw) {
            Ok(c) => (c, None),
            Err(e) => (Config::default(), Some(format!("{} is invalid, using defaults: {}", path, e))),
        },
        Err(_) => (Config::default(), Some(format!("{} not found, using defaults", path))),
    }
}

// ───────────────────────────── messages ─────────────────────────────
#[derive(Clone, Debug, PartialEq)]
struct ChatMessage { role: String, content: Option<String>, tool_calls: Option<Value>, tool_call_id: Option<String> }
impl ChatMessage {
    fn simple(role: &str, content: impl Into<String>) -> Self { Self { role: role.into(), content: Some(content.into()), tool_calls: None, tool_call_id: None } }
    fn tool(id: String, content: String) -> Self { Self { role: "tool".into(), content: Some(content), tool_calls: None, tool_call_id: Some(id) } }
    fn to_value(&self) -> Value {
        let mut v = json!({"role": self.role});
        if let Some(c) = &self.content { v["content"] = json!(c); }
        if let Some(t) = &self.tool_calls { v["tool_calls"] = t.clone(); }
        if let Some(id) = &self.tool_call_id { v["tool_call_id"] = json!(id); }
        v
    }
    fn from_value(v: &Value) -> Self {
        Self { role: v["role"].as_str().unwrap_or("user").into(), content: v["content"].as_str().map(str::to_owned), tool_calls: v.get("tool_calls").filter(|t| !t.is_null()).cloned(), tool_call_id: v["tool_call_id"].as_str().map(str::to_owned) }
    }
    fn chars(&self) -> usize { self.content.as_ref().map_or(0, |c| c.len()) + self.tool_calls.as_ref().map_or(0, |t| t.to_string().len()) + 24 }
    fn call_ids(&self) -> Vec<String> {
        self.tool_calls.as_ref().and_then(|t| t.as_array()).map(|a| a.iter().filter_map(|c| c["id"].as_str().map(str::to_owned)).collect()).unwrap_or_default()
    }
}

include!("gatekeeper.rs");
include!("store.rs");
include!("context.rs");
include!("tools.rs");
include!("model.rs");
include!("proc.rs");
include!("guard.rs");
include!("extras.rs");
include!("engine.rs");
include!("plan.rs");
include!("bench_ifeval.rs");
include!("bench_official.rs");
include!("bench.rs");
include!("picker.rs");
include!("ui.rs");
include!("turn.rs");
include!("heads.rs");
include!("commands.rs");
include!("server.rs");

#[tokio::main]
async fn main() -> Result<()> {
    let (config, cfg_warn) = load_config("localpilot.toml");
    let client = reqwest::Client::builder().connect_timeout(Duration::from_secs(10)).build()?;
    if std::env::args().any(|a| a == "--selftest") { return selftest(&client, &config).await; }
    if std::env::args().any(|a| a == "--train") { return train_files(&client, &config).await; }
    let store = Store::open(&config.database)?;
    store.init_extras()?;
    let mut managed_server: Option<Child> = None;
    let cpu = store.setting("cpu").filter(|m| !m.is_empty());
    let launch = launch_config(&config, cpu.as_deref())?;
    if !server_ready(&client, &config).await && launch.server_command.as_ref().map_or(false, |s| !s.trim().is_empty()) {
        eprintln!("Starting the model server (up to {} s)…", launch.server_startup_wait_secs);
        managed_server = maybe_start_managed_server(&launch)?;
        if let Err(e) = wait_for_server(&client, &launch, &mut managed_server).await { if let Some(mut p) = managed_server.take() { let _ = p.kill(); } return Err(e.context(format!("see {}/server.log", DATA_DIR))); }
    }
    let mut notes: Vec<String> = Vec::new();
    if let Some(w) = cfg_warn { notes.push(format!("[config] {}", w)); }
    notes.extend(store.notes.iter().cloned());
    let n_ctx = match config.context_tokens { Some(n) => n, None => match detect_n_ctx(&client, &config).await { Some(n) => { notes.push(format!("[context window {} tokens, read from server /props]", n)); n } None => { notes.push("[context window unknown (server /props unavailable); assuming 4096 — set context_tokens in localpilot.toml]".into()); 4096 } } };
    if prompt_budget_tokens(n_ctx, config.max_tokens) < 1024 { notes.push(format!("[warning: only ~{} tokens of the {}-token window remain for the prompt; lower max_tokens or raise the server context]", prompt_budget_tokens(n_ctx, config.max_tokens), n_ctx)); }
    enable_raw_mode()?; let mut stdout = io::stdout(); execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;
    let mut app = App::new(config.clone(), store, n_ctx, notes)?;
    app.load_cal(&client).await;
    let result = async {
        loop {
            draw(&mut terminal, &mut app)?;
            if event::poll(Duration::from_millis(100))? {
                let event = event::read()?;
                if let Event::Mouse(m) = &event { mouse_scroll(&mut app, m); }
                if let Event::Key(key) = event {
                    if key.kind != KeyEventKind::Press { continue; }
                    if is_ctrl_c(&key) { app.quit = true; }
                    else if key.code == KeyCode::Enter && !key.modifiers.contains(KeyModifiers::ALT) {
                        // More key presses already queued means this Enter is part of a paste.
                        if let Some(next) = next_press()? { edit_key(&mut app, &key); if is_ctrl_c(&next) { app.quit = true; } else { edit_key(&mut app, &next); } continue; }
                        let text = app.input.trim().to_string(); app.input.clear(); app.cursor = 0; app.hist_pos = None; if text.is_empty() { continue; }
                        app.history.push(text.clone());
                        let mut text = text;
                        if let Some(rest) = text.strip_prefix("/use ") {
                            let Some((names, msg)) = rest.trim().split_once(' ') else { app.log("[error] Usage: /use <name,name> <message>"); continue };
                            let names: Vec<String> = names.split(',').map(str::to_string).collect();
                            if let Some(bad) = names.iter().find(|n| skill_body(&app.config, n).is_err()) { app.log(format!("[error] No skill '{}'", bad)); continue; }
                            app.once = names; text = msg.trim().to_string();
                        }
                        if let Some(rest) = text.strip_prefix("/paste ") {
                            let (file, instruction) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
                            let done = match fs::read_to_string(workspace_root(&app.config)?.join(file.trim_matches('"'))) {
                                Ok(body) => run_parts(&client, &mut terminal, &mut app, instruction, &body).await,
                                Err(e) => Err(anyhow!("Cannot read {}: {}", file, e)),
                            };
                            if let Err(e) = done { app.log(format!("[error] {:#}", e)); }
                            app.once.clear(); continue;
                        }
                        if text == "/bench" { if let Err(e) = run_bench(&client, &mut terminal, &mut app).await { app.log(format!("[error] {:#}", e)); } continue; }
                        if text == "/compact" { if let Err(e) = compact(&client, &mut terminal, &mut app).await { app.log(format!("[error] {:#}", e)); } continue; }
                        if text == "/continue" {
                            match continue_prompt(&app.messages) { Some(p) => run_one(&client, &mut terminal, &mut app, p).await, None => app.log("[nothing to continue]") }
                            continue;
                        }
                        let (word, rest) = text.split_once(' ').map_or((text.as_str(), ""), |(a, b)| (a, b.trim()));
                        if word == "/cpu" { if let Err(e) = set_cpu(&client, &mut terminal, &mut app, &mut managed_server, rest).await { app.log(format!("[error] {:#}", e)); } app.load_cal(&client).await; continue; }
                        if word == "/split" { let v = if rest == "off" { "off" } else { "on" }; let _ = app.store.set_setting("split", v); app.log(format!("[list splitting {}]", v)); continue; }
                        if word == "/calibrate" { if let Err(e) = calibrate_bench(&client, &mut terminal, &mut app, rest).await { app.log(format!("[error] {:#}", e)); } continue; }
                        if word == "/model" && !rest.is_empty() { if let Err(e) = handle_command(&mut app, &mut terminal, &mut managed_server, &text) { app.log(format!("[error] {:#}", e)); } app.load_cal(&client).await; continue; }
                        if text.starts_with('/') { if let Err(e) = handle_command(&mut app, &mut terminal, &mut managed_server, &text) { app.log(format!("[error] {:#}", e)); } continue; }
                        if app.store.setting("split").as_deref() != Some("off") && split_tasks(&text, 1).is_some() {
                            let k = task_limit(&client, &app).await;
                            if let Some(parts) = split_tasks(&text, k) {
                                if let Err(e) = run_planned(&client, &mut terminal, &mut app, parts, k).await { app.log(format!("[{}]", e)); }
                                app.once.clear(); continue;
                            }
                        }
                        let limit = app.chunk_chars();
                        if text.len() > limit {
                            if let Err(e) = run_parts(&client, &mut terminal, &mut app, "", &text).await { app.log(format!("[error] {:#}", e)); }
                        } else {
                            if app.auto_compact() && app.needs_compact(text.len()) { if let Err(e) = compact(&client, &mut terminal, &mut app).await { app.log(format!("[error] {:#}", e)); } }
                            run_labelled(&client, &mut terminal, &mut app, text).await; }
                        app.once.clear();
                    } else { edit_key(&mut app, &key); }
                }
            }
            if app.quit { break; }
        }
        Ok::<(), anyhow::Error>(())
    }.await;
    disable_raw_mode().ok(); execute!(terminal.backend_mut(), DisableMouseCapture, LeaveAlternateScreen).ok(); terminal.show_cursor().ok();
    if let Some(mut proc) = app.picker_server.take() { let _ = proc.kill(); let _ = proc.wait(); }
    if let Some(mut proc) = managed_server.take() { if !config.keep_server_alive_after_exit { let _ = proc.kill(); let _ = proc.wait(); } }
    result
}

include!("tests.rs");
include!("tests08.rs");
include!("tests09.rs");
include!("tests10.rs");
include!("tests11.rs");
#[cfg(all(test, windows))]
mod windows_shell_tests {
    use super::*;
    #[test]
    fn exit_codes_and_utf8_survive_powershell() {
        let run = |script: &str| { let mut c = powershell_command(script).unwrap(); let o = c.output().unwrap(); (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned()) };
        assert_eq!(run("cmd /c exit 3").0, Some(3));
        let (code, out) = run("Write-Output 'سلام'");
        assert_eq!(code, Some(0)); assert!(out.contains("سلام"), "{out}");
    }
}
