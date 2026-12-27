#[cfg(test)]
mod tests09 {
    use super::*;
    #[test] fn scroll_positions() {
        let rows = |i: usize| [1, 3, 1][i];
        assert_eq!(shift(&rows, 3, (2, 0), 2), ((1, 1), 2));
        assert_eq!(shift(&rows, 3, (1, 1), -5), ((2, 0), -2));
        assert_eq!(shift(&rows, 3, (0, 0), 4), ((0, 0), 0));
        assert_eq!(shift_len(&rows, (2, 0), (0, 0)), 4);
    }
    #[test] fn completion_and_continue() {
        let o: Vec<String> = ["/memory", "/model", "/new"].iter().map(|s| s.to_string()).collect();
        assert_eq!(complete("/n", &o).0, "/new ");
        assert_eq!(complete("/m", &o), ("/m".to_string(), vec!["/memory".to_string(), "/model".to_string()]));
        assert_eq!(complete("/use a,co", &["code-review".to_string()]).0, "/use a,code-review ");
        assert_eq!(complete("/paste do", &["docs/".to_string()]).0, "/paste docs/");
        assert!(hint("/comp").unwrap().contains("/compact") && hint("hello").is_none());
        assert_eq!(join_parts("abc", "<think>\n\n</think>\n\n def"), "abc def");
        assert_eq!(strip_empty_think("<think>why</think>x"), "<think>why</think>x");
        let m = vec![ChatMessage::simple("assistant", "one two three\n[generation cancelled by user]")];
        assert!(continue_prompt(&m).unwrap().ends_with("«one two three»"));
    }
}
