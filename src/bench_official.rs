// ───────────────────────────── RULER and BFCL, following the official generators and checkers (both Apache-2.0) ─────────────────────────────
// RULER (NVIDIA): needle-in-a-haystack tasks on the "noise" and "needle" haystacks, and variable tracking. The essay
// tasks are left out because their text is not part of RULER's repository. Score: share of expected answers present.
// BFCL (Berkeley): simple, multiple and irrelevance categories, checked like its Python AST checker.

const RULER_PASS: f64 = 85.6; // the threshold RULER's authors use for "effective context length"
const NOISE: &str = "The grass is green. The sky is blue. The sun is yellow. Here we go. There and back again.";
const NIAH_TASKS: [&str; 3] = ["niah_single_1", "niah_multikey_2", "niah_multikey_3"];

struct Rng(u64);
impl Rng {
    fn next(&mut self, below: usize) -> usize { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((self.0 >> 33) as usize) % below.max(1) }
    fn word(&mut self) -> String {
        let adjectives = ["quiet", "amber", "brave", "clever", "distant", "eager", "frozen", "gentle", "hollow", "ivory", "jolly", "keen", "lively", "mellow", "narrow", "opaque", "proud", "rapid", "silent", "tidy", "urban", "vivid", "wooden", "young"];
        let nouns = ["anchor", "bridge", "candle", "desert", "engine", "forest", "garden", "harbor", "island", "jacket", "kettle", "ladder", "marble", "needle", "orchard", "pencil", "quarry", "ribbon", "saddle", "tunnel", "umbrella", "valley", "window", "yard"];
        format!("{}-{}", adjectives[self.next(adjectives.len())], nouns[self.next(nouns.len())])
    }
    fn number(&mut self) -> String { (1_000_000 + self.next(9_000_000)).to_string() }
    fn uuid(&mut self) -> String {
        let mut hex = |n: usize| (0..n).map(|_| char::from_digit(self.next(16) as u32, 16).unwrap_or('0')).collect::<String>();
        format!("{}-{}-4{}-a{}-{}", hex(8), hex(4), hex(3), hex(3), hex(12))
    }
}
fn needle(kind: &str, key: &str, value: &str) -> String { format!("One of the special magic {} for {} is: {}.", kind, key, value) }
/// One filler line of a task, used to size the text.
fn niah_filler(task: &str, rng: &mut Rng) -> String {
    match task {
        "niah_multikey_2" => { let (k, v) = (rng.word(), rng.number()); needle("numbers", &k, &v) }
        "niah_multikey_3" => { let (k, v) = (rng.uuid(), rng.uuid()); needle("uuids", &k, &v) }
        _ => NOISE.to_string(),
    }
}
/// Prompt and expected value, with `lines` filler lines.
fn niah_case(task: &str, lines: usize, seed: u64) -> (String, String) {
    let mut rng = Rng(seed);
    let uuids = task == "niah_multikey_3";
    let (key, value) = if uuids { (rng.uuid(), rng.uuid()) } else { (rng.word(), rng.number()) };
    let (kind, one) = if uuids { ("uuids", "uuid") } else { ("numbers", "number") };
    let mut text: Vec<String> = (0..lines.max(1)).map(|_| niah_filler(task, &mut rng)).collect();
    let at = rng.next(text.len() + 1);
    text.insert(at, needle(kind, &key, &value));
    let prompt = format!("A special magic {one} is hidden within the following text. Make sure to memorize it. I will quiz you about the {one} afterwards.\n{}\nWhat is the special magic {one} for {key} mentioned in the provided text? The special magic {one} for {key} mentioned in the provided text is", text.join("\n"));
    (prompt, value)
}
/// RULER variable tracking: one chain of four hops in noise. Returns the prompt and the five expected names.
fn vt_case(lines: usize, seed: u64) -> (String, Vec<String>) {
    let mut rng = Rng(seed);
    let mut names: Vec<String> = Vec::new();
    while names.len() < 5 {
        let name: String = (0..5).map(|_| (b'A' + rng.next(26) as u8) as char).collect();
        if !names.contains(&name) { names.push(name); }
    }
    let value = (10_000 + rng.next(89_999)).to_string();
    let mut text = vec![NOISE.to_string(); lines.max(5)];
    let mut places: Vec<usize> = Vec::new();
    while places.len() < 5 { let p = rng.next(text.len()); if !places.contains(&p) { places.push(p); } }
    places.sort_unstable();
    for (i, place) in places.iter().enumerate() {
        let line = if i == 0 { format!("VAR {} = {}", names[0], value) } else { format!("VAR {} = VAR {} ", names[i], names[i - 1]) };
        text.insert(place + i, line);
    }
    let prompt = format!("Memorize and track the chain(s) of variable assignment hidden in the following text.\n\n{}\nQuestion: Find all variables that are assigned the value {value} in the text above. Answer: According to the chain(s) of variable assignment in the text above, 5 variables are assigned the value {value}, they are: ", text.join("\n"));
    (prompt, names)
}
/// RULER's string_match_all for one sample: how many expected strings appear, ignoring case.
fn matched(reply: &str, expected: &[String]) -> usize { let reply = reply.to_lowercase(); expected.iter().filter(|e| reply.contains(&e.to_lowercase())).count() }

