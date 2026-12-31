// ───────────────────────────── tests ─────────────────────────────
#[cfg(test)]
mod tests {
    use super::*;
    fn call(id: &str, name: &str, args: &str) -> Value { json!({"id":id,"type":"function","function":{"name":name,"arguments":args}}) }
    fn assistant_calls(calls: Vec<Value>) -> ChatMessage { let mut m = ChatMessage::simple("assistant", ""); m.tool_calls = Some(Value::Array(calls)); m }
    fn convo(turns: usize, tool_len: usize) -> Vec<ChatMessage> {
        let mut v = vec![ChatMessage::simple("system", "sys")];
        for i in 0..turns { let id = format!("c{}", i);
            v.push(ChatMessage::simple("user", format!("request {}", i))); v.push(assistant_calls(vec![call(&id, "workspace_read", "{\"path\":\"a\"}")]));
            v.push(ChatMessage::tool(id, "x".repeat(tool_len))); v.push(ChatMessage::simple("assistant", format!("done {}", i))); }
        v
    }
    fn paired(v: &[ChatMessage]) -> bool { sanitize(v) == v }

    #[test] fn sanitize_repairs_orphans_and_missing() {
        let mut v = vec![ChatMessage::simple("system", "s"), ChatMessage::tool("zzz".into(), "orphan".into()), ChatMessage::simple("user", "u"), assistant_calls(vec![call("a", "t", "{}"), call("b", "t", "{}")]), ChatMessage::tool("b".into(), "rb".into())];
        let s = sanitize(&v);
        assert_eq!(s.iter().filter(|m| m.role == "tool").count(), 2);
        assert_eq!(s[3].tool_call_id.as_deref(), Some("a")); assert!(s[3].content.as_ref().unwrap().contains("interrupted")); assert_eq!(s[4].content.as_deref(), Some("rb"));
        assert!(paired(&s)); v.clear();
    }
    #[test] fn compaction_keeps_pairing_and_fits() {
        let c = convo(30, 5000); let total = total_chars(&c);
        let (out, info) = build_context(&c, 6000);
        assert!(total > 100_000); assert!(info.dropped_groups > 0 && !info.overflow, "{:?}", info); assert!(info.chars <= 6000);
        assert!(paired(&out)); assert_eq!(out.last().unwrap().content.as_deref(), Some("done 29"));
        assert!(out[0].content.as_ref().unwrap().contains("Compacted history")); assert!(out[0].content.as_ref().unwrap().contains("older entries omitted"));
        assert_eq!(out.iter().filter(|m| m.role == "system").count(), 1);
    }
    #[test] fn compaction_noop_when_fits_and_does_not_mutate() {
        let c = convo(2, 50); let (out, info) = build_context(&c, 100_000); assert_eq!(out, c); assert_eq!(info, CtxInfo { chars: total_chars(&c), ..Default::default() });
    }
    #[test] fn newest_huge_tool_result_is_shrunk_not_dropped() {
        let c = convo(1, 50_000); let (out, info) = build_context(&c, 4000);
        assert!(paired(&out)); assert!(!info.overflow, "{:?}", info); let t = out.iter().find(|m| m.role == "tool").unwrap(); assert!(t.content.as_ref().unwrap().contains("elided"));
    }
    #[test] fn elide_is_utf8_safe() { let s = "é".repeat(500); let e = elide(&s, 301); assert!(e.is_char_boundary(0)); assert!(e.contains("elided")); }
    #[test] fn sse_tool_call_assembly_and_text() {
        let mut a = StreamAcc::default();
        for l in ["data: {\"choices\":[{\"delta\":{\"content\":\"Hel\"}}]}", "data: {\"choices\":[{\"delta\":{\"content\":\"lo\"}}]}",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":{\"name\":\"powershell\",\"arguments\":\"{\\\"comm\"}}]}}]}",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"and\\\":\\\"dir\\\"}\"}}]}}]}",
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\"}]}", ": keepalive", "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":321}}"] { a.feed(l).unwrap(); }
        assert_eq!(a.feed("data: [DONE]").unwrap(), Feed::Done);
        assert_eq!(a.content, "Hello"); assert_eq!(a.usage_prompt, Some(321)); assert_eq!(a.finish.as_deref(), Some("tool_calls"));
        let calls = a.tool_calls(0); assert_eq!(calls[0]["id"], "c1"); let args: Value = serde_json::from_str(calls[0]["function"]["arguments"].as_str().unwrap()).unwrap(); assert_eq!(args["command"], "dir");
    }
    #[test] fn sse_error_and_missing_id() {
        let mut a = StreamAcc::default(); assert!(a.feed("data: {\"error\":{\"message\":\"boom\"}}").is_err());
        let mut b = StreamAcc::default(); b.feed("data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"name\":\"workspace_list\"}}]}}]}").unwrap();
        let c = b.tool_calls(7); assert_eq!(c[0]["id"], "call_7_0"); assert_eq!(c[0]["function"]["arguments"], "{}");
    }
    #[test] fn split_lines_handles_multibyte_across_chunks() {
        let full = "data: héllo\n".as_bytes().to_vec(); let mut buf = full[..8].to_vec(); assert!(split_lines(&mut buf).is_empty()); buf.extend_from_slice(&full[8..]);
        assert_eq!(split_lines(&mut buf), vec!["data: héllo".to_string()]);
    }
    #[test] fn tool_exposure() {
        assert!(groups_for_text("hello there").is_empty()); let mut e = HashSet::new();
        assert_eq!(exposed_tools(&e, false).len(), 1);
        for g in groups_for_text("please fix the bug in src/main.rs and run the tests") { e.insert(g.to_string()); }
        let names: Vec<String> = exposed_tools(&e, false).iter().map(|t| t["function"]["name"].as_str().unwrap().to_string()).collect();
        assert!(names.contains(&"powershell".into()) && names.contains(&"workspace_write".into()) && !names.contains(&"enable_tools".into()));
        assert!(exposed_tools(&HashSet::new(), true).len() == 6);
        let small = serde_json::to_string(&exposed_tools(&HashSet::new(), false)).unwrap().len(); let big = serde_json::to_string(&exposed_tools(&HashSet::new(), true)).unwrap().len(); assert!(small * 3 < big);
    }
    #[test] fn clean_strips_ansi_and_controls() { assert_eq!(clean("\x1b[31mred\x1b[0m\r\tok\x07\nx"), "red    ok\nx"); }
    #[test] fn wrap_rows_basic() { assert_eq!(wrap_rows(&["abcde".into(), "".into()], 2), vec!["ab", "cd", "e", ""]); }

    fn mem_store() -> Store { Store::init(Connection::open_in_memory().unwrap()).unwrap() }
    #[test] fn sessions_resume_export_backup() {
        let mut s = mem_store(); let first = s.session_id.clone();
        s.save_message(&ChatMessage::simple("user", "hello ``` fence")).unwrap(); s.auto_title("hello   world").unwrap();
        let rid = s.begin_tool("c1", "powershell", Some("dir"), Some(true), "running").unwrap(); s.finish_tool(rid, "out", "err", Some(0), 5, "completed").unwrap();
        std::thread::sleep(Duration::from_millis(5)); s.new_session().unwrap(); s.save_message(&ChatMessage::simple("user", "second")).unwrap();
        let list = s.list_sessions(10).unwrap(); assert_eq!(list.len(), 2); assert_eq!(list[1].title, "hello world"); assert_eq!(list[1].runs, 1);
        assert_eq!(s.resolve_session("2").unwrap(), first); assert_eq!(s.resolve_session(&first[..20]).unwrap(), first); assert!(s.resolve_session("nope").is_err());
        let md = s.export_markdown(&first).unwrap(); assert!(md.contains("hello ``` fence") && md.contains("````") && md.contains("stdout:") && md.contains("dir"));
        let js: Value = serde_json::from_str(&s.export_json(&first).unwrap()).unwrap(); assert_eq!(js["tool_runs"][0]["exit_code"], 0); assert_eq!(js["messages"].as_array().unwrap().len(), 1);
        let p = std::env::temp_dir().join(format!("lp-test-{}.sqlite3", std::process::id())); let _ = fs::remove_file(&p);
        s.backup(p.to_str().unwrap()).unwrap(); assert!(s.backup(p.to_str().unwrap()).is_err()); let c = Connection::open(&p).unwrap(); assert_eq!(c.query_row::<i64, _, _>("SELECT COUNT(*) FROM messages", [], |r| r.get(0)).unwrap(), 2); let _ = fs::remove_file(&p);
    }
    #[test] fn migrates_0_3_database_and_marks_interrupted() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE sessions(id TEXT PRIMARY KEY, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, title TEXT NOT NULL, context_start_seq INTEGER NOT NULL DEFAULT 1);
          CREATE TABLE messages(id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL, seq INTEGER NOT NULL, message_json TEXT NOT NULL, UNIQUE(session_id,seq));
          CREATE TABLE tool_runs(id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL, created_at TEXT NOT NULL, tool_name TEXT NOT NULL, command TEXT, approved INTEGER, stdout TEXT, stderr TEXT, exit_code INTEGER, duration_ms INTEGER, status TEXT NOT NULL);
          INSERT INTO sessions VALUES('old','t','t','LocalPilot session',1); INSERT INTO tool_runs(session_id,created_at,tool_name,status) VALUES('old','t','powershell','running');").unwrap();
        let s = Store::init(c).unwrap(); assert_eq!(s.session_id, "old"); assert!(s.notes.iter().any(|n| n.contains("interrupted")));
        assert_eq!(s.tool_runs("old").unwrap()[0].status, "interrupted");
    }
    #[test] fn config_parses_existing_toml_and_reports_errors() {
        let c: Config = toml::from_str(include_str!("../localpilot.toml")).unwrap(); assert_eq!(c.server_startup_wait_secs, 60); assert!(c.keep_server_alive_after_exit); assert_eq!(c.tool_exposure, "dynamic");
        assert!(load_config("/nonexistent.toml").1.is_some());
    }

    #[cfg(unix)]
    struct Mock { cancel_after: Option<Duration>, t0: Instant, got: Vec<u8> }
    #[cfg(unix)]
    impl Host for Mock { fn data(&mut self, _: &'static str, b: &[u8]) { self.got.extend_from_slice(b); } fn tick(&mut self) -> Result<bool> { Ok(self.cancel_after.map_or(false, |d| self.t0.elapsed() > d)) } }
    #[cfg(unix)]
    fn sh(script: &str) -> Command { let mut c = Command::new("sh"); c.args(["-c", script]); c }
    #[cfg(unix)]
    fn alive(pid: &str) -> bool { Command::new("ps").args(["-o", "stat=", "-p", pid.trim()]).output().map(|o| { let t = String::from_utf8_lossy(&o.stdout).trim().to_string(); !t.is_empty() && !t.starts_with('Z') }).unwrap_or(false) }
    #[cfg(unix)] #[test] fn proc_captures_streams_and_exit_code() {
        let mut h = Mock { cancel_after: None, t0: Instant::now(), got: vec![] };
        let r = run_group(sh("echo out; echo err 1>&2; exit 3"), Duration::from_secs(10), &mut h).unwrap();
        assert_eq!((r.status, r.code), ("completed", Some(3))); assert_eq!(String::from_utf8_lossy(&r.stdout), "out\n"); assert_eq!(String::from_utf8_lossy(&r.stderr), "err\n"); assert!(h.got.len() == 8);
    }
    #[cfg(unix)] #[test] fn proc_cancel_kills_whole_tree() {
        let mut h = Mock { cancel_after: Some(Duration::from_millis(400)), t0: Instant::now(), got: vec![] };
        let r = run_group(sh("sleep 60 & echo $! ; sleep 60; wait"), Duration::from_secs(30), &mut h).unwrap();
        assert_eq!(r.status, "cancelled"); assert!(r.ms < 5000); let pid = String::from_utf8_lossy(&r.stdout).to_string();
        thread::sleep(Duration::from_millis(200)); assert!(!alive(&pid), "grandchild {} survived", pid);
    }
    #[cfg(unix)] #[test] fn proc_timeout_and_background_cleanup() {
        let mut h = Mock { cancel_after: None, t0: Instant::now(), got: vec![] };
        let r = run_group(sh("sleep 60"), Duration::from_millis(300), &mut h).unwrap(); assert_eq!(r.status, "timed_out");
        let r = run_group(sh("sleep 60 & echo $!"), Duration::from_secs(20), &mut h).unwrap();
        assert!(r.leftover_killed && r.status == "completed" && r.ms < 5000); thread::sleep(Duration::from_millis(200)); assert!(!alive(&String::from_utf8_lossy(&r.stdout)));
    }
    #[cfg(unix)] #[test] fn proc_output_cap() {
        let mut h = Mock { cancel_after: None, t0: Instant::now(), got: vec![] };
        let r = run_group(sh("dd if=/dev/zero bs=1000 count=200 2>/dev/null | tr '\\0' a"), Duration::from_secs(20), &mut h).unwrap(); assert!(r.truncated && r.stdout.len() < MAX_TOOL_OUTPUT + 64);
    }
}

