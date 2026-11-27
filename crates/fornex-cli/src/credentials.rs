use secrecy::{ExposeSecret, SecretString};
use std::{
    io::Write,
    process::{Command, Stdio},
};
const ATTRS: &[&str] = &["application", "fornex-cli", "profile", "default"];

// Add explicit profile/environment attributes before supporting multiple accounts.
#[allow(dead_code)]
pub fn load() -> Result<SecretString, String> {
    let result = Command::new("secret-tool")
        .arg("lookup")
        .args(ATTRS)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| "Install libsecret's secret-tool and enable a Secret Service keyring")?;
    if !result.status.success() {
        return Err("No saved credential or keyring unavailable".into());
    }
    let text = String::from_utf8(result.stdout).map_err(|_| "Invalid saved credential")?;
    Ok(SecretString::from(text.trim_end_matches('\n').to_owned()))
}
pub fn store(secret: &SecretString) -> Result<(), String> {
    if secret.expose_secret().is_empty() || secret.expose_secret().contains(['\n', '\r', '\0']) {
        return Err("Credential must be nonempty and single-line".into());
    }
    let mut child = Command::new("secret-tool")
        .args(["store", "--label=fornex-cli credential"])
        .args(ATTRS)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Install libsecret's secret-tool and enable a Secret Service keyring")?;
    let written = child
        .stdin
        .take()
        .ok_or("Keyring input unavailable")?
        .write_all(secret.expose_secret().as_bytes());
    let status = child.wait().map_err(|_| "Keyring operation failed")?;
    if written.is_err() || !status.success() {
        return Err("Keyring storage failed; no plaintext fallback used".into());
    }
    Ok(())
}
pub fn clear() -> Result<(), String> {
    let status = Command::new("secret-tool")
        .arg("clear")
        .args(ATTRS)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| "Keyring unavailable")?;
    if !status.success() {
        return Err("Credential absent or keyring unavailable".into());
    }
    Ok(())
}
