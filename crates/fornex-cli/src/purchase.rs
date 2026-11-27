use fornex_api::CreateRequest;
use std::{
    fs::{File, OpenOptions},
    io::{IsTerminal, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

/// A provider checkout/support quote transcribed by the operator. Not a price estimate.
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Quote {
    pub request: CreateRequest,
    pub total: String,
    pub currency: String,
    pub reference: String,
    pub expires_at_unix: u64,
}
impl Quote {
    pub fn read(path: &Path, request: &CreateRequest) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|_| "Cannot read provider quote file")?;
        if bytes.len() > 65536 {
            return Err("Quote file too large".into());
        }
        let quote: Self =
            serde_json::from_slice(&bytes).map_err(|_| "Invalid provider quote schema")?;
        quote.validate(request, now()?)?;
        Ok(quote)
    }
    fn validate(&self, request: &CreateRequest, now: u64) -> Result<(), String> {
        let decimal = self.total.split_once('.').is_some_and(|(whole, fraction)| {
            !whole.is_empty()
                && whole.len() <= 8
                && fraction.len() == 2
                && whole
                    .bytes()
                    .chain(fraction.bytes())
                    .all(|c| c.is_ascii_digit())
        });
        if &self.request != request
            || !decimal
            || self.total.parse::<f64>().unwrap_or(0.0) <= 0.0
            || self.currency.len() != 3
            || !self.currency.bytes().all(|c| c.is_ascii_uppercase())
            || self.reference.trim().is_empty()
            || self.reference.len() > 512
            || self.reference.chars().any(char::is_control)
            || self.expires_at_unix <= now
        {
            return Err("Quote must match the exact request, have a positive decimal total, currency, provider reference, and unexpired validity".into());
        }
        Ok(())
    }
}
fn now() -> Result<u64, String> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|v| v.as_secs())
        .map_err(|_| "Invalid system clock".into())
}
pub fn confirm(expected: &str) -> Result<(), String> {
    if !std::io::stdin().is_terminal() || !std::io::stderr().is_terminal() {
        return Err(
            "Submission requires an interactive terminal; use preview for automation".into(),
        );
    }
    eprintln!("Type {expected} to confirm:");
    let mut line = String::new();
    std::io::stdin()
        .read_line(&mut line)
        .map_err(|_| "Unable to read confirmation")?;
    if line.trim_end_matches(['\n', '\r']) != expected {
        return Err("Canceled; nothing submitted".into());
    }
    Ok(())
}
pub struct Journal {
    file: File,
}
impl Journal {
    pub fn begin(path: &Path, request: &impl serde::Serialize) -> Result<Self, String> {
        // create_new refuses symlinks and all existing files. Never silently resubmit.
        let file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(path).map_err(|_| "Cannot create recovery journal (must be a new path); inspect any existing attempt before retrying")?;
        let mut journal = Self { file };
        journal.append(
            &serde_json::json!({"state":"submission_pending","at_unix":now()?,"details":request}),
        )?;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        File::open(parent)
            .and_then(|f| f.sync_all())
            .map_err(|_| "Cannot persist journal directory; nothing submitted")?;
        Ok(journal)
    }
    fn append(&mut self, record: &impl serde::Serialize) -> Result<(), String> {
        let bytes = serde_json::to_vec(record).map_err(|_| "Cannot encode recovery record")?;
        self.file
            .write_all(&bytes)
            .and_then(|_| self.file.write_all(b"\n"))
            .and_then(|_| self.file.sync_all())
            .map_err(|_| {
                "Cannot persist recovery record; reconcile with Fornex before retrying".into()
            })
    }
    pub fn finish(&mut self, result: &impl serde::Serialize) -> Result<(), String> {
        self.append(&serde_json::json!({"state":"accepted","at_unix":now()?,"result":result}))
    }
}
pub fn ambiguous(path: &Path, error: fornex_api::Error) -> String {
    format!(
        "{error}. Submission outcome may be unknown. Do not resubmit. Check Fornex orders/tickets and reconcile the journal at {}",
        path.display()
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    fn request() -> CreateRequest {
        CreateRequest {
            name: "test".into(),
            tariff: 1,
            template: 2,
            location: "DE".into(),
            term: 1,
            ssh_keys: vec![3],
        }
    }
    #[test]
    fn quotes_must_be_exact_valid_and_current() {
        let r = request();
        let mut q = Quote {
            request: r.clone(),
            total: "18.00".into(),
            currency: "EUR".into(),
            reference: "Fornex support quote 123 (synthetic)".into(),
            expires_at_unix: 100,
        };
        assert!(q.validate(&r, 99).is_ok());
        assert!(q.validate(&r, 100).is_err());
        for amount in ["NaN", "-1.00", "0.00", "1e3", "18", "1.001"] {
            q.total = amount.into();
            assert!(q.validate(&r, 1).is_err());
        }
        q.total = "18.00".into();
        q.request.tariff = 2;
        assert!(q.validate(&r, 1).is_err());
    }
    #[test]
    fn journal_is_private_durable_and_never_overwritten() {
        use std::os::unix::fs::PermissionsExt;
        let path = std::env::temp_dir().join(format!(
            "fornex-journal-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut j = Journal::begin(&path, &request()).unwrap();
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(Journal::begin(&path, &request()).is_err());
        j.finish(&serde_json::json!({"order_id":"34-1"})).unwrap();
        let records = std::fs::read_to_string(&path).unwrap();
        assert_eq!(records.lines().count(), 2);
        assert!(records.contains("submission_pending") && records.contains("accepted"));
        std::fs::remove_file(path).unwrap();
    }
}
