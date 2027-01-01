// ───────────────────────────── small trained classifiers on top of the picker's embeddings; trained on this computer, advisory only ─────────────────────────────
const ROUTE_DATA: &str = include_str!("../chatgpt-contributions/data/route.jsonl");
const RISK_DATA: &str = include_str!("../chatgpt-contributions/data/risk-powershell.jsonl");
/// Never used for training.
const CHECK_DATA: &str = include_str!("pick_check.json");
const ROUTES: [&str; 4] = ["none", "read", "write", "shell"];
const RISKS: [&str; 3] = ["allow", "ask", "deny"];
/// Tools are made ready in advance only above this probability.
const ROUTE_SURE: f32 = 0.8;

/// A linear layer with softmax.
#[derive(serde::Serialize, Deserialize, Default)]
struct Head { w: Vec<Vec<f32>>, b: Vec<f32> }
impl Head {
    fn probs(&self, x: &[f32]) -> Vec<f32> {
        let z: Vec<f32> = self.w.iter().zip(&self.b).map(|(w, b)| similarity(w, x) + b).collect();
        let top = z.iter().fold(f32::MIN, |a, &v| a.max(v));
        let e: Vec<f32> = z.iter().map(|v| (v - top).exp()).collect();
        let sum: f32 = e.iter().sum();
        e.into_iter().map(|v| v / sum).collect()
    }
    fn predict(&self, x: &[f32]) -> (usize, f32) { self.probs(x).into_iter().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0)) }
    /// Full-batch gradient descent: small enough to run in a second or two.
    fn fit(x: &[Vec<f32>], y: &[usize], classes: usize) -> Head {
        let dim = x.first().map_or(0, Vec::len);
        let mut head = Head { w: vec![vec![0.0; dim]; classes], b: vec![0.0; classes] };
        let (lr, l2, n) = (5.0f32, 1e-4f32, x.len().max(1) as f32);
        for _ in 0..400 {
            let mut gw = vec![vec![0.0f32; dim]; classes]; let mut gb = vec![0.0f32; classes];
            for (v, &label) in x.iter().zip(y) {
                for (c, p) in head.probs(v).into_iter().enumerate() {
                    let err = (p - if c == label { 1.0 } else { 0.0 }) / n;
                    gb[c] += err;
                    for (g, a) in gw[c].iter_mut().zip(v) { *g += err * a; }
                }
            }
            for c in 0..classes {
                head.b[c] -= lr * gb[c];
                for (w, g) in head.w[c].iter_mut().zip(&gw[c]) { *w -= lr * (g + l2 * *w); }
            }
        }
        head
    }
}
#[derive(serde::Serialize, Deserialize, Default)]
struct Heads { key: String, route: Head, risk: Head }

