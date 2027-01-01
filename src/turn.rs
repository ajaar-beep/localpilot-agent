// ───────────────────────────── gatekeeper boundaries ─────────────────────────────
fn clean_tool_bytes(bytes: &[u8]) -> String {
    if looks_binary(bytes) {
        "[binary output omitted; content was not sent to the model]".into()
    } else {
        strip(&String::from_utf8_lossy(bytes))
    }
}
fn clean_tool_text(text: &str) -> String {
    if looks_binary(text.as_bytes()) {
        "[binary output omitted; content was not sent to the model]".into()
    } else {
        strip(text)
    }
}
fn redact_json_value(value: &Value) -> Value {
    match value {
        Value::Object(object) => {
            let mut clean = serde_json::Map::new();
            for (key, item) in object {
                let value = if let Some(text) = item.as_str() {
                    let redacted = redact(&format!("{key}={text}"));
                    redacted.split_once('=').map(|(_, value)| Value::String(value.to_string()))
                        .unwrap_or_else(|| Value::String(redact(text)))
                } else if item.is_number() || item.is_boolean() || item.is_null() {
                    let redacted = redact(&format!("{key}={item}"));
                    if redacted.ends_with("=[redacted]") { Value::String("[redacted]".into()) } else { item.clone() }
                } else {
                    redact_json_value(item)
                };
                clean.insert(key.clone(), value);
            }
            Value::Object(clean)
        }
        Value::Array(items) => Value::Array(items.iter().map(redact_json_value).collect()),
        Value::String(text) => Value::String(redact(text)),
        _ => value.clone(),
    }
}
fn outgoing_message(message: &ChatMessage, redact_secrets: bool) -> Value {
    let mut value = message.to_value();
    if !redact_secrets { return value; }
    if let Some(content) = value.get("content").and_then(Value::as_str).map(str::to_owned) {
        value["content"] = json!(redact(&content));
    }
    if let Some(calls) = value.get_mut("tool_calls").and_then(Value::as_array_mut) {
        for call in calls {
            if let Some(arguments) = call.pointer("/function/arguments").and_then(Value::as_str).map(str::to_owned) {
                let safe = serde_json::from_str::<Value>(&arguments)
                    .map(|parsed| serde_json::to_string(&redact_json_value(&parsed)).unwrap_or_else(|_| "{}".into()))
                    .unwrap_or_else(|_| "{}".into());
                call["function"]["arguments"] = json!(safe);
            }
        }
    }
    value
}
fn tool_schema(name: &str) -> Option<Value> {
    match name {
        "workspace_list" | "workspace_read" | "workspace_write" | "workspace_edit" | "workspace_search"
        | "powershell" | "enable_tools" => Some(tool_def(name)["function"]["parameters"].clone()),
        "recall" => Some(recall_def()["function"]["parameters"].clone()),
        "skill_load" => Some(json!({"type":"object","properties":{"name":{"type":"string"}},"required":["name"]})),
        _ => None,
    }
}

