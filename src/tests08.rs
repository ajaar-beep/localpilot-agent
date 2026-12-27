#[cfg(test)]
mod tests08 {
    use super::*;
    #[test] fn parts_redaction_notes_rollback_bench() {
        assert_eq!(join_parts("The quick brown fox jumps", "brown fox jumps over"), "The quick brown fox jumps over");
        assert_eq!(join_parts("abc", " def"), "abc def");
        assert_eq!(join_parts("abc", "abcdef"), "abcdef");
        assert_eq!(last_chars("héllo", 3), "llo");
        let r = redact("password = hunter2 and token:abc123 Bearer zzz.yyy sk-abcdefghijklmnop ok");
        assert!(!r.contains("hunter2") && !r.contains("abc123") && !r.contains("zzz") && !r.contains("sk-abc") && r.ends_with("ok"), "{}", r);
        assert_eq!(redact("\\ttoken=abc\\n\\ta\\tb"), "\\ttoken=[redacted]\\n\\ta\\tb");
        let s = Store::init(Connection::open_in_memory().unwrap()).unwrap();
        s.init_extras().unwrap(); s.add_note("global", "one", "full text").unwrap();
        assert_eq!(s.notes_in(&["global".into()]).len(), 1); assert!(s.notes_in(&["session:x".into()]).is_empty());
        let d = std::env::temp_dir().join(format!("lp08-{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap();
        let f = d.join("f.txt").display().to_string();
        fs::write(&f, "new").unwrap();
        assert!(restore(&f, Some(b"old"), b"new").unwrap()); assert_eq!(fs::read_to_string(&f).unwrap(), "old");
        assert!(!restore(&f, None, b"new").unwrap());
        assert!(restore(&f, None, b"old").unwrap() && !Path::new(&f).exists());
        let root = d.join("bench"); bench_make(&root).unwrap();
        let t = &bench_tasks()[1]; assert!(!bench_passed(&root.join(t.name), t));
        fs::write(root.join(t.name).join(t.output), format!("{}\r\n", t.expect)).unwrap(); assert!(bench_passed(&root.join(t.name), t));
        let _ = fs::remove_dir_all(&d);
    }
    #[test] fn redaction_preserves_tabs_and_line_boundaries() {
        assert_eq!(redact("\\ttoken=abc\\n\\ta\\tb"), "\\ttoken=[redacted]\\n\\ta\\tb");
    }
}
