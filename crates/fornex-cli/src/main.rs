mod credentials;
mod output;
mod purchase;
use clap::{Args as ClapArgs, Parser, Subcommand};
use fornex_api::Client;
use secrecy::SecretString;
use std::{io::IsTerminal, path::PathBuf};

#[derive(Parser)]
#[command(version, about = "Fornex account and VPS CLI")]
struct Args {
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Commands,
}
#[derive(Subcommand)]
enum Commands {
    /// Local build and verification information.
    Info,
    /// Store, verify, or remove the API key.
    Auth {
        #[command(subcommand)]
        command: AuthCommand,
    },
    /// Local secret storage; set does not verify the key.
    Credentials {
        #[command(subcommand)]
        command: CredentialCommand,
    },
    Account {
        #[command(subcommand)]
        command: AccountCommand,
    },
    Vps {
        #[command(subcommand)]
        command: VpsCommand,
    },
    /// List registered public SSH keys and their IDs.
    SshKeys,
}
#[derive(Subcommand)]
enum AuthCommand {
    Login,
    Status,
    Logout,
}
#[derive(Subcommand)]
enum CredentialCommand {
    Set,
    Clear,
}
#[derive(Subcommand)]
enum AccountCommand {
    Info,
    Balance,
}
#[derive(ClapArgs)]
struct PowerArgs {
    order_id: String,
    /// Preview locally without credentials or network (also the default).
    #[arg(long, conflicts_with = "execute")]
    dry_run: bool,
    /// Inspect the server, confirm interactively, then submit.
    #[arg(long)]
    execute: bool,
    /// New recovery journal, required when executing.
    #[arg(long, requires = "execute")]
    journal: Option<PathBuf>,
}
#[derive(Subcommand)]
enum VpsCommand {
    /// Start a VPS; previews unless --execute is supplied.
    Start(PowerArgs),
    /// Stop a VPS, interrupting its services; previews by default.
    Stop(PowerArgs),
    /// Reboot a VPS, interrupting its services; previews by default.
    Reboot(PowerArgs),
    Plans,
    Locations,
    Templates,
    /// List account orders (all service types); pagination is explicit.
    List {
        #[arg(long, default_value_t=1, value_parser=clap::value_parser!(u32).range(1..))]
        page: u32,
    },
    Show {
        order_id: String,
    },
    Status {
        order_id: String,
    },
    /// Preview a support ticket; --send confirms and submits it.
    RequestPermission {
        #[arg(long)]
        send: bool,
        /// New recovery journal; required for sending, never overwritten.
        #[arg(long, requires = "send")]
        journal: Option<PathBuf>,
    },
    /// Review a VPS request; --execute confirms and purchases it.
    Create {
        #[arg(long)]
        name: String,
        #[arg(long)]
        tariff: u64,
        #[arg(long)]
        template: u64,
        #[arg(long)]
        location: String,
        #[arg(long, default_value_t = 1)]
        term: u32,
        #[arg(long, required = true, value_delimiter = ',')]
        ssh_keys: Vec<u64>,
        /// Local preview only, no credential access or network.
        #[arg(long, conflicts_with = "execute")]
        dry_run: bool,
        #[arg(long)]
        execute: bool,
        /// Exact provider quote, including request, total, currency and reference.
        #[arg(long, requires = "execute")]
        quote: Option<PathBuf>,
        #[arg(long, requires = "execute")]
        journal: Option<PathBuf>,
    },
}
fn prompt_key() -> Result<SecretString, String> {
    if !std::io::stdin().is_terminal() {
        return Err("API key entry requires an interactive terminal".into());
    }
    let key = rpassword::prompt_password("Fornex API key (hidden): ")
        .map_err(|_| "Unable to read API key")?;
    if key.is_empty() || key.chars().any(char::is_control) {
        return Err("API key must be nonempty and single-line".into());
    }
    Ok(SecretString::from(key))
}
fn show<T: serde::Serialize>(json: bool, kind: &str, value: &T) -> Result<(), String> {
    if json {
        output::json(kind, value)
    } else {
        let rendered =
            serde_json::to_string_pretty(value).map_err(|_| "Unable to render output")?;
        println!("{rendered}");
        Ok(())
    }
}
async fn run(args: Args) -> Result<(), String> {
    let json = args.json;
    match args.command {
        Commands::Info => show(
            json,
            "info",
            &serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"api_origin":fornex_api::API_ORIGIN,"verification":"documented and mock-tested; not live-verified"}),
        ),
        Commands::Credentials {
            command: CredentialCommand::Set,
        } => {
            credentials::store(&prompt_key()?)?;
            eprintln!("API key saved locally without provider verification.");
            Ok(())
        }
        Commands::Credentials {
            command: CredentialCommand::Clear,
        }
        | Commands::Auth {
            command: AuthCommand::Logout,
        } => {
            credentials::clear()?;
            eprintln!("Local API key removed; remote key is not revoked.");
            Ok(())
        }
        Commands::Auth {
            command: AuthCommand::Login,
        } => {
            let key = prompt_key()?;
            let account = Client::new()
                .map_err(err)?
                .account(&key)
                .await
                .map_err(err)?;
            credentials::store(&key)?;
            show(json, "auth", &account)
        }
        Commands::Vps {
            command: VpsCommand::Start(options),
        } => power(json, options, fornex_api::PowerAction::Start).await,
        Commands::Vps {
            command: VpsCommand::Stop(options),
        } => power(json, options, fornex_api::PowerAction::Stop).await,
        Commands::Vps {
            command: VpsCommand::Reboot(options),
        } => power(json, options, fornex_api::PowerAction::Reboot).await,
        Commands::Vps {
            command: VpsCommand::RequestPermission { send, journal },
        } => {
            if !send {
                return show(
                    json,
                    "permission_preview",
                    &serde_json::json!({"subject":fornex_api::PERMISSION_SUBJECT,"message":fornex_api::PERMISSION_MESSAGE,"sent":false}),
                );
            }
            let journal = journal.ok_or("--send requires --journal PATH for recovery")?;
            let key = credentials::load()?;
            let client = Client::new().map_err(err)?;
            let account = client.account(&key).await.map_err(err)?;
            eprintln!(
                "Account: {}\n{}\n\n{}",
                output::terminal(&account.name),
                fornex_api::PERMISSION_SUBJECT,
                fornex_api::PERMISSION_MESSAGE
            );
            purchase::confirm("SEND PERMISSION REQUEST")?;
            let mut log = purchase::Journal::begin(
                &journal,
                &serde_json::json!({"operation":"request_permission","account":account,"subject":fornex_api::PERMISSION_SUBJECT,"message":fornex_api::PERMISSION_MESSAGE}),
            )?;
            let result = client
                .request_permission(&key)
                .await
                .map_err(|e| purchase::ambiguous(&journal, e))?;
            log.finish(&result)?;
            show(json, "permission_request", &result)
        }
        Commands::Vps {
            command:
                VpsCommand::Create {
                    name,
                    tariff,
                    template,
                    location,
                    term,
                    ssh_keys,
                    dry_run: _,
                    execute,
                    quote,
                    journal,
                },
        } => {
            let request = fornex_api::CreateRequest {
                name,
                tariff,
                template,
                location,
                term,
                ssh_keys,
            };
            request.validate().map_err(err)?;
            if !execute {
                return show(
                    json,
                    "create_preview",
                    &serde_json::json!({"request":request,"submitted":false,"price_verified":false}),
                );
            }
            let quote =
                purchase::Quote::read(&quote.ok_or("--execute requires --quote PATH")?, &request)?;
            let journal = journal.ok_or("--execute requires --journal PATH")?;
            let key = credentials::load()?;
            let client = Client::new().map_err(err)?;
            let account = client.account(&key).await.map_err(err)?;
            let balance = client.balance(&key).await.map_err(err)?;
            let plans = client.plans(&key).await.map_err(err)?;
            let templates = client.templates(&key).await.map_err(err)?;
            let locations = client.locations(&key).await.map_err(err)?;
            let keys = client.ssh_keys(&key).await.map_err(err)?;
            if !plans.iter().any(|p| p.id == request.tariff)
                || !templates.iter().any(|t| t.id == request.template)
                || !locations.iter().any(|l| l.value == request.location)
                || !request
                    .ssh_keys
                    .iter()
                    .all(|id| keys.iter().any(|k| k.id == *id))
            {
                return Err("Selected tariff, template, location, or SSH key is absent from the current catalog".into());
            }
            if balance.currency != quote.currency
                || balance.balance
                    < quote
                        .total
                        .parse::<f64>()
                        .map_err(|_| "Invalid quote total")?
            {
                return Err("Account currency or balance does not cover the supplied quote".into());
            }
            // Inspect all pages before purchasing, without following provider-supplied URLs.
            let mut page = 1;
            loop {
                let orders = client.orders(&key, page).await.map_err(err)?;
                if orders
                    .results
                    .iter()
                    .any(|o| o.name == request.name && o.status != "canceled")
                {
                    return Err(
                        "An existing order already uses this name; inspect it before purchasing"
                            .into(),
                    );
                }
                if orders.next.is_none() {
                    break;
                }
                if page >= 1000 {
                    return Err("Too many order pages; unable to finish preflight".into());
                }
                page += 1;
            }
            eprintln!(
                "Account: {}\nRequest: {}\nProvider quote: {} {}\nReference: {}\nThe quote is supplied by you, not verified by a quote API. Fornex has no documented price cap on this POST.",
                output::terminal(&account.name),
                serde_json::to_string(&request).map_err(|_| "Unable to render request")?,
                quote.total,
                quote.currency,
                output::terminal(&quote.reference)
            );
            purchase::confirm(&format!(
                "BUY {} {} {}",
                request.name, quote.total, quote.currency
            ))?;
            let mut log = purchase::Journal::begin(
                &journal,
                &serde_json::json!({"operation":"create_vps","account":account,"request":request,"quote":quote}),
            )?;
            let result = client
                .create(&key, &request)
                .await
                .map_err(|e| purchase::ambiguous(&journal, e))?;
            log.finish(&result)?;
            show(json, "created", &result)
        }
        command => {
            let key = credentials::load()?;
            let client = Client::new().map_err(err)?;
            match command {
                Commands::Auth {
                    command: AuthCommand::Status,
                }
                | Commands::Account {
                    command: AccountCommand::Info,
                } => show(json, "account", &client.account(&key).await.map_err(err)?),
                Commands::Account {
                    command: AccountCommand::Balance,
                } => show(json, "balance", &client.balance(&key).await.map_err(err)?),
                Commands::SshKeys => {
                    show(json, "ssh_keys", &client.ssh_keys(&key).await.map_err(err)?)
                }
                Commands::Vps { command } => match command {
                    VpsCommand::Plans => {
                        show(json, "vps_plans", &client.plans(&key).await.map_err(err)?)
                    }
                    VpsCommand::Templates => show(
                        json,
                        "vps_templates",
                        &client.templates(&key).await.map_err(err)?,
                    ),
                    VpsCommand::Locations => show(
                        json,
                        "vps_locations",
                        &client.locations(&key).await.map_err(err)?,
                    ),
                    VpsCommand::List { page } => {
                        let orders = client.orders(&key, page).await.map_err(err)?;
                        show(
                            json,
                            "orders",
                            &serde_json::json!({"page":page,"count":orders.count,"has_more":orders.next.is_some(),"results":orders.results}),
                        )
                    }
                    VpsCommand::Show { order_id } => show(
                        json,
                        "order",
                        &client.order(&key, &order_id).await.map_err(err)?,
                    ),
                    VpsCommand::Status { order_id } => show(
                        json,
                        "vps_status",
                        &client.status(&key, &order_id).await.map_err(err)?,
                    ),
                    _ => unreachable!(),
                },
                _ => unreachable!(),
            }
        }
    }
}
async fn power(
    json: bool,
    options: PowerArgs,
    action: fornex_api::PowerAction,
) -> Result<(), String> {
    fornex_api::validate_order_id(&options.order_id).map_err(err)?;
    let effect = match action {
        fornex_api::PowerAction::Start => "Start the virtual server.",
        fornex_api::PowerAction::Stop => {
            "Stop the virtual server; running services will be interrupted."
        }
        fornex_api::PowerAction::Reboot => {
            "Restart the virtual server; running services will be interrupted."
        }
    };
    if !options.execute {
        return show(
            json,
            "power_preview",
            &serde_json::json!({
                "order_id": options.order_id, "action": action, "effect": effect, "submitted": false
            }),
        );
    }
    let journal = options
        .journal
        .ok_or("--execute requires --journal PATH for recovery")?;
    if !std::io::stdin().is_terminal() || !std::io::stderr().is_terminal() {
        return Err(
            "Submission requires an interactive terminal; use preview for automation".into(),
        );
    }
    let key = credentials::load()?;
    let client = Client::new().map_err(err)?;
    let order = client.order(&key, &options.order_id).await.map_err(err)?;
    if order.id != options.order_id {
        return Err("Provider returned a different order; nothing submitted".into());
    }
    let status = client.status(&key, &options.order_id).await.map_err(err)?;
    eprintln!(
        "Order: {} ({})\nPower status: {}\n{}",
        output::terminal(&order.id),
        output::terminal(&order.name),
        output::terminal(&status.status),
        effect
    );
    purchase::confirm(&format!(
        "{} {}",
        action.name().to_uppercase(),
        options.order_id
    ))?;
    let mut log = purchase::Journal::begin(
        &journal,
        &serde_json::json!({
            "operation": "vps_power", "action": action, "order": order, "status_before": status
        }),
    )?;
    let result = client
        .power(&key, &options.order_id, action)
        .await
        .map_err(|e| {
            format!(
                "{e}. Outcome may be unknown; check VPS status and reconcile {} before retrying.",
                journal.display()
            )
        })?;
    log.finish(&result)?;
    show(
        json,
        "power_job",
        &serde_json::json!({"order_id": options.order_id, "action": action, "job": result}),
    )?;
    if result.job_state == "error" {
        return Err(
            "Fornex reported a failed power job; inspect VPS status before retrying".into(),
        );
    }
    eprintln!(
        "Request accepted. Check vps status {}; acceptance does not guarantee completion.",
        options.order_id
    );
    Ok(())
}
fn err(e: fornex_api::Error) -> String {
    e.to_string()
}
#[tokio::main]
async fn main() -> std::process::ExitCode {
    match run(Args::parse()).await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("fornex-cli: {}", output::terminal(&e));
            std::process::ExitCode::FAILURE
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn credentials_cannot_be_arguments() {
        assert!(Args::try_parse_from(["cli", "auth", "login", "secret"]).is_err());
        assert!(Args::try_parse_from(["cli", "--token", "secret", "info"]).is_err());
    }
    #[test]
    fn conflicting_purchase_flags_are_rejected() {
        assert!(
            Args::try_parse_from([
                "cli",
                "vps",
                "create",
                "--name",
                "test",
                "--tariff",
                "1",
                "--template",
                "1",
                "--location",
                "DE",
                "--ssh-keys",
                "1",
                "--dry-run",
                "--execute"
            ])
            .is_err()
        );
    }
}