// ───────────────────────────── model call (streaming) ─────────────────────────────
async fn call_model_stream(client: &reqwest::Client, terminal: &mut Term, app: &mut App, msgs: &[ChatMessage], tools: &[Value], limit: u32, prefix: &str) -> Result<ModelReply> {
    let cfg = app.config.clone();
    let idle = Duration::from_secs(cfg.model_idle_timeout_secs.max(5));
    let url = format!("{}/chat/completions", cfg.endpoint.trim_end_matches('/'));
    let mut body = json!({"model":cfg.model,"messages":msgs.iter().map(|m| outgoing_message(m, !is_local(&cfg.endpoint))).collect::<Vec<_>>(),"stream":true,"stream_options":{"include_usage":true},"temperature":cfg.temperature,"max_tokens":limit});
    if is_local(&cfg.endpoint) {
        match app.thinking().as_str() { "off" => body["chat_template_kwargs"] = json!({"enable_thinking": false}), "on" => body["chat_template_kwargs"] = json!({"enable_thinking": true}), _ => {} }
        if let Some(v) = cfg.repeat_penalty { body["repeat_penalty"] = json!(v); }
        if let Some(v) = cfg.dry_multiplier { body["dry_multiplier"] = json!(v); }
    }
    if !tools.is_empty() { body["tools"] = json!(tools); body["tool_choice"] = json!("auto"); }
    let mut reply = ModelReply { looped: false, usage_output: None, tps: None, content: String::new(), calls: vec![], usage_prompt: None, finish: None, cancelled: false };
    let mut req = client.post(url).json(&body);
    if let Some(key) = cfg.api_key_env.as_ref().and_then(|k| std::env::var(k).ok()) { req = req.bearer_auth(key); }
    let resp = match with_ui(req.send(), terminal, app, idle).await? { None => { reply.cancelled = true; return Ok(reply); } Some(r) => r.context("Could not reach local model server")? };
    let status = resp.status();
    if !status.is_success() { let t = resp.text().await.unwrap_or_default(); return Err(anyhow!("Model server returned {}: {}", status, t)); }
    let is_sse = resp.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).map(|v| v.contains("event-stream")).unwrap_or(false);
    if !is_sse { // server ignored stream=true: parse a classic JSON response
        let text = match with_ui(resp.text(), terminal, app, idle).await? { None => { reply.cancelled = true; return Ok(reply); } Some(t) => t? };
        let v: Value = serde_json::from_str(&text).context("Invalid API response JSON")?;
        let m = v["choices"][0]["message"].as_object().ok_or_else(|| anyhow!("Missing assistant message in response"))?;
        reply.content = m.get("content").and_then(|c| c.as_str()).unwrap_or("").to_string();
        reply.calls = m.get("tool_calls").and_then(|t| t.as_array()).cloned().unwrap_or_default();
        reply.usage_prompt = v["usage"]["prompt_tokens"].as_u64();
        reply.usage_output = v["usage"]["completion_tokens"].as_u64();
        return Ok(reply);
    }
    let mut stream = resp.bytes_stream(); let mut acc = StreamAcc::default(); let mut buf: Vec<u8> = Vec::new(); let mut done = false; let mut checked = 0usize;
    while !done {
        let item = match with_ui(stream.next(), terminal, app, idle).await? { None => { reply.cancelled = true; break; } Some(i) => i };
        let Some(chunk) = item else { break };
        buf.extend_from_slice(&chunk.context("Model stream interrupted")?);
        for line in split_lines(&mut buf) {
            match acc.feed(&line)? { Feed::Done => { done = true; } Feed::Text => { app.live = format!("{}{}", prefix, acc.content); app.status = format!("Model is writing… ({} chars)", acc.content.chars().count()); } Feed::Thought => { app.status = format!("Model reasoning… ({} chars)", acc.reasoning_chars); } Feed::Skip => {} }
        }
        let size = acc.content.len() + acc.thought.len();
        if size >= checked + 200 { checked = size; if is_looping(&acc.content) || is_looping(&acc.thought) { reply.looped = true; break; } }
        if !acc.calls.is_empty() && acc.content.is_empty() { app.status = "Model is composing a tool call…".into(); }
    }
    if !buf.is_empty() { let _ = acc.feed(String::from_utf8_lossy(&buf).trim()); }
    reply.calls = if reply.looped { Vec::new() } else { acc.tool_calls(app.messages.len()) };
    reply.usage_output = acc.usage_output; reply.tps = acc.tps;
    reply.content = acc.content; reply.usage_prompt = acc.usage_prompt; reply.finish = acc.finish;
    Ok(reply)
}

