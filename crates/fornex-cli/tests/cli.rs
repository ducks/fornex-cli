use std::process::Command;
fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_fornex-cli"))
        .args(args)
        .env("PATH", "")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap()
}
#[test]
fn previews_and_info_work_without_keyring_or_credentials() {
    for args in [
        vec!["info", "--json"],
        vec!["vps", "request-permission", "--json"],
        vec![
            "vps",
            "create",
            "--name",
            "test",
            "--tariff",
            "1",
            "--template",
            "2",
            "--location",
            "DE",
            "--ssh-keys",
            "3",
            "--dry-run",
            "--json",
        ],
    ] {
        let result = run(&args);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let value: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(value["schema_version"], 1);
    }
}
#[test]
fn mutation_requirements_fail_before_keyring_access() {
    let result = run(&["vps", "request-permission", "--send"]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("--journal"));
    let result = run(&[
        "vps",
        "create",
        "--name",
        "test",
        "--tariff",
        "1",
        "--template",
        "2",
        "--location",
        "DE",
        "--ssh-keys",
        "3",
        "--execute",
    ]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("--quote"));
}
#[test]
fn credential_entry_refuses_noninteractive_input() {
    let result = run(&["auth", "login"]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("interactive terminal"));
}
