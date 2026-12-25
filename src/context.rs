// ───────────────────────────── context budgeting & compaction ─────────────────────────────
#[derive(Default, Clone, Debug, PartialEq)]
struct CtxInfo { elided: bool, dropped_groups: usize, overflow: bool, chars: usize }

/// Repairs tool-call/result pairing: every assistant tool call gets exactly one result directly after it;
/// results with no matching call are dropped. Pure + deterministic, so applying it on every request is safe.
fn sanitize(msgs: &[ChatMessage]) -> Vec<ChatMessage> {
    let mut out = Vec::with_capacity(msgs.len());
    let mut i = 0;
    while i < msgs.len() {
        let m = &msgs[i];
        if m.role == "tool" { i += 1; continue; } // orphan (a valid one is consumed with its assistant below)
        out.push(m.clone());
        i += 1;
        let ids = m.call_ids();
        if m.role == "assistant" && !ids.is_empty() {
            let mut j = i;
            while j < msgs.len() && msgs[j].role == "tool" { j += 1; }
            let results = &msgs[i..j];
            for id in &ids {
                match results.iter().find(|r| r.tool_call_id.as_deref() == Some(id)) {
                    Some(r) => out.push(r.clone()),
                    None => out.push(ChatMessage::tool(id.clone(), "[tool result unavailable: the run was interrupted before a result was recorded]".into())),
                }
            }
            i = j;
        }
    }
    out
}
fn total_chars(v: &[ChatMessage]) -> usize { v.iter().map(|m| m.chars()).sum() }
fn head(s: &str, n: usize) -> &str { let mut e = n.min(s.len()); while !s.is_char_boundary(e) { e -= 1; } &s[..e] }
fn elide(s: &str, keep: usize) -> String {
    if s.len() <= keep { return s.to_string(); }
    format!("{}\n…[{} bytes elided to save context]", head(s, keep), s.len() - head(s, keep).len())
}
/// Shrinks tool results and large tool-call arguments in place. Message count/order and ids are untouched.
fn shrink_group(g: &mut [ChatMessage], keep: usize, skip_last_tool: bool) {
    let last_tool = g.iter().rposition(|m| m.role == "tool");
    for (i, m) in g.iter_mut().enumerate() {
        if m.role == "tool" && !(skip_last_tool && Some(i) == last_tool) { if let Some(c) = &m.content { if c.len() > keep { m.content = Some(elide(c, keep)); } } }
        if let Some(calls) = m.tool_calls.as_mut().and_then(|t| t.as_array_mut()) {
            for c in calls { if let Some(a) = c["function"]["arguments"].as_str() { if a.len() > keep * 2 { c["function"]["arguments"] = json!(json!({"_elided_bytes": a.len()}).to_string()); } } }
        }
    }
}
fn split_groups(rest: &[ChatMessage]) -> Vec<Vec<ChatMessage>> {
    let mut groups: Vec<Vec<ChatMessage>> = Vec::new();
    for m in rest { if m.role == "user" || groups.is_empty() { groups.push(Vec::new()); } groups.last_mut().unwrap().push(m.clone()); }
    groups
}
fn summarize(groups: &[Vec<ChatMessage>]) -> String {
    let mut lines = Vec::new();
    for g in groups {
        for m in g {
            let c = m.content.as_deref().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
            match m.role.as_str() {
                "user" => lines.push(format!("- user asked: {}", head(&c, 140))),
                "assistant" => {
                    for call in m.tool_calls.as_ref().and_then(|t| t.as_array()).into_iter().flatten() {
                        lines.push(format!("  · used {} {}", call["function"]["name"].as_str().unwrap_or("?"), head(call["function"]["arguments"].as_str().unwrap_or(""), 90)));
                    }
                    if !c.is_empty() { lines.push(format!("  → assistant: {}", head(&c, 140))); }
                }
                _ => {}
            }
        }
    }
    let mut total = 0; let mut keep: Vec<&String> = Vec::new();
    for l in lines.iter().rev() { total += l.len() + 1; if total > 2000 { break; } keep.push(l); }
    keep.reverse();
    let omitted = if keep.len() < lines.len() { "\n(older entries omitted)" } else { "" };
    format!("[Compacted history — earlier turns were removed to fit the context window; details below are a lossy summary]{}\n{}", omitted, keep.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n"))
}
/// Builds the request view of the conversation within `budget_chars`. The stored history is never modified.
/// Order of degradation: (1) elide old tool output/args, (2) drop whole oldest turns (keeping call/result pairs
/// together) and fold a summary into the first system message, (3) shrink the newest turn, (4) flag overflow.
fn build_context(messages: &[ChatMessage], budget_chars: usize) -> (Vec<ChatMessage>, CtxInfo) {
    let msgs = sanitize(messages);
    let total = total_chars(&msgs);
    let mut info = CtxInfo { chars: total, ..Default::default() };
    if total <= budget_chars { return (msgs, info); }
    let n_sys = msgs.iter().take_while(|m| m.role == "system").count();
    let mut sys: Vec<ChatMessage> = msgs[..n_sys].to_vec();
    let mut groups = split_groups(&msgs[n_sys..]);
    let assemble = |sys: &Vec<ChatMessage>, dropped: &[Vec<ChatMessage>], groups: &Vec<Vec<ChatMessage>>| -> Vec<ChatMessage> {
        let mut out = sys.clone();
        if !dropped.is_empty() {
            let s = summarize(dropped);
            if let Some(first) = out.first_mut() { first.content = Some(format!("{}\n\n{}", first.content.clone().unwrap_or_default(), s)); } else { out.push(ChatMessage::simple("system", s)); }
        }
        for g in groups { out.extend(g.iter().cloned()); }
        out
    };
    let n = groups.len();
    for g in groups.iter_mut().take(n.saturating_sub(1)) { shrink_group(g, 300, false); }
    info.elided = true;
    let mut dropped: Vec<Vec<ChatMessage>> = Vec::new();
    while groups.len() > 1 && total_chars(&assemble(&sys, &dropped, &groups)) > budget_chars { dropped.push(groups.remove(0)); }
    info.dropped_groups = dropped.len();
    if total_chars(&assemble(&sys, &dropped, &groups)) > budget_chars {
        if let Some(g) = groups.last_mut() { shrink_group(g, 300, true); }
    }
    let cur = total_chars(&assemble(&sys, &dropped, &groups));
    if cur > budget_chars {
        let excess = cur - budget_chars;
        if let Some(m) = groups.last_mut().and_then(|g| g.iter_mut().rev().find(|m| m.role == "tool")) {
            if let Some(c) = &m.content { let keep = c.len().saturating_sub(excess + 120).max(200); m.content = Some(elide(c, keep)); }
        }
    }
    let out = assemble(&sys, &dropped, &groups);
    info.chars = total_chars(&out);
    info.overflow = info.chars > budget_chars;
    sys.clear();
    (out, info)
}
fn est_tokens(chars: usize, cpt: f32) -> usize { (chars as f32 / cpt).ceil() as usize }
fn prompt_budget_tokens(n_ctx: usize, max_tokens: u32) -> usize {
    // Reserve room for the reply, but never more than a third of the window (llama-server stops at the window end).
    n_ctx.saturating_sub((max_tokens as usize).min(n_ctx / 3)).saturating_sub(CTX_SAFETY_TOKENS)
}

