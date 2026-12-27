//! Small, dependency-light output and tool-call validation helpers.
//!
//! This module intentionally uses only the Rust standard library and serde_json.

#![forbid(unsafe_code)]

use serde_json::Value;

/// Remove ANSI CSI/OSC escape sequences and terminal control characters.
/// CRLF and lone CR are normalized to LF. LF and TAB are retained.
pub fn strip(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == 0x1b {
            match bytes.get(i + 1).copied() {
                Some(b'[') => {
                    i += 2;
                    while i < bytes.len() {
                        let b = bytes[i];
                        i += 1;
                        if (0x40..=0x7e).contains(&b) {
                            break;
                        }
                    }
                    continue;
                }
                Some(b']') => {
                    i += 2;
                    while i < bytes.len() {
                        if bytes[i] == 0x07 {
                            i += 1;
                            break;
                        }
                        if bytes[i] == 0x1b && bytes.get(i + 1) == Some(&b'\\') {
                            i += 2;
                            break;
                        }
                        i += 1;
                    }
                    continue;
                }
                _ => {
                    i += 1;
                    continue;
                }
            }
        }

        let ch = s[i..].chars().next().expect("valid UTF-8 boundary");
        i += ch.len_utf8();

        if ch == '\r' {
            if bytes.get(i) == Some(&b'\n') {
                i += 1;
            }
            out.push('\n');
        } else if ch == '\n' || ch == '\t' {
            out.push(ch);
        } else if !ch.is_control() {
            out.push(ch);
        }
    }
    out
}

/// Return true when the first 8192 bytes look like binary data.
pub fn looks_binary(b: &[u8]) -> bool {
    let sample = &b[..b.len().min(8192)];
    if sample.iter().any(|&byte| byte == 0) {
        return true;
    }
    if sample.is_empty() {
        return false;
    }

    let controls = sample
        .iter()
        .filter(|&&byte| {
            byte != b'\n'
                && byte != b'\r'
                && byte != b'\t'
                && byte != 0x1b
                && (byte < 0x20 || byte == 0x7f)
        })
        .count();
    controls * 10 > sample.len()
}

/// Parse and validate tool-call arguments against a strict JSON-schema subset.
/// Supported features: properties, required, and property type (string or union).
pub fn check_call(args: &str, schema: &Value) -> Result<Value, String> {
    let value: Value =
        serde_json::from_str(args).map_err(|e| format!("invalid JSON arguments: {e}"))?;
    let object = value
        .as_object()
        .ok_or_else(|| "arguments must be a JSON object".to_string())?;
    let properties = schema
        .get("properties")
        .and_then(Value::as_object)
        .ok_or_else(|| "schema must contain an object-valued 'properties'".to_string())?;

    if let Some(required) = schema.get("required") {
        let required = required
            .as_array()
            .ok_or_else(|| "schema 'required' must be an array".to_string())?;
        for name in required {
            let name = name
                .as_str()
                .ok_or_else(|| "schema required entries must be strings".to_string())?;
            if !object.contains_key(name) {
                return Err(format!("missing required property '{name}'"));
            }
        }
    }

    for (name, value) in object {
        let property_schema = properties
            .get(name)
            .ok_or_else(|| format!("unknown property '{name}'"))?;
        validate_type(name, value, property_schema)?;
    }
    Ok(value)
}

fn validate_type(name: &str, value: &Value, schema: &Value) -> Result<(), String> {
    let type_value = schema
        .get("type")
        .ok_or_else(|| format!("schema for '{name}' has no type"))?;
    let matches = if let Some(expected) = type_value.as_str() {
        matches_json_type(value, expected)
    } else if let Some(types) = type_value.as_array() {
        types.iter().any(|kind| {
            kind.as_str()
                .is_some_and(|expected| matches_json_type(value, expected))
        })
    } else {
        return Err(format!("schema type for '{name}' must be a string or array"));
    };

    if matches {
        Ok(())
    } else {
        Err(format!(
            "property '{name}' has the wrong type (expected {}, got {})",
            type_description(type_value),
            json_type(value)
        ))
    }
}

fn matches_json_type(value: &Value, expected: &str) -> bool {
    match expected {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "number" => value.is_number(),
        "integer" => value.as_i64().is_some() || value.as_u64().is_some(),
        _ => false,
    }
}

fn json_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn type_description(value: &Value) -> String {
    if let Some(s) = value.as_str() {
        s.to_string()
    } else if let Some(types) = value.as_array() {
        types.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" or ")
    } else {
        "a valid JSON type".to_string()
    }
}

