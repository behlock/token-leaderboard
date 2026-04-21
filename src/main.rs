use chrono::Utc;
use clap::Parser;
use token_leaderboard::cli::{Cli, Commands};
use token_leaderboard::config::Settings;
use token_leaderboard::error::LeaderboardError;
use token_leaderboard::ingest::{ingest_dir, Snapshot};
use token_leaderboard::report::render_stdout;
use token_leaderboard::store::{connect, list_team, load_snapshot, migrate, save_snapshot, upsert_sessions};
use std::path::Path;
use tracing::{error, info};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        print_error(&e);
        std::process::exit(1);
    }
}

async fn run() -> token_leaderboard::Result<()> {
    let cli = Cli::parse();
    dotenvy::dotenv().ok();

    let log_level = if cli.verbose { "debug" } else { "info" };
    let filter =
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| log_level.into());
    tracing_subscriber::registry()
        .with(filter)
        .with(
            tracing_subscriber::fmt::layer()
                .with_target(false)
                .with_writer(std::io::stderr),
        )
        .init();

    match &cli.command {
        Commands::Ingest => {
            let settings = load_settings(&cli)?;
            run_ingest(&settings)?;
        }
        Commands::Push => {
            let settings = load_settings(&cli)?;
            run_push(&settings).await?;
        }
        Commands::Sync => {
            let settings = load_settings(&cli)?;
            run_ingest(&settings)?;
            run_push(&settings).await?;
        }
        Commands::Report => {
            let settings = load_settings(&cli)?;
            run_report(&settings).await?;
        }
        Commands::Migrate => {
            let settings = load_settings(&cli)?;
            run_migrate(&settings).await?;
        }
        Commands::Config => {
            show_config(&cli);
        }
    }

    Ok(())
}

fn load_settings(cli: &Cli) -> token_leaderboard::Result<Settings> {
    Ok(Settings::load()?.with_overrides(cli))
}

fn run_ingest(settings: &Settings) -> token_leaderboard::Result<()> {
    let projects = settings.resolved_claude_projects_dir();
    eprintln!("Scanning {}...", projects.display());
    let sessions = ingest_dir(&projects)?;
    eprintln!("Aggregated {} session(s).", sessions.len());

    let snapshot = Snapshot {
        user: settings.user.clone(),
        generated_at: Utc::now(),
        sessions,
    };

    let path = settings.snapshot_path();
    save_snapshot(&path, &snapshot)?;
    eprintln!("Wrote snapshot cache to {}", path.display());
    info!(
        "snapshot_user={:?} sessions={}",
        snapshot.user,
        snapshot.sessions.len()
    );
    Ok(())
}

async fn run_push(settings: &Settings) -> token_leaderboard::Result<()> {
    let user = settings.required_user()?;
    let (url, token) = settings.required_database()?;

    let snapshot = load_snapshot(&settings.snapshot_path())?;
    let db = connect(&url, &token).await?;
    migrate(&db).await?;
    let n = upsert_sessions(&db, &user, &snapshot.sessions).await?;
    eprintln!("Pushed {} session row(s) as user='{}'.", n, user);
    Ok(())
}

async fn run_report(settings: &Settings) -> token_leaderboard::Result<()> {
    let (url, token) = settings.required_database()?;
    let db = connect(&url, &token).await?;
    let rows = list_team(&db).await?;
    print!("{}", render_stdout(&rows));
    Ok(())
}

async fn run_migrate(settings: &Settings) -> token_leaderboard::Result<()> {
    let (url, token) = settings.required_database()?;
    let db = connect(&url, &token).await?;
    migrate(&db).await?;
    eprintln!("Schema applied to {}", url);
    Ok(())
}

fn show_config(cli: &Cli) {
    dotenvy::dotenv().ok();

    println!("token-leaderboard configuration\n");
    match Settings::load() {
        Ok(settings) => {
            let settings = settings.with_overrides(cli);
            println!(
                "  TOKEN_LEADERBOARD_USER: {}",
                settings.user.as_deref().unwrap_or("(not set)")
            );
            println!(
                "  DATABASE_URL: {}",
                settings.database_url.as_deref().unwrap_or("(not set)")
            );
            print_masked("DATABASE_AUTH_TOKEN", &settings.database_auth_token);
            print_path("CLAUDE_PROJECTS_DIR", &settings.claude_projects_dir);
            print_path("TOKEN_LEADERBOARD_DATA_DIR", &settings.data_dir);
            println!();
            println!("  snapshot cache: {}", settings.snapshot_path().display());
        }
        Err(e) => println!("  Error loading settings: {}", e),
    }
}

fn print_path(label: &str, path: &Path) {
    let resolved = Settings::expand_path(path);
    println!(
        "  {}: {} (resolved: {})",
        label,
        path.display(),
        resolved.display()
    );
}

fn print_masked(label: &str, value: &Option<String>) {
    match value {
        Some(v) if v.len() >= 8 => println!("  {}: {}****", label, &v[..8]),
        Some(_) => println!("  {}: ****", label),
        None => println!("  {}: (not set)", label),
    }
}

fn print_error(e: &LeaderboardError) {
    error!("Error: {}", e);
    match e {
        LeaderboardError::MissingConfig(field) => {
            eprintln!("Error: Missing required configuration '{}'", field);
        }
        LeaderboardError::MissingProjectsDir { path } => {
            eprintln!("Error: {} does not exist.", path);
            eprintln!("Claude Code stores session transcripts at ~/.claude/projects by default. Is it installed?");
        }
        LeaderboardError::MissingSnapshot { path } => {
            eprintln!("Error: No local snapshot at {}.", path);
            eprintln!("Run `token-leaderboard ingest` first, or `token-leaderboard sync` to do both.");
        }
        LeaderboardError::InvalidIdentity(msg) => {
            eprintln!("Error: {}", msg);
        }
        LeaderboardError::Database(msg) => {
            eprintln!("Error: database call failed: {}", msg);
            eprintln!("Verify DATABASE_URL and DATABASE_AUTH_TOKEN are correct.");
        }
        _ => eprintln!("Error: {}", e),
    }
}
