// ───────────────────────────── IFEval checks, ported from Google's instruction_following_eval (Apache-2.0) ─────────────────────────────
// Differences from the original: sentences and "English" are detected by simple rules (the original uses the
// nltk punkt model and langdetect), and prompts that require a particular language are left out.

fn rx(pattern: &str) -> Option<regex::Regex> { regex::Regex::new(pattern).ok() }
fn count_matches(pattern: &str, text: &str) -> usize { rx(pattern).map_or(0, |r| r.find_iter(text).count()) }
fn keyword_count(word: &str, text: &str) -> usize {
    rx(&format!("(?i){}", word)).or_else(|| rx(&format!("(?i){}", regex::escape(word)))).map_or(0, |r| r.find_iter(text).count())
}
/// Sentence count close to nltk punkt: an end mark followed by space, except after common abbreviations.
fn count_sentences(text: &str) -> usize {
    let chars: Vec<char> = text.trim().chars().collect();
    let (mut count, mut start) = (0, 0);
    let mut i = 0;
    while i < chars.len() {
        if matches!(chars[i], '.' | '!' | '?') {
            let mut j = i + 1;
            while j < chars.len() && matches!(chars[j], '.' | '!' | '?' | '"' | '\'' | ')' | ']' | '*' | '”') { j += 1; }
            let ellipsis = chars[i] == '.' && chars.get(i + 1) == Some(&'.');
            if !ellipsis && (j >= chars.len() || chars[j].is_whitespace()) {
                let word: String = chars[start..i].iter().rev().take_while(|c| !c.is_whitespace()).collect::<String>().chars().rev().collect::<String>().to_lowercase();
                let abbreviation = chars[i] == '.' && (["mr", "mrs", "ms", "dr", "st", "vs", "jr", "sr", "u.s", "a.m", "p.m"].contains(&word.trim_start_matches('(')) || (word.len() == 1 && word.chars().all(char::is_alphabetic)));
                if !abbreviation { count += 1; start = j; }
            }
            i = j;
        } else { i += 1; }
    }
    if chars[start.min(chars.len())..].iter().any(|c| !c.is_whitespace()) { count += 1; }
    count
}
fn looks_english(text: &str) -> bool {
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    let latin = text.chars().filter(char::is_ascii_alphabetic).count();
    letters > 0 && latin * 10 >= letters * 9 && count_matches(r"(?i)\b(the|and|a|an|of|to|is|in|you|it|for|i|we|at|by|on|this|that|with|he|she|they|are|was|be|not|my|your|here)\b", text) > 0
}
fn all_case(text: &str, upper: bool) -> bool {
    let mut cased = false;
    for c in text.chars() {
        let (u, l) = (c.is_uppercase(), c.is_lowercase());
        if (upper && l) || (!upper && u) { return false; }
        cased |= u || l;
    }
    cased
}
/// Whether `value` follows one official instruction; None for a kind this port does not check.
fn follows(id: &str, args: &Value, value: &str) -> Option<bool> {
    let int = |k: &str| args[k].as_u64().unwrap_or(0) as usize;
    let text = |k: &str| args[k].as_str().unwrap_or("").to_string();
    let list = |k: &str| args[k].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect::<Vec<_>>()).unwrap_or_default();
    let against = |found: usize, relation: &str, limit: usize| if relation == "less than" { found < limit } else { found >= limit };
    Some(match id.split(':').nth(1)? {
        "no_comma" => !value.contains(','),
        "number_highlighted_sections" => {
            let single = rx(r"\*[^\n\*]*\*")?.find_iter(value).filter(|m| !m.as_str().trim_matches('*').trim().is_empty()).count();
            let double = rx(r"\*\*[^\n\*]*\*\*")?.find_iter(value).filter(|m| !m.as_str().trim_matches('*').trim().is_empty()).count();
            single + double >= int("num_highlights")
        }
        "number_words" => against(count_matches(r"\w+", value), &text("relation"), int("num_words")),
        "number_placeholders" => count_matches(r"\[.*?\]", value) >= int("num_placeholders"),
        "repeat_prompt" => value.trim().to_lowercase().starts_with(&text("prompt_to_repeat").trim().to_lowercase()),
        "title" => rx(r"<<[^\n]+>>")?.find_iter(value).any(|m| !m.as_str().trim_start_matches('<').trim_end_matches('>').trim().is_empty()),
        "english_lowercase" => all_case(value, false) && looks_english(value),
        "english_capital" => all_case(value, true) && looks_english(value),
        "number_bullet_lists" => count_matches(r"(?m)^\s*\*[^\*].*$", value) + count_matches(r"(?m)^\s*-.*$", value) == int("num_bullets"),
        "multiple_sections" => rx(&format!(r"\s?{}\s?\d+\s?", regex::escape(text("section_spliter").trim())))?.split(value).count() - 1 >= int("num_sections"),
        "capital_word_frequency" => against(rx(r"(?:\w\.){2,}\w?|\w+")?.find_iter(value).filter(|m| all_case(m.as_str(), true)).count(), &text("capital_relation"), int("capital_frequency")),
        "quotation" => { let v = value.trim(); v.chars().count() > 1 && v.starts_with('"') && v.ends_with('"') }
        "existence" => list("keywords").iter().all(|w| keyword_count(w, value) > 0),
        "json_format" => {
            let v = value.trim();
            let v = v.strip_prefix("```json").or_else(|| v.strip_prefix("```Json")).or_else(|| v.strip_prefix("```JSON")).or_else(|| v.strip_prefix("```")).unwrap_or(v);
            serde_json::from_str::<Value>(v.strip_suffix("```").unwrap_or(v).trim()).is_ok()
        }
        "number_paragraphs" => {
            let parts: Vec<&str> = rx(r"\s?\*\*\*\s?")?.split(value).collect();
            let mut n = parts.len();
            for (i, p) in parts.iter().enumerate() {
                if p.trim().is_empty() { if i == 0 || i == parts.len() - 1 { n = n.saturating_sub(1); } else { return Some(false); } }
            }
            n == int("num_paragraphs")
        }
        "two_responses" => {
            let parts: Vec<&str> = value.split("******").collect();
            let mut real = Vec::new();
            for (i, p) in parts.iter().enumerate() {
                if p.trim().is_empty() { if i != 0 && i != parts.len() - 1 { return Some(false); } } else { real.push(p.trim()); }
            }
            real.len() == 2 && real[0] != real[1]
        }
        "letter_frequency" => { let letter = text("letter").to_lowercase().chars().next()?; against(value.to_lowercase().chars().filter(|c| *c == letter).count(), &text("let_relation"), int("let_frequency")) }
        "end_checker" => value.trim().trim_matches('"').to_lowercase().ends_with(&text("end_phrase").trim().to_lowercase()),
        "forbidden_words" => list("forbidden_words").iter().all(|w| keyword_count(&format!(r"\b{}\b", w), value) == 0),
        "frequency" => against(keyword_count(text("keyword").trim(), value), &text("relation"), int("frequency")),
        "number_sentences" => against(count_sentences(value), &text("relation"), int("num_sentences")),
        "postscript" => {
            let pattern = if text("postscript_marker").trim() == "P.P.S" { r"(?m)\s*p\.\s?p\.\s?s.*$" } else { r"(?m)\s*p\.\s?s\..*$" };
            count_matches(pattern, &value.to_lowercase()) > 0
        }
        "nth_paragraph_first_word" => {
            let parts: Vec<&str> = value.split("\n\n").collect();
            let n = parts.len() - parts.iter().filter(|p| p.trim().is_empty()).count();
            let nth = int("nth_paragraph");
            if nth == 0 || nth > n { return Some(false); }
            let Some(word) = parts[nth - 1].split_whitespace().next() else { return Some(false) };
            let word: String = word.trim_start_matches('\'').trim_start_matches('"').chars().take_while(|c| !".,?!'\"".contains(*c)).collect();
            n == int("num_paragraphs") && word.to_lowercase() == text("first_word").to_lowercase()
        }
        "constrained_response" => ["My answer is yes.", "My answer is no.", "My answer is maybe."].iter().any(|r| value.contains(r)),
        _ => return None,
    })
}
/// The official "loose" score also accepts the reply without asterisks, or without its first or last line.
fn follows_loose(id: &str, args: &Value, reply: &str) -> bool {
    let lines: Vec<&str> = reply.split('\n').collect();
    let n = lines.len();
    let cut = |from: usize, to: usize| if from < to { lines[from..to].join("\n").trim().to_string() } else { String::new() };
    let mut forms = vec![reply.to_string(), cut(1, n), cut(0, n.saturating_sub(1)), cut(1, n.saturating_sub(1))];
    forms.extend(forms.clone().iter().map(|f| f.replace('*', "")));
    forms.iter().any(|f| !f.trim().is_empty() && follows(id, args, f) == Some(true))
}
struct IfCase { key: u64, prompt: String, ids: Vec<String>, args: Vec<Value> }
/// Official prompts that this port can check, in a fixed mixed order so larger runs contain the smaller ones.
fn ifeval_cases(data: &str) -> Vec<IfCase> {
    let mut cases: Vec<IfCase> = data.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|v| {
        let ids: Vec<String> = v["instruction_id_list"].as_array()?.iter().filter_map(|i| i.as_str().map(str::to_string)).collect();
        if ids.iter().any(|i| i.starts_with("language:")) { return None; }
        Some(IfCase { key: v["key"].as_u64()?, prompt: v["prompt"].as_str()?.to_string(), ids, args: v["kwargs"].as_array()?.clone() })
    }).collect();
    cases.sort_by_key(|c| scramble(c.key));
    cases
}