/// One answer, fetched in parts of `/partial` tokens so long output is checkpointed and loops are caught early.
async fn call_partial(client: &reqwest::Client, terminal: &mut Term, app: &mut App, msgs: &[ChatMessage], tools: &[Value]) -> Result<ModelReply> {
    let part = app.partial();
    let limit = if part == 0 { app.config.max_tokens } else { part.min(app.config.max_tokens) };
    let mut reply = call_model_stream(client, terminal, app, msgs, tools, limit, "").await?;
    if part == 0 { return Ok(reply); }
    let local = is_local(&app.config.endpoint);
    let mut prefill = local;
    for n in 2..=app.config.partial_parts {
        if reply.cancelled || reply.looped || !reply.calls.is_empty() || reply.finish.as_deref() != Some("length") || reply.content.trim().is_empty() { break; }
        if est_tokens(total_chars(msgs) + reply.content.len(), app.cpt) + limit as usize >= app.n_ctx { break; }
        app.log(format!("[checkpoint: part {} reached {} tokens; continuing]", n - 1, limit));
        let so_far = reply.content.clone();
        let ask = |prefill: bool| {
            let mut m = msgs.to_vec(); m.push(ChatMessage::simple("assistant", so_far.clone()));
            if !prefill { m.push(ChatMessage::simple("user", format!("Your answer was cut off. Continue from exactly after these last characters, without repeating or commenting:\n«{}»", last_chars(&so_far, 200)))); }
            m
        };
        let mut next = call_model_stream(client, terminal, app, &ask(prefill), tools, limit, if prefill { &so_far } else { "" }).await;
        if next.is_err() && prefill { prefill = false; next = call_model_stream(client, terminal, app, &ask(false), tools, limit, "").await; }
        let next = match next { Ok(r) => r, Err(e) => { app.log(format!("[could not continue: {:#}]", e)); break; } };
        let add = |a: Option<u64>, b: Option<u64>| a.zip(b).map(|(a, b)| a + b);
        reply.content = join_parts(&so_far, &next.content);
        reply.usage_output = add(reply.usage_output, next.usage_output);
        reply.cancelled = next.cancelled; reply.finish = next.finish; reply.calls = next.calls; reply.tps = next.tps;
        reply.looped = next.looped || is_looping(&reply.content);
        if next.content.is_empty() { break; }
    }
    Ok(reply)
}

