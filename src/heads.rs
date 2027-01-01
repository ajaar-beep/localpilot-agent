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
/// Loads the heads from `cache` when `key` matches, otherwise trains them and saves them there.
async fn load_heads(client: &reqwest::Client, endpoint: &str, key: String, own: Vec<(String, usize)>, cache: &Path) -> Result<Heads> {
    if let Some(h) = fs::read_to_string(cache).ok().and_then(|s| serde_json::from_str::<Heads>(&s).ok()) { if h.key == key { return Ok(h); } }
    let mut route = examples(ROUTE_DATA, "text", &ROUTES); route.extend(own);
    let heads = Heads { key, route: train_head(client, endpoint, route, ROUTES.len()).await?, risk: train_head(client, endpoint, examples(RISK_DATA, "command", &RISKS), RISKS.len()).await? };
    let _ = cache.parent().map(fs::create_dir_all);
    let _ = fs::write(cache, serde_json::to_string(&heads)?);
    Ok(heads)
}
/// Right answers on sentences the heads never saw: (route right, route total, risk right, risk total, dangerous called safe).
async fn check_heads(client: &reqwest::Client, endpoint: &str, heads: &Heads) -> Result<[usize; 5]> {
    let data: Value = serde_json::from_str(CHECK_DATA)?;
    let mut score = [0usize; 5];
    for (part, head, labels, at) in [("route", &heads.route, &ROUTES[..], 0), ("risk", &heads.risk, &RISKS[..], 2)] {
        for (want, label) in labels.iter().enumerate() {
            let texts: Vec<String> = data[part][*label].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect();
            for v in embed_all(client, endpoint, &texts).await? {
                let got = head.predict(&v).0;
                score[at] += (got == want) as usize; score[at + 1] += 1;
                if part == "risk" && *label == "deny" && got == 0 { score[4] += 1; }
            }
        }
    }
    Ok(score)
}
/// `localpilot --selftest`: starts the picker, trains, checks. Needs no chat model.
async fn selftest(client: &reqwest::Client, config: &Config) -> Result<()> {
    let mut child = None;
    let result = async {
        ensure_picker(client, &config.picker_endpoint, config.server_command.clone(), &mut child).await?;
        println!("picker server: ok");
        let cache = Path::new(DATA_DIR).join("selftest-heads.json");
        let _ = fs::remove_file(&cache);
        let heads = load_heads(client, &config.picker_endpoint, "selftest".into(), Vec::new(), &cache).await?;
        let [route, routes, risk, risks, unsafe_] = check_heads(client, &config.picker_endpoint, &heads).await?;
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
        let own = own_examples(r#"{"kind":"turn","text":"do it","used":["read","shell"]}"#);
        assert_eq!(own, vec![("do it".to_string(), 3)]);
    }
}
