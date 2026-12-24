use std::process::Command;

#[test]
fn invalid_environment_does_not_overwrite_settings() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("setup.ini");
    let original = "[setup]\nserverName=Original\n";
    std::fs::write(&path, original).unwrap();
    for (key, value) in [
        ("WARD_PORT", "0"),
        ("WARD_PORT", "invalid"),
        ("WARD_THEME", "blue"),
        ("WARD_FOG", "yes"),
        ("WARD_BACKGROUND", "red"),
        ("WARD_NAME", " "),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_ward-rs"))
            .current_dir(dir.path())
            .env_clear()
            .env(key, value)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{key}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("Invalid WARD_"),
            "{key}"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    }
}
