#[cfg(test)]
mod tests10 {
    use super::*;
    #[test] fn engine_trim_and_probes() {
        let a: Vec<String> = ["-m", "x", "-t", "9", "--prio", "2"].iter().map(|s| s.to_string()).collect();
        assert_eq!(with_cpu(&a, "quiet", 8).join(" "), "-m x -t 2 -tb 2 --prio -1 --poll 0");
        assert_eq!(cpu_args("full", 8).unwrap()[1..4].join(" "), "4 -tb 8");
        assert_eq!(with_cpu(&a, "default", 8), a);
        let t = trim_ends(&format!("START{}END", "é".repeat(500)), 100);
        assert!(t.starts_with("START") && t.ends_with("END") && t.len() < 200);
        let (p, codes) = input_probe(2000, 5);
        assert!(codes.iter().all(|c| p.contains(c.as_str())) && p.len() >= 2000);
        assert!(counted_to("Sure:\n1\n2\n3\n", 3) && !counted_to("1\n2\n4", 3) && !counted_to("1 2", 3));
        let d = std::env::temp_dir().join(format!("lp10-{}", std::process::id())); let _ = fs::remove_dir_all(&d);
        assert!(find_in(&[d.clone()], None).unwrap().is_none());
        fs::create_dir_all(d.join("engine")).unwrap(); fs::create_dir_all(d.join("models")).unwrap();
        fs::write(d.join("engine").join(if cfg!(windows) { "llama-server.exe" } else { "llama-server" }), "x").unwrap();
        assert!(find_in(&[d.clone()], None).unwrap().is_none());
        fs::write(d.join("models").join("a.gguf"), "x").unwrap();
        assert!(find_in(&[d.clone()], None).unwrap().unwrap().1.ends_with("a.gguf"));
        fs::write(d.join("models").join("b.gguf"), "x").unwrap();
        assert!(find_in(&[d.clone()], None).is_err() && find_in(&[d.clone()], Some("b.gguf")).unwrap().is_some());
        let _ = fs::remove_dir_all(&d);
    }
}