#[cfg(test)]
mod ifeval_tests {
    use super::*;
    #[test]
    fn official_checks_behave_like_the_original() {
        let ok = |id: &str, args: Value, v: &str| follows(id, &args, v).unwrap();
        assert!(ok("punctuation:no_comma", json!({}), "no commas here"));
        assert!(ok("length_constraints:number_words", json!({"num_words": 3, "relation": "at least"}), "one two-three"));
        assert!(ok("detectable_format:number_bullet_lists", json!({"num_bullets": 2}), "* a\n- b\n**not a bullet**"));
        assert!(ok("length_constraints:number_paragraphs", json!({"num_paragraphs": 2}), "a\n***\nb"));
        assert!(ok("combination:two_responses", json!({}), "a\n******\nb"));
        assert!(ok("change_case:english_capital", json!({}), "THE CAT IS IN THE BOX."));
        assert!(!ok("change_case:english_lowercase", json!({}), "The cat"));
        assert!(ok("detectable_format:json_format", json!({}), "```json\n{\"a\": 1}\n```"));
        assert!(ok("length_constraints:nth_paragraph_first_word", json!({"num_paragraphs": 2, "nth_paragraph": 2, "first_word": "elm"}), "x\n\n\"Elm, trees"));
        assert!(ok("length_constraints:number_sentences", json!({"num_sentences": 3, "relation": "less than"}), "Dr. Lee came. He left!"));
        assert!(ok("keywords:forbidden_words", json!({"forbidden_words": ["run"]}), "running is fine"));
        assert!(follows("keywords:unknown_kind", &json!({}), "x").is_none());
        assert!(follows_loose("startend:quotation", &json!({}), "Sure:\n\"quoted\""));
    }
    /// Compares with the official Python checker when BENCH_DIFF names a file of cases.
    #[test]
    fn verdicts_for_comparison() {
        let Ok(path) = std::env::var("BENCH_DIFF") else { return };
        let out: Vec<String> = fs::read_to_string(&path).unwrap().lines().map(|l| {
            let v: Value = serde_json::from_str(l).unwrap();
            let reply = v["response"].as_str().unwrap();
            (!reply.trim().is_empty() && follows(v["id"].as_str().unwrap(), &v["args"], reply) == Some(true)).to_string()
        }).collect();
        fs::write(path + ".rust", out.join("\n")).unwrap();
    }
}