#[cfg(test)]
mod tests05 {
    use super::*;
    #[test] fn paths_reading_undo_delete() {
        let d = std::env::temp_dir().join(format!("lp05-{}", std::process::id())); let _ = fs::remove_dir_all(&d);
        let cfg = Config { workspace: d.join("w").display().to_string(), ..Config::default() };
        let big = "é".repeat(50_000);
        write_workspace(&cfg, "a/big.txt", &big, &mut Default::default()).unwrap();
        let r = read_workspace(&cfg, "a/big.txt", 0, &mut Default::default()).unwrap(); assert!(r.contains("100000 bytes total") && r.contains("continue with offset=8000"));
        let abs = workspace_root(&cfg).unwrap().join("a/big.txt"); assert!(resolve(&cfg, abs.to_str().unwrap()).is_ok());
        assert!(resolve(&cfg, "../x").is_err()); assert!(resolve(&cfg, d.to_str().unwrap()).is_err());
        let _ = fs::remove_dir_all(&d);
        let mut s = Store::init(Connection::open_in_memory().unwrap()).unwrap();
        for t in ["one", "two"] { s.save_message(&ChatMessage::simple("user", t)).unwrap(); s.save_message(&ChatMessage::simple("assistant", "ok")).unwrap(); }
        assert_eq!(s.undo(1).unwrap(), 2); assert_eq!(s.history(), vec!["one".to_string()]); assert!(s.undo(5).is_err());
        let id = s.session_id.clone(); std::thread::sleep(Duration::from_millis(5)); s.delete_session(&id).unwrap(); assert!(s.history().is_empty());
    }
}

