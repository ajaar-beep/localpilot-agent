#[cfg(test)]
mod tests11 {
    use super::*;
    #[test] fn edit_needs_one_exact_match() {
        assert_eq!(edit_text("a\nb\nc\n", "b", "B").unwrap(), "a\nB\nc\n");
        assert_eq!(edit_text("a\r\nb\r\nc\r\n", "a\nb", "x\ny").unwrap(), "x\r\ny\r\nc\r\n");
        assert!(edit_text("a a", "a", "b").unwrap_err().to_string().contains("2 times"));
        assert!(edit_text("abc", "z", "b").unwrap_err().to_string().contains("not found"));
        assert!(edit_text("abc", "", "b").is_err());
        assert!(edit_text("abc", "b", "b").is_err());
        assert!(edit_text("aaa", "aa", "b").unwrap_err().to_string().contains("2 times"));
    }
    #[test] fn no_blind_overwrite() {
        let d = std::env::temp_dir().join(format!("lp11-{}", std::process::id())); let _ = fs::remove_dir_all(&d);
        let cfg = Config { workspace: d.display().to_string(), ..Config::default() };
        fs::create_dir_all(&d).unwrap(); fs::write(d.join("f.txt"), "x".repeat(20_000)).unwrap();
        let mut seen = ReadLog::default();
        assert!(write_workspace(&cfg, "f.txt", "new", &mut seen).is_err());
        read_workspace(&cfg, "f.txt", 0, &mut seen).unwrap();
        read_workspace(&cfg, "f.txt", 16_000, &mut seen).unwrap(); // gap in the middle
        assert!(write_workspace(&cfg, "f.txt", "new", &mut seen).is_err());
        read_workspace(&cfg, "f.txt", 8_000, &mut seen).unwrap();
        write_workspace(&cfg, "f.txt", "new", &mut seen).unwrap();
        write_workspace(&cfg, "f.txt", "again", &mut seen).unwrap(); // its own content is known
        fs::write(d.join("f.txt"), "changed by someone else").unwrap();
        assert!(write_workspace(&cfg, "f.txt", "new", &mut seen).is_err());
        // Editing works without reading, but does not unlock a full overwrite.
        edit_workspace(&cfg, "f.txt", "someone", "somebody", &mut seen).unwrap();
        assert_eq!(fs::read_to_string(d.join("f.txt")).unwrap(), "changed by somebody else");
        assert!(write_workspace(&cfg, "f.txt", "new", &mut seen).is_err());
        write_workspace(&cfg, "other.txt", "new files are free", &mut seen).unwrap();
        let _ = fs::remove_dir_all(&d);
    }
    #[test] fn long_output_keeps_both_ends() {
        let mut c = Capture::default();
        c.push(b"FIRST"); for _ in 0..100 { c.push(&[b'.'; 4096]); } c.push(b"LAST");
        assert!(c.omitted > 0);
        let out = c.finish(); assert!(out.starts_with(b"FIRST") && out.ends_with(b"LAST") && out.len() < MAX_TOOL_OUTPUT + 64);
        let mut small = Capture::default(); small.push(b"abc"); assert_eq!(small.finish(), b"abc");
    }
}
