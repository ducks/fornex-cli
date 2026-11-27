mod credentials;
mod output;
use clap::{Parser, Subcommand};
use secrecy::SecretString;
use std::io::IsTerminal;

#[derive(Parser)]
#[command(version, about = "fornex service CLI foundation")]
struct Args {
    #[command(subcommand)]
    command: Commands,
}
#[derive(Subcommand)]
enum Commands {
    /// Show local build information. Does not contact the provider.
    Info {
        #[arg(long)]
        json: bool,
    },
    /// Local secret storage only; does not authenticate or verify credentials.
    Credentials {
        #[command(subcommand)]
        command: CredentialCommand,
    },
}
#[derive(Subcommand)]
enum CredentialCommand {
    Set,
    Clear,
}
fn run(args: Args) -> Result<(), String> {
    match args.command {
        Commands::Info { json } => {
            #[derive(serde::Serialize)]
            struct Info {
                version: &'static str,
                api_origin: &'static str,
                service_operations: usize,
            }
            let info = Info {
                version: env!("CARGO_PKG_VERSION"),
                api_origin: fornex_api::API_ORIGIN,
                service_operations: 0,
            };
            if json {
                output::json("info", &info)?;
            } else {
                println!(
                    "fornex-cli {}\nNo service operations implemented yet.",
                    info.version
                );
            }
        }
        Commands::Credentials {
            command: CredentialCommand::Set,
        } => {
            if !std::io::stdin().is_terminal() {
                return Err("Credential entry requires an interactive terminal".into());
            }
            let secret = SecretString::from(
                rpassword::prompt_password(
                    "Credential (hidden; stored without provider verification): ",
                )
                .map_err(|_| "Unable to read credential")?,
            );
            credentials::store(&secret)?;
            eprintln!(
                "Credential saved in the Linux keyring. Provider authentication has not been verified."
            );
        }
        Commands::Credentials {
            command: CredentialCommand::Clear,
        } => {
            credentials::clear()?;
            eprintln!("Local credential removed; remote credentials are not revoked.");
        }
    }
    Ok(())
}
fn main() -> std::process::ExitCode {
    match run(Args::parse()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("fornex-cli: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn credentials_cannot_be_arguments() {
        assert!(Args::try_parse_from(["cli", "credentials", "set", "private"]).is_err());
        assert!(Args::try_parse_from(["cli", "--token", "private", "info"]).is_err());
    }
}