#[cfg(test)]
mod tests06 {
    use super::*;
    #[test] fn skills_and_profiles() {
        let d = std::env::temp_dir().join(format!("lp06-{}", std::process::id())); let dir = d.join("code").join("demo"); fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("SKILL.md"), "---\r\nname: demo\r\ndescription: A demo\r\n---\r\nDo it.").unwrap();
        let cfg = Config { skills_dir: d.display().to_string(), ..Config::default() };
        let s = skills(&cfg); assert_eq!((s[0].category.as_str(), s[0].description.as_str(), s[0].body.as_str()), ("code", "A demo", "Do it."));
        let c: Config = toml::from_str("[profiles.x]\nendpoint=\"https://example.com/v1\"\nmodel=\"m\"").unwrap(); assert_eq!(c.profiles["x"].model, "m");
        assert!(is_local("http://127.0.0.1:8080/v1") && !is_local("https://127.0.0.1.example.com/v1"));
        let _ = fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod tests07 {
    use super::*;
    #[test] fn loops_splitting_guard() {
        assert!(is_looping(&format!("intro {}", "I will draw the table. ".repeat(12))));
        assert!(!is_looping("A normal answer with several different sentences. Nothing here repeats over and over, so it must pass the check without trouble at all, even though it is long enough to be examined by the detector."));
        assert!(!is_looping(&"-".repeat(400)));
        let text = "word ".repeat(300) + "\r\néé\n";
        let p = split_input(&text, 400); assert!(p.len() > 3 && p.iter().all(|x| x.len() <= 400)); assert_eq!(p.concat(), text.replace('\r', ""));
        let mut g = LoopGuard::default(); assert_eq!((g.count("a", "1"), g.count("a", "2"), g.count("a", "1")), (1, 1, 2));
    }
}