// ───────────────────────────── turn loop ─────────────────────────────
struct UiHost<'a> { terminal: &'a mut Term, app: &'a mut App, partial: [String; 2] }
impl Host for UiHost<'_> {
    fn data(&mut self, stream: &'static str, bytes: &[u8]) {
        let i = if stream == "stdout" { 0 } else { 1 };
        self.partial[i].push_str(&String::from_utf8_lossy(bytes));
        while let Some(p) = self.partial[i].find('\n') { let line: String = self.partial[i].drain(..=p).collect(); self.app.log(format!("[{}] {}", stream, line.trim_end())); }
    }
    fn tick(&mut self) -> Result<bool> { pump_ui(self.terminal, self.app) }
}
fn wait_for_approval(terminal: &mut Term, app: &mut App) -> Result<bool> {
    loop {
        draw(terminal, app)?;
        if event::poll(Duration::from_millis(100))? { if let Event::Key(k) = event::read()? { if k.kind != KeyEventKind::Press { continue; } match k.code {
            KeyCode::Char('y') | KeyCode::Char('Y') if !k.modifiers.contains(KeyModifiers::CONTROL) => return Ok(true),
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => return Ok(false),
            KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => return Ok(false),
            KeyCode::PageUp => app.scroll = app.scroll.saturating_add(10),
            KeyCode::PageDown => app.scroll = app.scroll.saturating_sub(10),
            _ => {}
        } } }
    }
}
async fn run_turn(client: &reqwest::Client, terminal: &mut Term, app: &mut App, user_text: String) -> Result<()> {
    app.log(format!("You: {}", user_text)); app.store.auto_title(&user_text)?; app.push_message(ChatMessage::simple("user", user_text.clone()))?;
    for g in groups_for_text(&user_text) { app.enabled.insert(g.to_string()); }
    let rounds = app.config.max_tool_rounds.min(12);
    let mut guard = LoopGuard::default();
    for round in 0..=rounds {
        let tools = app.tools(); let mut env = app.environment();
        let pinned = if app.bench { None } else { app.store.setting(&format!("task.{}", app.store.session_id)).filter(|x| !x.is_empty()).or_else(|| (round > 0).then(|| head(&user_text, 300).to_string())) };
        if let Some(p) = pinned { env.push_str(&format!("\nCurrent task (stay on it; do not start unrelated work): {}", p)); } let tools_chars = serde_json::to_string(&tools)?.len() + env.len();
        let (mut ctx, info) = build_context(&app.messages, app.budget_chars(tools_chars));
        if let Some(first) = ctx.iter_mut().find(|m| m.role == "system") { first.content = Some(format!("{}{}", first.content.clone().unwrap_or_default(), env)); }
        app.ctx_tokens = est_tokens(info.chars + tools_chars, app.cpt);
        app.compacted |= info.dropped_groups > 0 || info.elided;
        if info.dropped_groups > 0 { app.log(format!("[context compacted: {} older turn(s) summarized away to fit {} tokens]", info.dropped_groups, app.n_ctx)); }
        else if info.elided { app.log("[context compacted: old tool output shortened]"); }
        if info.overflow { app.log("[warning: context still exceeds the budget; raise the server -c / context_tokens or lower max_tokens]"); }
        app.status = format!("Waiting for model (round {})", round + 1); app.busy_since = Instant::now(); app.live.clear(); draw(terminal, app)?;
        let sent_chars = info.chars + tools_chars;
        let started = Instant::now();
        let reply = call_partial(client, terminal, app, &ctx, &tools).await;
        let reply = match reply { Ok(r) => r, Err(e) => { app.live.clear(); return Err(e); } };
        app.live.clear();
        if !reply.cancelled {
            let secs = started.elapsed().as_secs_f64();
            let (input, approx_in) = reply.usage_prompt.map_or((est_tokens(sent_chars, app.cpt) as u64, "~"), |v| (v, ""));
            let (output, approx_out) = reply.usage_output.map_or((est_tokens(reply.content.len(), app.cpt) as u64, "~"), |v| (v, ""));
            app.stats.requests += 1; app.stats.prompt += input; app.stats.output += output; app.stats.seconds += secs;
            let speed = reply.tps.map(|v| format!(" · {:.1} tok/s", v)).unwrap_or_default();
            app.log(format!("[tokens: in {}{} · out {}{}{} · {:.1}s]", approx_in, input, approx_out, output, speed, secs));
        }
        if let Some(p) = reply.usage_prompt { if p > 0 { app.cpt = (0.5 * app.cpt + 0.5 * (sent_chars as f32 / p as f32)).clamp(1.5, 6.0); app.ctx_tokens = p as usize; } }
        if reply.cancelled {
            if !reply.content.trim().is_empty() { app.log(format!("Assistant: {}", reply.content)); app.push_message(ChatMessage::simple("assistant", format!("{}\n[generation cancelled by user]", reply.content)))?; }
            app.log("[generation cancelled]"); app.status = "Cancelled".into(); return Ok(());
        }
        if reply.looped {
            app.push_message(ChatMessage::simple("assistant", format!("{}\n[stopped: the output was repeating itself]", head(&reply.content, 1500))))?;
            app.log(format!("Assistant: {}", head(&reply.content, 1500))); app.log("[warning: stopped a repeating loop in the model output]"); app.status = "Loop stopped".into(); return Ok(());
        }
        let calls = reply.calls; let content = reply.content;
        let mut assistant = ChatMessage::simple("assistant", content.clone()); if !calls.is_empty() { assistant.tool_calls = Some(Value::Array(calls.clone())); } app.push_message(assistant)?;
        if !content.trim().is_empty() { app.log(format!("Assistant: {}", content)); }
        if reply.finish.as_deref() == Some("length") { app.log("[model stopped at max_tokens/context limit; output may be cut off]"); }
        if calls.is_empty() { app.status = "Ready".into(); return Ok(()); }
        if round == rounds {
            for c in &calls { app.push_message(ChatMessage::tool(c["id"].as_str().unwrap_or("").to_string(), "Not executed: tool-call round limit reached.".into()))?; }
            app.log("[agent stopped: maximum tool-call rounds reached]"); app.status = "Tool-call limit reached".into(); return Ok(());
        }
        let mut stuck = false;
        for call in calls {
            let id = call["id"].as_str().unwrap_or("").to_string(); let name = call["function"]["name"].as_str().unwrap_or("").to_string();
            let raw_args = call["function"]["arguments"].as_str().unwrap_or("{}");
            let args = match tool_schema(&name) {
                Some(schema) => match check_call(raw_args, &schema) {
                    Ok(value) => value,
                    Err(error) => {
                        let message = format!("Invalid arguments for tool '{}': {}. Correct the arguments and retry; no action was taken.", name, error);
                        app.log(format!("[tool arguments rejected] {}", message));
                        app.store.begin_tool(&id, &name, None, Some(false), "invalid_arguments")?;
                        app.push_message(ChatMessage::tool(id, message))?;
                        continue;
                    }
                },
                None => {
                    let message = format!("Unknown tool '{}'; no action was taken.", name);
                    app.log(format!("[tool rejected] {}", message));
                    app.store.begin_tool(&id, &name, None, Some(false), "unknown_tool")?;
                    app.push_message(ChatMessage::tool(id, message))?;
                    continue;
                }
            };
            let exposed = name == "enable_tools" || name == "skill_load" || name == "recall" || app.config.tool_exposure == "all" || tool_group(&name).map_or(true, |g| app.enabled.contains(g));
            if !exposed {
                let msg = format!("Tool '{}' is not enabled. Call enable_tools with groups [\"{}\"] first.", name, tool_group(&name).unwrap_or("read"));
                app.log(format!("[tool blocked: {}]", msg)); app.store.begin_tool(&id, &name, None, None, "not_enabled")?; app.push_message(ChatMessage::tool(id, msg))?; continue;
            }
            let seen = guard.count(&name, &args.to_string());
            if seen >= 3 {
                stuck |= seen >= 4;
                app.log(format!("[warning: {} repeated {} times with the same arguments; not run]", name, seen));
                app.store.begin_tool(&id, &name, None, None, "loop_blocked")?;
                app.push_message(ChatMessage::tool(id, "Not run: you already made this exact call twice. Use those results, try something different, or answer now.".into()))?; continue;
            }
            app.status = format!("Using tool: {}", name);
            if app.perm(&name) == "deny" {
                app.log(format!("[tool blocked: {} is denied by /perm]", name)); app.store.begin_tool(&id, &name, None, Some(false), "denied")?; app.push_message(ChatMessage::tool(id, "Tool is disabled by the user.".into()))?; continue;
            }
            if name == "recall" {
                let out = recall(app, &args); app.log(format!("[tool request] recall {}", head(&args.to_string(), 200)));
                app.store.begin_tool(&id, &name, None, None, "completed")?; app.push_message(ChatMessage::tool(id, truncate(clean_tool_text(&out))))?; continue;
            }
            if name == "skill_load" {
                let n = args["name"].as_str().unwrap_or("");
                let out = skill_body(&app.config, n).unwrap_or_else(|e| format!("Tool error: {}", e));
                app.log(format!("[skill] {} loaded by model", n)); app.store.begin_tool(&id, &name, None, None, "completed")?; app.push_message(ChatMessage::tool(id, clean_tool_text(&out)))?; continue;
            }
            if name == "enable_tools" {
                let mut ok = Vec::new();
                for g in args["groups"].as_array().into_iter().flatten().filter_map(|g| g.as_str()) { let g = tool_group(g).unwrap_or(g); if GROUPS.iter().any(|(n, _)| *n == g) { app.enabled.insert(g.to_string()); ok.push(g.to_string()); } }
                let msg = if ok.is_empty() { "No valid groups. Valid: read, write, shell.".to_string() } else { format!("Enabled: {}. They are available from the next step.", ok.join(", ")) };
                app.log(format!("[enable_tools] {}", msg)); let rid = app.store.begin_tool(&id, &name, None, None, "running")?; app.store.finish_tool(rid, &msg, "", Some(0), 0, "completed")?; app.push_message(ChatMessage::tool(id, msg))?; continue;
            }
            if name == "powershell" {
                let command = args["command"].as_str().unwrap_or("(missing command)").to_string();
                app.log("┌── EXACT POWERSHELL COMMAND REQUESTED BY MODEL ──┐"); for line in command.lines() { app.log(format!("│ {}", line)); } app.log("└─────────────────────────────────────────────────┘");
                if let Some(w) = command_warning(client, app, &command).await { app.log(w); }
                let approved = app.perm(&name) == "allow" || { app.approval = Some(command.clone()); app.status = "Review exact command".into(); app.scroll = 0; let a = wait_for_approval(terminal, app)?; app.approval = None; app.busy_since = Instant::now(); a };
                if !approved {
                    app.log("[command denied by user; nothing was executed]"); app.store.begin_tool(&id, &name, Some(&command), Some(false), "denied")?;
                    app.push_message(ChatMessage::tool(id, "User denied this exact command. It was not executed.".into()))?; continue;
                }
                let rid = app.store.begin_tool(&id, &name, Some(&command), Some(true), "running")?;
                app.status = "Command running — Ctrl-C cancels the whole process tree".into(); app.log("[process started; live output follows]");
                let timeout = Duration::from_secs(app.config.command_timeout_secs.max(1));
                let run = powershell_command(&command).and_then(|mut cmd| { cmd.current_dir(plain(&workspace_root(&app.config)?));
                    // Keep API keys out of model-requested commands.
                    for k in app.home.0.profiles.values().filter_map(|p| p.api_key_env.as_ref()).chain(app.home.0.api_key_env.as_ref()) { cmd.env_remove(k); } let mut host = UiHost { terminal, app, partial: [String::new(), String::new()] }; let r = run_group(cmd, timeout, &mut host); for (i, s) in ["stdout", "stderr"].iter().enumerate() { if !host.partial[i].is_empty() { let p = std::mem::take(&mut host.partial[i]); host.app.log(format!("[{}] {}", s, p)); } } r });
                match run {
                    Ok(r) => {
                        let (out, err) = (clean_tool_bytes(&r.stdout), clean_tool_bytes(&r.stderr));
                        let (stored_out, stored_err) = (String::from_utf8_lossy(&r.stdout).to_string(), String::from_utf8_lossy(&r.stderr).to_string());
                        if r.truncated { app.log("[output was long: the start and the end were kept, the middle was left out]"); }
                        if r.leftover_killed { app.log("[background processes still attached to the command were terminated]"); }
                        app.log(format!("[process status: {}; exit code: {}; duration: {} ms]", r.status, r.code.map(|v| v.to_string()).unwrap_or_else(|| "unavailable".into()), r.ms));
                        app.store.finish_tool(rid, &stored_out, &stored_err, r.code, r.ms, r.status)?;
                        let result = format!("stdout:\n{}\nstderr:\n{}\nexit_code: {}\nexecution_status: {}\nduration_ms: {}{}", out, err, r.code.map(|v| v.to_string()).unwrap_or_else(|| "unavailable".into()), r.status, r.ms, if r.truncated { "\noutput_truncated: true" } else { "" });
                        app.log("[captured command result delivered to model]"); app.push_message(ChatMessage::tool(id, truncate(result)))?;
                    }
                    Err(e) => { let msg = e.to_string(); app.store.finish_tool(rid, "", &msg, None, 0, "spawn_failed")?; app.log(format!("[command failed to start] {}", msg)); app.push_message(ChatMessage::tool(id, format!("Command execution failed: {}", clean_tool_text(&msg))))?; }
                }
            } else {
                app.log(format!("[tool request] {} {}", name, head(&args.to_string(), 300)));
                // Do not ask the user to approve a write that will be refused.
                if name == "workspace_write" && resolve(&app.config, args["path"].as_str().unwrap_or("")).is_ok_and(|p| !app.read_log.may_overwrite(&p)) {
                    app.log(format!("[tool blocked: {}]", UNREAD)); app.store.begin_tool(&id, &name, None, None, "unread")?; app.push_message(ChatMessage::tool(id, UNREAD.into()))?; continue;
                }
                if app.perm(&name) == "ask" {
                    let target = resolve(&app.config, args["path"].as_str().unwrap_or("")).map(|p| plain(&p)).unwrap_or_else(|e| e.to_string());
                    let preview = if name == "workspace_edit" { format!("--- replace\n{}\n+++ with\n{}", head(args["old_text"].as_str().unwrap_or(""), 600), head(args["new_text"].as_str().unwrap_or(""), 600)) } else { head(args["content"].as_str().unwrap_or(""), 600).to_string() };
                    app.log(format!("[APPROVAL NEEDED] {} → {}\n{}", name, target, preview));
                    app.approval = Some(target); app.status = "Review the request".into(); app.scroll = 0;
                    let ok = wait_for_approval(terminal, app)?; app.approval = None; app.busy_since = Instant::now();
                    if !ok { app.log("[command denied by user; nothing was done]"); app.store.begin_tool(&id, &name, None, Some(false), "denied")?; app.push_message(ChatMessage::tool(id, "User denied this request. Nothing was done.".into()))?; continue; }
                }
                let start = Instant::now();
                let rid = app.store.begin_tool(&id, &name, None, None, "running")?;
                let undo = (name == "workspace_write" || name == "workspace_edit").then(|| snapshot(&app.config, args["path"].as_str().unwrap_or("")));
                let output = match execute_non_shell(&app.config, &name, &args, &mut app.read_log) {
                    Ok(s) => { app.log(format!("[tool result: {}]\n{}", name, s)); app.store.finish_tool(rid, &s, "", Some(0), start.elapsed().as_millis(), "completed")?; s }
                    Err(e) => { let msg = e.to_string(); app.log(format!("[tool error: {}] {}", name, msg)); app.store.finish_tool(rid, "", &msg, None, start.elapsed().as_millis(), "failed")?; format!("Tool error: {}", clean_tool_text(&msg)) }
                };
                match undo {
                    Some(Ok((path, before))) if !output.starts_with("Tool error") => app.store.add_backup(&plain(&path), before.as_deref(), &fs::read(&path)?)?,
                    Some(Err(e)) if !output.starts_with("Tool error") => app.log(format!("[warning: no rollback copy kept: {}]", e)),
                    _ => {}
                }
                app.push_message(ChatMessage::tool(id, truncate(output)))?;
            }
            app.status = "Tool result delivered; continuing".into(); draw(terminal, app)?;
        }
        if stuck { app.log("[agent stopped: the model kept repeating the same tool call]"); app.status = "Loop stopped".into(); return Ok(()); }
    }
    Ok(())
}

