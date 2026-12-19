//! 3-scope signed, expiring, revocable P2P share ticket CLI command (`seaglass-cli share`).

pub mod b64;
pub mod model;
mod render;
pub mod store;
pub mod ticket;

pub use render::inspect_summary_text;

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

/// Subcommand mode for `seaglass-cli share`.
#[derive(Debug, Clone)]
pub enum CommandMode {
    Mint(MintArgs),
    Inspect(InspectArgs),
    Revoke(RevokeArgs),
}

/// Parsed arguments for `seaglass-cli share mint`.
#[derive(Debug, Clone)]
pub struct MintArgs {
    pub scope: model::TicketScope,
    pub doc_id: String,
    pub ttl_secs: u64,
    pub key_file: std::path::PathBuf,
    pub now_epoch: Option<u64>,
    pub ticket_id: Option<String>,
    pub is_json: bool,
}

/// Parsed arguments for `seaglass-cli share inspect`.
#[derive(Debug, Clone)]
pub struct InspectArgs {
    pub token: String,
    pub key_file: std::path::PathBuf,
    pub revocation_file: Option<std::path::PathBuf>,
    pub now_epoch: Option<u64>,
    pub action: Option<model::TicketAction>,
    pub is_json: bool,
}

/// Parsed arguments for `seaglass-cli share revoke`.
#[derive(Debug, Clone)]
pub struct RevokeArgs {
    pub ticket_id: String,
    pub revocation_file: std::path::PathBuf,
    pub is_json: bool,
}

/// Machine-readable report emitted by `seaglass-cli share mint --json`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MintCommandReport {
    pub schema_version: String,
    pub ticket: String,
    pub claims: model::TicketClaims,
    pub revoked: bool,
}

/// Machine-readable report emitted by `seaglass-cli share revoke --json`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RevokeCommandReport {
    pub schema_version: String,
    pub ticket_id: String,
    pub revoked: bool,
    pub total_revoked: u32,
}

/// Extract validated options from `clap::ArgMatches` for `seaglass-cli share`.
pub fn extract_mode(matches: &clap::ArgMatches) -> Result<CommandMode> {
    if let Some(sub) = matches.subcommand_matches("mint") {
        return extract_mint(sub).map(CommandMode::Mint);
    }
    if let Some(sub) = matches.subcommand_matches("inspect") {
        return extract_inspect(sub).map(CommandMode::Inspect);
    }
    if let Some(sub) = matches.subcommand_matches("revoke") {
        return extract_revoke(sub).map(CommandMode::Revoke);
    }
    Err(Error::InvalidArguments {
        message: "expected a subcommand: mint, inspect, or revoke".to_string(),
    })
}

fn extract_mint(sub: &clap::ArgMatches) -> Result<MintArgs> {
    debug_assert!(sub.ids().count() <= 16);
    let scope_raw = render::required_arg(sub, "scope")?;
    let scope = model::TicketScope::parse(&scope_raw)
        .map_err(|message| Error::InvalidArguments { message })?;
    let doc_id = render::required_arg(sub, "doc-id")?;
    let ttl_secs = render::parse_u64_flag(
        sub,
        render::NumericFlag {
            arg_name: "ttl-secs",
            cli_flag: "--ttl-secs",
        },
    )?;
    let key_file = std::path::PathBuf::from(render::required_arg(sub, "key-file")?);
    let now_epoch = render::parse_optional_u64_flag(
        sub,
        render::NumericFlag {
            arg_name: "now-epoch",
            cli_flag: "--now-epoch",
        },
    )?;
    let ticket_id = sub.get_one::<String>("ticket-id").cloned();
    debug_assert_ne!(doc_id, "");
    Ok(MintArgs {
        scope,
        doc_id,
        ttl_secs,
        key_file,
        now_epoch,
        ticket_id,
        is_json: sub.get_flag("json"),
    })
}

fn extract_inspect(sub: &clap::ArgMatches) -> Result<InspectArgs> {
    debug_assert!(sub.ids().count() <= 16);
    let token = render::required_arg(sub, "ticket")?;
    let key_file = std::path::PathBuf::from(render::required_arg(sub, "key-file")?);
    let revocation_file = sub
        .get_one::<String>("revocation-file")
        .map(std::path::PathBuf::from);
    let now_epoch = render::parse_optional_u64_flag(
        sub,
        render::NumericFlag {
            arg_name: "now-epoch",
            cli_flag: "--now-epoch",
        },
    )?;
    let action = match sub.get_one::<String>("action") {
        Some(raw) => Some(
            model::TicketAction::parse(raw)
                .map_err(|message| Error::InvalidArguments { message })?,
        ),
        None => None,
    };
    debug_assert_ne!(token, "");
    Ok(InspectArgs {
        token,
        key_file,
        revocation_file,
        now_epoch,
        action,
        is_json: sub.get_flag("json"),
    })
}

