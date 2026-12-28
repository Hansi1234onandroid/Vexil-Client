/// Halber Arbeitsspeicher, begrenzt auf 2 bis 6 GB.
pub fn ram_mb() -> u64 {
    let mut s = sysinfo::System::new();
    s.refresh_memory();
    (s.total_memory() / 1024 / 1024 / 2).clamp(2048, 6144)
}

pub fn args(java: u32, ram: u64) -> Vec<String> {
    let mut a = vec![format!("-Xms{}M", ram / 2), format!("-Xmx{ram}M")];
    if java >= 21 && ram >= 4096 {
        a.push("-XX:+UseZGC".into());
        if java < 23 { a.push("-XX:+ZGenerational".into()); }
    } else {
        a.extend(["-XX:+UseG1GC", "-XX:MaxGCPauseMillis=50"].map(String::from));
    }
    a
}