async fn run_one(client: &reqwest::Client, terminal: &mut Term, app: &mut App, text: String) {
    app.busy = true; app.busy_since = Instant::now(); app.scroll = 0;
    if let Err(e) = run_turn(client, terminal, app, text).await { app.log(format!("[error] {:#}", e)); app.status = "Error — inspect server/configuration".into(); }
    app.busy = false; app.live.clear();
}
/// Feeds oversized input to the model one part per turn.
async fn run_parts(client: &reqwest::Client, terminal: &mut Term, app: &mut App, instruction: &str, body: &str) -> Result<()> {
    let parts = split_input(body, app.chunk_chars());
    let n = parts.len();
    if n > MAX_INPUT_PARTS { return Err(anyhow!("Input needs {} parts (limit {}). Raise the context size or split the file.", n, MAX_INPUT_PARTS)); }
    if n > 1 && !confirm(app, terminal, format!("Input is too big for one message. Send it as {} parts?", n))? { return Ok(()); }
    for (i, part) in parts.into_iter().enumerate() {
        let task = if !instruction.is_empty() { format!("Apply to this part only: {}", instruction) } else if i + 1 < n { "Reply with a two-line note on this part; more follows.".to_string() } else { "This is the last part. Now respond to the whole input.".to_string() };
        run_one(client, terminal, app, format!("[part {}/{}] {}\n\n{}", i + 1, n, task, part)).await;
        if app.status == "Cancelled" || app.status.starts_with("Error") { app.log(format!("[stopped after part {}/{}]", i + 1, n)); break; }
    }
    Ok(())
}