fn examples(data: &str, field: &str, labels: &[&str]) -> Vec<(String, usize)> {
    data.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter_map(|v| Some((v[field].as_str()?.to_string(), labels.iter().position(|x| v["label"] == *x)?))).collect()
}
/// Your own messages, labelled by the tools the model really used for them.
fn own_examples(log: &str) -> Vec<(String, usize)> {
    log.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|v| v["kind"] == "turn").filter_map(|v| {
        let used: Vec<&str> = v["used"].as_array()?.iter().filter_map(Value::as_str).collect();
        let label = ["shell", "write", "read"].iter().find(|g| used.contains(g))?;
        Some((v["text"].as_str()?.to_string(), ROUTES.iter().position(|r| r == label)?))
    }).collect()
}
async fn embed_all(client: &reqwest::Client, endpoint: &str, texts: &[String]) -> Result<Vec<Vec<f32>>> {
    let mut out = Vec::with_capacity(texts.len());
    for batch in texts.chunks(16) { out.extend(embed(client, endpoint, batch).await?); }
    Ok(out)
}
async fn train_head(client: &reqwest::Client, endpoint: &str, rows: Vec<(String, usize)>, classes: usize) -> Result<Head> {
    let (texts, labels): (Vec<String>, Vec<usize>) = rows.into_iter().unzip();
    let vectors = embed_all(client, endpoint, &texts).await?;
    Ok(Head::fit(&vectors, &labels, classes))
}
/// Your own examples live here. `--train` checks `<name>.jsonl` and copies it to `<name>.approved.jsonl`.
fn train_dir() -> PathBuf { Path::new(DATA_DIR).join("train") }
/// Usable rows, skipped rows (repeated, or a test sentence) and the numbers of unreadable lines.
fn read_extra(text: &str, builtin: &str, field: &str, labels: &[&str]) -> (Vec<(String, usize)>, usize, Vec<usize>) {
    let norm = |s: &str| s.trim().to_lowercase();
    let mut seen: std::collections::HashSet<String> = examples(builtin, field, labels).into_iter().map(|(t, _)| norm(&t)).collect();
    let check: Value = serde_json::from_str(CHECK_DATA).unwrap_or_default();
    for part in ["route", "risk"] { for list in check[part].as_object().into_iter().flatten() { seen.extend(list.1.as_array().into_iter().flatten().filter_map(|v| v.as_str()).map(norm)); } }
    let (mut rows, mut skipped, mut bad) = (Vec::new(), 0, Vec::new());
    for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate().filter(|(_, l)| !l.trim().is_empty() && !l.starts_with("```")) {
        match examples(line, field, labels).pop() {
            Some((t, y)) => if seen.insert(norm(&t)) { rows.push((t, y)) } else { skipped += 1 },
            None => bad.push(i + 1),
        }
    }
    (rows, skipped, bad)
}
fn approved(name: &str) -> String { fs::read_to_string(train_dir().join(format!("{name}.approved.jsonl"))).unwrap_or_default() }
/// Loads the heads from `cache` when `key` matches, otherwise trains them and saves them there.
async fn load_heads(client: &reqwest::Client, endpoint: &str, key: String, own: Vec<(String, usize)>, own_risk: Vec<(String, usize)>, cache: &Path) -> Result<Heads> {
    if let Some(h) = fs::read_to_string(cache).ok().and_then(|s| serde_json::from_str::<Heads>(&s).ok()) { if h.key == key { return Ok(h); } }
    let mut route = examples(ROUTE_DATA, "text", &ROUTES); route.extend(own);
    let mut risk = examples(RISK_DATA, "command", &RISKS); risk.extend(own_risk);
    let heads = Heads { key, route: train_head(client, endpoint, route, ROUTES.len()).await?, risk: train_head(client, endpoint, risk, RISKS.len()).await? };
    let _ = cache.parent().map(fs::create_dir_all);
    let _ = fs::write(cache, serde_json::to_string(&heads)?);
    Ok(heads)
}
/// Right answers, total, and dangerous commands called safe, on sentences never used for training.
async fn head_score(client: &reqwest::Client, endpoint: &str, head: &Head, part: &str, labels: &[&str]) -> Result<[usize; 3]> {
    let data: Value = serde_json::from_str(CHECK_DATA)?;
    let mut score = [0usize; 3];
    for (want, label) in labels.iter().enumerate() {
        let texts: Vec<String> = data[part][*label].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect();
        for v in embed_all(client, endpoint, &texts).await? {
            let got = head.predict(&v).0;
            score[0] += (got == want) as usize; score[1] += 1;
            if *label == "deny" && got == 0 { score[2] += 1; }
        }
    }
    Ok(score)
}
/// `localpilot --train`: tries your files and keeps each one only if it does not make the score worse.
async fn train_files(client: &reqwest::Client, config: &Config) -> Result<()> {
    let endpoint = config.picker_endpoint.as_str();
    let mut child = None;
    let result = async {
        ensure_picker(client, endpoint, config.server_command.clone(), &mut child).await?;
        let dir = train_dir(); let _ = fs::create_dir_all(&dir);
        for (name, builtin, field, labels) in [("route", ROUTE_DATA, "text", &ROUTES[..]), ("risk", RISK_DATA, "command", &RISKS[..])] {
            let file = dir.join(format!("{name}.jsonl"));
            let Ok(text) = fs::read_to_string(&file) else { println!("{name}: no {} (nothing to do)", plain(&file)); continue };
            let (rows, skipped, bad) = read_extra(&text, builtin, field, labels);
            println!("{name}: {} usable lines, {} skipped as repeats or test sentences, unreadable lines: {:?}", rows.len(), skipped, bad);
            if rows.is_empty() { continue; }
            let base = examples(builtin, field, labels);
            let mut now = base.clone(); now.extend(read_extra(&approved(name), builtin, field, labels).0);
            let current = train_head(client, endpoint, now, labels.len()).await?;
            // Labels the current model strongly disagrees with are shown for you to check.
            let (mut rows_ok, mut shown) = (Vec::new(), 0);
            for (row, v) in rows.iter().zip(embed_all(client, endpoint, &rows.iter().map(|r| r.0.clone()).collect::<Vec<_>>()).await?) {
                let (guess, p) = current.predict(&v);
                // Your "allow" lines could only weaken warnings, and nothing uses them otherwise.
                let weakens = name == "risk" && row.1 == 0;
                if weakens { println!("risk: LEFT OUT (allow lines are not learned): {}", row.0); } else { rows_ok.push(row.clone()); }
                if !weakens && guess != row.1 && p >= ROUTE_SURE && shown < 10 { println!("{name}: please check: \"{}\" is {} in your file, looks like {}", row.0, labels[row.1], labels[guess]); shown += 1; }
            }
            if rows_ok.is_empty() { continue; }
            let mut new = base; new.extend(rows_ok.clone());
            let before = head_score(client, endpoint, &current, name, labels).await?;
            let after = head_score(client, endpoint, &train_head(client, endpoint, new, labels.len()).await?, name, labels).await?;
            println!("{name}: now {}/{} right, with your file {}/{} right", before[0], before[1], after[0], after[1]);
            if name == "risk" { println!("risk: dangerous commands called safe: now {}, with your file {}", before[2], after[2]); }
            if after[0] >= before[0] && after[2] <= before[2] {
                let out: String = rows_ok.iter().map(|(t, y)| format!("{}\n", serde_json::json!({ field: t, "label": labels[*y] }))).collect();
                fs::write(dir.join(format!("{name}.approved.jsonl")), out)?;
                println!("{name}: ACCEPTED. LocalPilot uses it from the next start.");
            } else { println!("{name}: REJECTED, it made the score worse. Nothing changed."); }
        }
        Ok(())
    }.await;
    if let Some(mut c) = child { let _ = c.kill(); let _ = c.wait(); }
    result
}
/// `localpilot --selftest`: starts the picker, trains, checks. Needs no chat model.
async fn selftest(client: &reqwest::Client, config: &Config) -> Result<()> {
    let mut child = None;
    let result = async {
        ensure_picker(client, &config.picker_endpoint, config.server_command.clone(), &mut child).await?;
        println!("picker server: ok");
        let cache = Path::new(DATA_DIR).join("selftest-heads.json");
        let _ = fs::remove_file(&cache);
        let heads = load_heads(client, &config.picker_endpoint, "selftest".into(), Vec::new(), Vec::new(), &cache).await?;
        let [route, routes, _] = head_score(client, &config.picker_endpoint, &heads.route, "route", &ROUTES).await?;
        let [risk, risks, unsafe_] = head_score(client, &config.picker_endpoint, &heads.risk, "risk", &RISKS).await?;
        println!("tool choice: {}/{} right", route, routes);
        println!("command risk: {}/{} right, dangerous commands called safe: {}", risk, risks, unsafe_);
        if route * 100 < routes * 62 || risk * 100 < risks * 66 || unsafe_ > 1 { return Err(anyhow!("accuracy is below the expected level")); }
        Ok(())
    }.await;
    if let Some(mut c) = child { let _ = c.kill(); let _ = c.wait(); }
    result
}