struct FnCase { id: String, messages: Vec<(String, String)>, functions: Vec<Value>, truth: Vec<Value> }
fn bfcl_cases(questions: &str, answers: &str) -> Vec<FnCase> {
    let truth: std::collections::HashMap<String, Vec<Value>> = answers.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|v| Some((v["id"].as_str()?.to_string(), v["ground_truth"].as_array()?.clone()))).collect();
    let mut cases: Vec<FnCase> = questions.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|v| {
        let id = v["id"].as_str()?.to_string();
        let messages = v["question"].get(0)?.as_array()?.iter().filter_map(|m| Some((m["role"].as_str()?.to_string(), m["content"].as_str()?.to_string()))).collect();
        Some(FnCase { truth: truth.get(&id).cloned().unwrap_or_default(), messages, functions: v["function"].as_array()?.clone(), id })
    }).collect();
    cases.sort_by_key(|c| scramble(c.id.bytes().fold(0u64, |a, b| a.wrapping_mul(131).wrapping_add(b as u64))));
    cases
}
fn open_type(name: &str) -> &'static str {
    match name { "integer" | "byte" | "short" | "long" | "Bigint" => "integer", "number" | "float" | "double" => "number", "boolean" | "bool" => "boolean",
        "array" | "list" | "tuple" | "ArrayList" | "Array" | "Queue" | "Stack" => "array", "dict" | "object" | "HashMap" | "Hashtable" => "object", _ => "string" }
}
fn to_open_schema(schema: &mut Value) {
    let Some(map) = schema.as_object_mut() else { return };
    let original = map.get("type").and_then(Value::as_str).unwrap_or("string").to_string();
    map.insert("type".into(), open_type(&original).into());
    if original == "float" {
        let text = format!("{} This is a float type value.", map.get("description").and_then(Value::as_str).unwrap_or(""));
        map.insert("format".into(), "float".into()); map.insert("description".into(), text.into());
    }
    if let Some(props) = map.get_mut("properties").and_then(Value::as_object_mut) { for p in props.values_mut() { to_open_schema(p); } }
    if let Some(items) = map.get_mut("items") { to_open_schema(items); }
}
fn open_name(name: &str) -> String { name.replace('.', "_") }
/// The official conversion to OpenAI-style tools.
fn bfcl_tools(functions: &[Value]) -> Vec<Value> {
    functions.iter().map(|f| {
        let mut f = f.clone();
        f["name"] = open_name(f["name"].as_str().unwrap_or("")).into();
        to_open_schema(&mut f["parameters"]);
        f["parameters"]["type"] = "object".into();
        json!({"type": "function", "function": f})
    }).collect()
}
/// The Python type a value of the given declared type must have.
fn python_type(declared: &str) -> &'static str {
    match declared { "integer" => "int", "float" => "float", "boolean" => "bool", "array" | "tuple" => "list", "dict" => "dict", _ => "str" }
}
fn type_of(v: &Value) -> &'static str {
    match v { Value::String(_) => "str", Value::Bool(_) => "bool", Value::Array(_) => "list", Value::Object(_) => "dict", Value::Null => "none", Value::Number(n) => if n.is_f64() { "float" } else { "int" } }
}
/// Python equality: 5 == 5.0, at any depth.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))),
        _ => a == b,
    }
}
fn standard(s: &str) -> String { s.chars().filter(|c| !" ,./-_*^".contains(*c)).collect::<String>().to_lowercase().replace('\'', "\"") }
fn standard_value(v: &Value) -> Value { match v { Value::String(s) => standard(s).into(), other => other.clone() } }
fn possible_type(answers: &[Value]) -> Option<&'static str> { answers.iter().find(|a| a.as_str() != Some("")).map(type_of) }
/// (accepted, accepted only because it has the type used by the answers instead of the declared one)
fn type_check(value: &Value, answers: &[Value], expected: &str, nested: Option<&str>) -> (bool, bool) {
    let possible = possible_type(answers);
    let variable = possible.is_some_and(|p| p != expected);
    if type_of(value) == expected {
        let Some(nested) = nested else { return (true, variable) };
        let items = value.as_array().cloned().unwrap_or_default();
        if answers.iter().any(|a| a.as_array().map_or(true, |list| items.iter().all(|i| type_check(i, list, nested, None).0))) { return (true, variable); }
    }
    if possible == Some(type_of(value)) { return (true, true); }
    (false, variable)
}
fn dict_ok(value: &Value, answers: &[Value]) -> bool {
    let Some(value) = value.as_object() else { return false };
    answers.iter().filter_map(Value::as_object).any(|answer| {
        value.iter().all(|(k, v)| answer.get(k).and_then(Value::as_array).is_some_and(|allowed| { let v = standard_value(v); allowed.iter().any(|a| same(&standard_value(a), &v)) }))
            && answer.iter().all(|(k, allowed)| value.contains_key(k) || allowed.as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some(""))))
    })
}
fn argument_ok(value: &Value, details: &Value, answers: &[Value]) -> bool {
    let declared = details["type"].as_str().unwrap_or("string");
    let expected = python_type(declared);
    let nested = if expected == "list" { details["items"]["type"].as_str().map(python_type) } else { None };
    let value = match value.as_i64() { Some(i) if declared == "float" => json!(i as f64), _ => value.clone() };
    let (ok, variable) = type_check(&value, answers, expected, nested);
    if !ok { return false; }
    if !variable {
        if expected == "dict" { return dict_ok(&value, answers); }
        if expected == "list" && nested == Some("dict") {
            let got = value.as_array().cloned().unwrap_or_default();
            return answers.iter().filter_map(Value::as_array).any(|a| a.len() == got.len() && got.iter().zip(a).all(|(g, a)| dict_ok(g, std::slice::from_ref(a))));
        }
        if expected == "str" { return value.as_str().is_some_and(|s| { let s = standard(s); answers.iter().any(|a| a.as_str().is_some_and(|a| standard(a) == s)) }); }
        if expected == "list" {
            let tidy = |list: &Value| Value::Array(list.as_array().map(|l| l.iter().map(standard_value).collect()).unwrap_or_default());
            let got = tidy(&value);
            return answers.iter().any(|a| same(&tidy(a), &got));
        }
    }
    answers.iter().any(|a| same(a, &value))
}
/// None when the calls are right for this case; otherwise what was wrong.
fn bfcl_check(case: &FnCase, irrelevant: bool, calls: &[(String, String)]) -> Option<&'static str> {
    if irrelevant { return if calls.is_empty() { None } else { Some("called when nothing fits") }; }
    if calls.len() != 1 { return Some("wrong number of calls"); }
    let Some((wanted, expected)) = case.truth.first().and_then(Value::as_object).and_then(|o| o.iter().next()) else { return Some("no answer on file") };
    let Some(function) = case.functions.iter().find(|f| f["name"].as_str() == Some(wanted)) else { return Some("no answer on file") };
    if calls[0].0 != open_name(wanted) { return Some("wrong function"); }
    let Ok(args) = serde_json::from_str::<Value>(&calls[0].1) else { return Some("arguments are not JSON") };
    let Some(args) = args.as_object() else { return Some("arguments are not JSON") };
    let Some(expected) = expected.as_object() else { return Some("no answer on file") };
    let details = &function["parameters"]["properties"];
    if function["parameters"]["required"].as_array().is_some_and(|r| r.iter().filter_map(Value::as_str).any(|p| !args.contains_key(p))) { return Some("missing a required argument"); }
    for (name, value) in args {
        let Some(answers) = expected.get(name).and_then(Value::as_array).filter(|_| details.get(name).is_some()) else { return Some("unexpected argument") };
        if !argument_ok(value, &details[name], answers) { return Some("wrong argument value or type"); }
    }
    if expected.iter().any(|(name, answers)| !args.contains_key(name) && !answers.as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some("")))) { return Some("left out a needed argument"); }
    None
}

