// ───────────────────────────── streaming (SSE) ─────────────────────────────
#[derive(Default, Debug)]
struct StreamAcc { content: String, reasoning_chars: usize, calls: BTreeMap<usize, (String, String, String)>, usage_prompt: Option<u64>, finish: Option<String>, usage_output: Option<u64>, tps: Option<f64>, thought: String }
#[derive(Debug, PartialEq)]
enum Feed { Skip, Done, Text, Thought }
impl StreamAcc {
    fn feed(&mut self, line: &str) -> Result<Feed> {
        let Some(data) = line.trim().strip_prefix("data:") else { return Ok(Feed::Skip) };
        let data = data.trim();
        if data.is_empty() { return Ok(Feed::Skip); }
        if data == "[DONE]" { return Ok(Feed::Done); }
        let v: Value = serde_json::from_str(data).context("Invalid stream chunk from model server")?;
        if let Some(e) = v.get("error") { return Err(anyhow!("Model server error: {}", e)); }
        if let Some(u) = v["usage"]["prompt_tokens"].as_u64() { self.usage_prompt = Some(u); }
        if let Some(u) = v["usage"]["completion_tokens"].as_u64() { self.usage_output = Some(u); }
        if let Some(r) = v["timings"]["predicted_per_second"].as_f64() { self.tps = Some(r); }
        let choice = &v["choices"][0];
        if let Some(f) = choice["finish_reason"].as_str() { self.finish = Some(f.into()); }
        let delta = &choice["delta"];
        for tc in delta["tool_calls"].as_array().into_iter().flatten() {
            let idx = tc["index"].as_u64().unwrap_or(0) as usize;
            let e = self.calls.entry(idx).or_default();
            if let Some(id) = tc["id"].as_str() { if !id.is_empty() && e.0.is_empty() { e.0 = id.into(); } }
            if let Some(n) = tc["function"]["name"].as_str() { if e.1.is_empty() { e.1 = n.into(); } }
            if let Some(a) = tc["function"]["arguments"].as_str() { e.2.push_str(a); }
        }
        if let Some(t) = delta["content"].as_str() { if !t.is_empty() { self.content.push_str(t); return Ok(Feed::Text); } }
        if let Some(t) = delta["reasoning_content"].as_str() { if !t.is_empty() { self.reasoning_chars += t.chars().count(); self.thought.push_str(t); return Ok(Feed::Thought); } }
        Ok(Feed::Skip)
    }
    fn tool_calls(&self, id_seed: usize) -> Vec<Value> {
        self.calls.iter().filter(|(_, c)| !c.1.is_empty()).map(|(i, (id, name, args))| json!({
            "id": if id.is_empty() { format!("call_{}_{}", id_seed, i) } else { id.clone() },
            "type": "function",
            "function": {"name": name, "arguments": if args.trim().is_empty() { "{}".to_string() } else { args.clone() }}
        })).collect()
    }
}
/// Extracts complete lines from a byte buffer (newline is UTF-8 safe, so multibyte chars split across chunks survive).
fn split_lines(buf: &mut Vec<u8>) -> Vec<String> {
    let mut out = Vec::new();
    while let Some(pos) = buf.iter().position(|&b| b == b'\n') { let line: Vec<u8> = buf.drain(..=pos).collect(); out.push(String::from_utf8_lossy(&line).trim_end().to_string()); }
    out
}
struct ModelReply { looped: bool, usage_output: Option<u64>, tps: Option<f64>, content: String, calls: Vec<Value>, usage_prompt: Option<u64>, finish: Option<String>, cancelled: bool }