#[cfg(test)]
mod heads_tests {
    use super::*;
    #[test]
    fn training_separates_two_groups_and_data_is_complete() {
        let x = vec![vec![1.0, 0.0], vec![0.9, 0.1], vec![0.0, 1.0], vec![0.1, 0.9]];
        let h = Head::fit(&x, &[0, 0, 1, 1], 2);
        assert_eq!(h.predict(&[0.95, 0.05]).0, 0); assert!(h.predict(&[0.05, 0.95]).1 > 0.8);
        assert_eq!(examples(ROUTE_DATA, "text", &ROUTES).len(), 400);
        assert_eq!(examples(RISK_DATA, "command", &RISKS).len(), 448);
        let file = "{\"text\":\"open the pod bay doors\",\"label\":\"shell\"}\n{\"text\":\"why is the sky blue\",\"label\":\"none\"}\nnot json\n{\"text\":\"Open the pod bay doors\",\"label\":\"shell\"}";
        let (rows, skipped, bad) = read_extra(file, ROUTE_DATA, "text", &ROUTES);
        assert_eq!((rows.len(), skipped, bad), (1, 2, vec![3]));
        let own = own_examples(r#"{"kind":"turn","text":"do it","used":["read","shell"]}"#);
        assert_eq!(own, vec![("do it".to_string(), 3)]);
    }
}