/// Losslessly split UTF-8 text into chunks no larger than max_bytes.
/// max_bytes must be at least four bytes.
pub fn chunks(text: &str, max_bytes: usize) -> Vec<String> {
    assert!(max_bytes >= 4, "max_bytes must be at least 4");
    if text.is_empty() {
        return Vec::new();
    }

    let mut result = Vec::new();
    let mut start = 0;
    while start < text.len() {
        if text.len() - start <= max_bytes {
            result.push(text[start..].to_string());
            break;
        }

        let limit = start + max_bytes;
        let mut char_end = start;
        for (offset, ch) in text[start..].char_indices() {
            let end = start + offset + ch.len_utf8();
            if end > limit {
                break;
            }
            char_end = end;
        }
        let window = &text[start..char_end];
        let blank_boundary = window
            .match_indices("\n\n")
            .map(|(i, matched)| start + i + matched.len())
            .last();
        let line_boundary = window
            .match_indices('\n')
            .map(|(i, matched)| start + i + matched.len())
            .last();
        let end = blank_boundary.or(line_boundary).unwrap_or(char_end);
        result.push(text[start..end].to_string());
        start = end;
    }
    result
}

/// Wrap a result body in the gatekeeper's line-oriented envelope.
pub fn envelope(source: &str, ok: bool, part: usize, parts: usize, body: &str) -> String {
    format!(
        "[result source={} ok={} part={}/{}]\n{}\n[end result]",
        source,
        if ok { "true" } else { "false" },
        part,
        parts,
        body
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn strip_removes_csi_osc_and_controls() {
        let input = "A\x1b[31mred\x1b[0m B\x1b]0;title\x07!\x01\tX\r\nY\rZ";
        assert_eq!(strip(input), "Ared B!\tX\nY\nZ");
        assert_eq!(strip("a\x1b]title\x1b\\b"), "ab");
    }

    #[test]
    fn strip_handles_unicode_and_malformed_escape() {
        assert_eq!(strip("é\x1bX中\u{7f}"), "éX中");
    }

    #[test]
    fn binary_detection_uses_strict_threshold_and_sample_limit() {
        assert!(!looks_binary(b"plain text\nwith tabs\t"));
        assert!(looks_binary(b"abc\0def"));
        let ten_percent = [vec![1; 10], vec![b'a'; 90]].concat();
        let over_ten_percent = [vec![1; 11], vec![b'a'; 89]].concat();
        assert!(!looks_binary(&ten_percent));
        assert!(looks_binary(&over_ten_percent));
        let mut beyond_sample = vec![b'a'; 8192];
        beyond_sample.extend_from_slice(&[0, 0]);
        assert!(!looks_binary(&beyond_sample));
    }

    #[test]
    fn check_call_accepts_matching_object() {
        let schema = json!({
            "type": "object",
            "properties": {
                "name": {"type": "string"},
                "count": {"type": "integer"},
                "enabled": {"type": "boolean"}
            },
            "required": ["name", "count"]
        });
        let value = check_call(r#"{"name":"test","count":3,"enabled":true}"#, &schema).unwrap();
        assert_eq!(value["count"], 3);
    }

    #[test]
    fn check_call_rejects_non_object_missing_wrong_and_unknown() {
        let schema = json!({
            "properties": {"name": {"type": "string"}},
            "required": ["name"]
        });
        assert!(check_call("[]", &schema).is_err());
        assert!(check_call("{}", &schema).unwrap_err().contains("missing"));
        assert!(check_call(r#"{"name":2}"#, &schema).unwrap_err().contains("wrong type"));
        assert!(check_call(r#"{"name":"x","extra":1}"#, &schema)
            .unwrap_err()
            .contains("unknown"));
        assert!(check_call("{", &schema).is_err());
    }

    #[test]
    fn check_call_supports_type_union() {
        let schema = json!({"properties":{"value":{"type":["string","null"]}}});
        assert!(check_call(r#"{"value":null}"#, &schema).is_ok());
        assert!(check_call(r#"{"value":1}"#, &schema).is_err());
    }

    #[test]
    fn chunks_are_bounded_lossless_and_prefer_boundaries() {
        let input = "first line\nsecond line\n\nthird line\nfourth line";
        let pieces = chunks(input, 18);
        assert!(pieces.iter().all(|part| part.len() <= 18));
        assert_eq!(pieces.concat(), input);
        assert!(pieces[0].ends_with("\n\n") || pieces[0].ends_with('\n'));
    }

    #[test]
    fn chunks_split_long_lines_on_utf8_boundaries() {
        let input = "abcdefghijéklmnop";
        let pieces = chunks(input, 4);
        assert!(pieces.iter().all(|part| part.len() <= 4));
        assert_eq!(pieces.concat(), input);
        assert!(pieces.iter().all(|part| std::str::from_utf8(part.as_bytes()).is_ok()));
        assert!(chunks("", 4).is_empty());
    }

    #[test]
    fn envelope_has_exact_line_structure() {
        assert_eq!(
            envelope("tool", true, 2, 3, "hello\nworld"),
            "[result source=tool ok=true part=2/3]\nhello\nworld\n[end result]"
        );
        assert_eq!(
            envelope("model", false, 1, 1, ""),
            "[result source=model ok=false part=1/1]\n\n[end result]"
        );
    }
}
