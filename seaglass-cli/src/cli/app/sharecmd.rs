//! Clap subcommand builder for `seaglass-cli share`.

/// Build the `seaglass-cli share` subcommand (`mint`, `inspect`, `revoke`).
pub(super) fn share() -> clap::Command {
    clap::Command::new("share")
        .about("Mint, inspect, and revoke 3-scope signed P2P share tickets")
        .long_about(
            "Manage canonical BLAKE3-MAC signed share tickets (seaglass.p2p-share-ticket.v1)\n\
             supporting three scopes (read-only-dashboard, interactive-filter, collaborator-edit),\n\
             explicit expiry, local revocation registries, and fail-closed denial of unauthorized\n\
             mutations and host-connector reads.\n\n\
             Examples:\n  \
             seaglass-cli share mint --scope interactive-filter --doc-id wb-1 --ttl-secs 3600 --key-file share.key --json\n  \
             seaglass-cli share inspect <TICKET> --key-file share.key --action filter --json\n  \
             seaglass-cli share revoke <TICKET_ID> --revocation-file revoked.json --json",
        )
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(mint_subcommand())
        .subcommand(inspect_subcommand())
        .subcommand(revoke_subcommand())
}

fn mint_subcommand() -> clap::Command {
    clap::Command::new("mint")
        .about("Mint a new signed, expiring share ticket")
        .arg(
            clap::Arg::new("scope")
                .long("scope")
                .value_name("SCOPE")
                .help("Scope: read-only-dashboard, interactive-filter, or collaborator-edit")
                .required(true),
        )
        .arg(
            clap::Arg::new("doc-id")
                .long("doc-id")
                .value_name("ID")
                .help("Target document identifier bound into the ticket claims")
                .required(true),
        )
        .arg(
            clap::Arg::new("ttl-secs")
                .long("ttl-secs")
                .value_name("N")
                .help("Ticket lifetime in seconds (1..=2592000)")
                .required(true),
        )
        .arg(
            clap::Arg::new("key-file")
                .long("key-file")
                .value_name("PATH")
                .help("Regular file containing the signing key bytes (symlinks rejected)")
                .required(true),
        )
        .arg(
            clap::Arg::new("now-epoch")
                .long("now-epoch")
                .value_name("SEC")
                .help("Explicit Unix epoch timestamp in seconds (defaults to current UTC time)"),
        )
        .arg(
            clap::Arg::new("ticket-id")
                .long("ticket-id")
                .value_name("ID")
                .help("Optional explicit ticket identifier"),
        )
        .arg(
            clap::Arg::new("json")
                .long("json")
                .help("Emit canonical JSON mint report to stdout")
                .action(clap::ArgAction::SetTrue),
        )
}

fn inspect_subcommand() -> clap::Command {
    clap::Command::new("inspect")
        .about("Verify and inspect a signed share ticket fail-closed")
        .arg(
            clap::Arg::new("ticket")
                .help("Signed share ticket token (sgt1.<base64>)")
                .index(1)
                .required(true),
        )
        .arg(
            clap::Arg::new("key-file")
                .long("key-file")
                .value_name("PATH")
                .help("Regular file containing the signing key bytes (symlinks rejected)")
                .required(true),
        )
        .arg(
            clap::Arg::new("revocation-file")
                .long("revocation-file")
                .value_name("PATH")
                .help("Optional JSON revocation registry file checked fail-closed"),
        )
        .arg(
            clap::Arg::new("now-epoch")
                .long("now-epoch")
                .value_name("SEC")
                .help("Explicit Unix epoch timestamp in seconds (defaults to current UTC time)"),
        )
        .arg(
            clap::Arg::new("action")
                .long("action")
                .value_name("ACTION")
                .help("Optional action to verify: read, filter, edit, or host-connector"),
        )
        .arg(
            clap::Arg::new("json")
                .long("json")
                .help("Emit canonical JSON inspection report to stdout")
                .action(clap::ArgAction::SetTrue),
        )
}

fn revoke_subcommand() -> clap::Command {
    clap::Command::new("revoke")
        .about("Record a ticket identifier in a revocation registry file")
        .arg(
            clap::Arg::new("ticket-id")
                .help("Share ticket identifier to revoke")
                .index(1)
                .required(true),
        )
        .arg(
            clap::Arg::new("revocation-file")
                .long("revocation-file")
                .value_name("PATH")
                .help("Path to the JSON revocation registry file")
                .required(true),
        )
        .arg(
            clap::Arg::new("json")
                .long("json")
                .help("Emit canonical JSON revocation report to stdout")
                .action(clap::ArgAction::SetTrue),
        )
}
