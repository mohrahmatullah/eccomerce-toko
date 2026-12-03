//! Binary `api`: server HTTP + worker (FRD §8.1) dan perintah operator.
//! Bootstrap server penuh dikerjakan di tugas 4.3; saat ini hanya perintah CLI.

use clap::{Parser, Subcommand, ValueEnum};
use std::process::ExitCode;

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Mode {
    Api,
    Worker,
    All,
}

#[derive(Parser, Debug)]
#[command(name = "api", version)]
struct Cli {
    /// Peran proses: api, worker, atau all.
    #[arg(long, value_enum, default_value = "all")]
    mode: Mode,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Buat SUPER_ADMIN pertama. Password dari ADMIN_PASSWORD atau prompt (tanpa echo).
    #[command(name = "admin:create")]
    AdminCreate {
        #[arg(long)]
        email: String,
        #[arg(long, default_value = "Super Admin")]
        name: String,
    },
}

fn require_env(name: &str) -> Result<String, String> {
    match std::env::var(name) {
        Ok(v) if !v.is_empty() => Ok(v),
        _ => Err(format!("variabel lingkungan {name} wajib diisi")),
    }
}

async fn admin_create(email: &str, name: &str) -> Result<(), String> {
    let database_url = require_env("DATABASE_URL")?;
    let pepper = require_env("PASSWORD_PEPPER")?;
    let password = match std::env::var("ADMIN_PASSWORD") {
        Ok(p) if !p.is_empty() => p,
        _ => rpassword::prompt_password("Password admin: ")
            .map_err(|e| format!("gagal membaca password: {e}"))?,
    };
    let pool = sqlx::PgPool::connect(&database_url)
        .await
        .map_err(|e| format!("INTERNAL_ERROR: koneksi database gagal: {e}"))?;
    let id = cli::admin_create(&pool, pepper.as_bytes(), email, name, &password)
        .await
        .map_err(|e| e.to_string())?;
    println!("SUPER_ADMIN dibuat: id={id} email={email}");
    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Some(Command::AdminCreate { email, name }) => admin_create(&email, &name).await,
        None => {
            println!(
                "api scaffold: mode={:?} (belum diimplementasikan)",
                cli.mode
            );
            Ok(())
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::FAILURE
        }
    }
}
