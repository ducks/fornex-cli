use std::io::Write;
pub fn json<T: serde::Serialize>(kind: &str, data: &T) -> Result<(), String> {
    let value = serde_json::json!({"schema_version":1,"kind":kind,"data":data});
    let mut stdout = std::io::stdout().lock();
    serde_json::to_writer(&mut stdout, &value).map_err(|_| "Unable to write JSON")?;
    writeln!(stdout).map_err(|_| "Unable to write output".into())
}
/// Use for provider-controlled human text, never print it directly.
#[allow(dead_code)]
pub fn terminal(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}
#[cfg(test)]
mod tests {
    #[test]
    fn terminal_controls_are_removed() {
        assert_eq!(super::terminal("hello\n\x1bworld"), "helloworld");
    }
}