#[cfg(test)]
mod official_tests {
    use super::*;
    #[test]
    fn ruler_cases_contain_their_answers() {
        for (i, task) in NIAH_TASKS.iter().enumerate() {
            let (prompt, value) = niah_case(task, 20, i as u64 + 1);
            assert!(prompt.contains(&format!("is: {}.", value)) && prompt.ends_with("in the provided text is"));
        }
        let (prompt, names) = vt_case(50, 9);
        assert!(names.iter().all(|n| prompt.contains(&format!("VAR {} = ", n))));
        assert_eq!(matched(&names.join(", ").to_lowercase(), &names), 5);
        assert_eq!(matched(&names[0], &names), 1);
    }
    #[test]
    fn tool_calls_are_checked_like_bfcl() {
        let q = r#"{"id":"simple_0","question":[[{"role":"user","content":"area"}]],"function":[{"name":"geo.area","parameters":{"type":"dict","properties":{"base":{"type":"float"},"unit":{"type":"string"},"tags":{"type":"array","items":{"type":"string"}}},"required":["base"]}}]}"#;
        let a = r#"{"id":"simple_0","ground_truth":[{"geo.area":{"base":[10],"unit":["cm",""],"tags":[["A b"],""]}}]}"#;
        let case = &bfcl_cases(q, a)[0];
        let tools = bfcl_tools(&case.functions);
        assert_eq!(tools[0]["function"]["name"], "geo_area");
        assert_eq!(tools[0]["function"]["parameters"]["properties"]["base"]["type"], "number");
        let run = |args: &str| bfcl_check(case, false, &[("geo_area".into(), args.into())]);
        assert_eq!(run(r#"{"base":10}"#), None);
        assert_eq!(run(r#"{"base":10.0,"unit":"C M","tags":["ab"]}"#), None);
        assert_eq!(run(r#"{"base":11}"#), Some("wrong argument value or type"));
        assert_eq!(run(r#"{}"#), Some("missing a required argument"));
        assert_eq!(run(r#"{"base":10,"x":1}"#), Some("unexpected argument"));
        assert_eq!(bfcl_check(case, true, &[]), None);
    }
    /// Compares with the official Python checker when BENCH_BFCL names a file of calls.
    #[test]
    fn calls_for_comparison() {
        let Ok(path) = std::env::var("BENCH_BFCL") else { return };
        let out: Vec<String> = fs::read_to_string(&path).unwrap().lines().map(|l| {
            let v: Value = serde_json::from_str(l).unwrap();
            let case = FnCase { id: String::new(), messages: vec![], functions: v["functions"].as_array().unwrap().clone(), truth: v["truth"].as_array().unwrap().clone() };
            let calls: Vec<(String, String)> = v["calls"].as_array().unwrap().iter().map(|c| (c[0].as_str().unwrap().into(), c[1].to_string())).collect();
            bfcl_check(&case, false, &calls).is_none().to_string()
        }).collect();
        fs::write(path + ".rust", out.join("\n")).unwrap();
    }
}