#[cfg(test)]
mod gatekeeper_integration_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tool_and_command_output_is_cleaned_or_omitted() {
        assert_eq!(clean_tool_text("ok\x1b[31mred\x1b[0m\n"), "okred\n");
        assert!(clean_tool_bytes(b"abc\0def").contains("binary output omitted"));
        assert_eq!(clean_tool_bytes(b"hello\n"), "hello\n");
    }

    #[test]
    fn outgoing_redaction_is_online_only_and_does_not_mutate_history() {
        let message = ChatMessage::simple("user", "api_key=sk-example-secret-value\nnext line");
        let original = message.to_value();
        let local = outgoing_message(&message, false);
        let online = outgoing_message(&message, true);
        assert_eq!(local["content"], original["content"]);
        assert!(online["content"].as_str().unwrap().contains("[redacted]\nnext line"));
        assert_eq!(message.to_value(), original);

        let mut call_message = ChatMessage::simple("assistant", "");
        call_message.tool_calls = Some(json!([{"id":"c1","type":"function","function":{"name":"example","arguments":"{\"api_key\":\"secret-value\",\"safe\":\"ok\"}"}}]));
        let sent = outgoing_message(&call_message, true);
        let args: Value = serde_json::from_str(sent["tool_calls"][0]["function"]["arguments"].as_str().unwrap()).unwrap();
        assert_eq!(args["api_key"], "[redacted]");
        assert_eq!(args["safe"], "ok");
    }

    #[test]
    fn tool_schema_rejects_bad_arguments_before_any_approval_path() {
        let schema = tool_schema("powershell").unwrap();
        assert!(check_call(r#"{"command":"echo safe"}"#, &schema).is_ok());
        assert!(check_call(r#"{"command":7}"#, &schema).is_err());
        assert!(check_call(r#"{"command":"echo safe","extra":true}"#, &schema).is_err());
        assert!(tool_schema("not_a_tool").is_none());
        let groups = tool_schema("enable_tools").unwrap();
        assert!(check_call(r#"{"groups":["read",2]}"#, &groups).is_err());
    }
}