fn extract_revoke(sub: &clap::ArgMatches) -> Result<RevokeArgs> {
    let ticket_id = render::required_arg(sub, "ticket-id")?;
    let revocation_file = std::path::PathBuf::from(render::required_arg(sub, "revocation-file")?);
    Ok(RevokeArgs {
        ticket_id,
        revocation_file,
        is_json: sub.get_flag("json"),
    })
}

/// Imperative shell: handle `seaglass-cli share`.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "closed 3-subcommand CLI mode enum"
    )
)]
pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    match extract_mode(matches)? {
        CommandMode::Mint(args) => handle_mint(&args),
        CommandMode::Inspect(args) => handle_inspect(&args),
        CommandMode::Revoke(args) => handle_revoke(&args),
    }
}

fn handle_mint(args: &MintArgs) -> Result<()> {
    let now = args
        .now_epoch
        .unwrap_or_else(crate::cli::shell::runtime::current_epoch_secs_boundary);
    let report = run_mint(args, now)?;
    if args.is_json {
        render::print_json(&report)
    } else {
        println!("{}", report.ticket);
        Ok(())
    }
}

fn handle_inspect(args: &InspectArgs) -> Result<()> {
    let now = args
        .now_epoch
        .unwrap_or_else(crate::cli::shell::runtime::current_epoch_secs_boundary);
    let report = run_inspect(args, now)?;
    if args.is_json {
        render::print_json(&report)?;
    } else {
        print!("{}", inspect_summary_text(&report));
    }
    if !report.valid || !report.action_allowed {
        return Err(Error::PipelineValidation {
            details: report
                .denial_reason
                .unwrap_or_else(|| "ticket verification failed".to_string()),
        });
    }
    Ok(())
}

fn handle_revoke(args: &RevokeArgs) -> Result<()> {
    let report = run_revoke(args)?;
    if args.is_json {
        render::print_json(&report)
    } else {
        println!(
            "[OK] Revoked ticket '{}' (total revoked: {})",
            report.ticket_id, report.total_revoked
        );
        Ok(())
    }
}

/// Execute `share mint` and return the structured report (never echoing key bytes).
pub fn run_mint(args: &MintArgs, now_epoch_secs: u64) -> Result<MintCommandReport> {
    let key = store::read_key_file(&args.key_file)?;
    let (token, claims) = ticket::mint(&model::MintTicketParams {
        doc_id: &args.doc_id,
        scope: args.scope,
        ttl_secs: args.ttl_secs,
        now_epoch_secs,
        ticket_id: args.ticket_id.as_deref(),
        key: &key,
    })
    .map_err(|message| Error::InvalidArguments { message })?;
    Ok(MintCommandReport {
        schema_version: model::TICKET_SCHEMA_VERSION.to_string(),
        ticket: token,
        claims,
        revoked: false,
    })
}

/// Execute `share inspect` fail-closed against key, expiry, revocation, and action.
pub fn run_inspect(args: &InspectArgs, now_epoch_secs: u64) -> Result<model::InspectReport> {
    let key = store::read_key_file(&args.key_file)?;
    let revoked_ids = match args.revocation_file.as_deref() {
        Some(path) => store::load_revocation_set(path)?,
        None => std::collections::BTreeSet::new(),
    };
    ticket::verify_and_inspect(&args.token, &key, &revoked_ids, now_epoch_secs, args.action)
        .map_err(|details| Error::PipelineValidation { details })
}

/// Execute `share revoke` and persist the updated revocation registry.
pub fn run_revoke(args: &RevokeArgs) -> Result<RevokeCommandReport> {
    let registry = store::record_revocation(&args.revocation_file, &args.ticket_id)?;
    let total_revoked =
        u32::try_from(registry.revoked_ticket_ids.len()).map_err(|_| Error::ExecutionFailure {
            stage: crate::cli::errors::FailedStage::Execution,
            reason: "revocation registry exceeds u32 entry count".to_string(),
        })?;
    Ok(RevokeCommandReport {
        schema_version: store::REVOCATION_SCHEMA_VERSION.to_string(),
        ticket_id: args.ticket_id.trim().to_string(),
        revoked: true,
        total_revoked,
    })
}

#[cfg(test)]
mod tests;
