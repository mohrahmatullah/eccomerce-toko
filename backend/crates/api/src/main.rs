//! Binary `api`: server HTTP + worker (FRD §8.1) dan perintah operator.
//! Satu binary, tiga mode: `api`, `worker`, `all` (FRD §1.4).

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
    /// Lint CI: rute di grup terproteksi tanpa extractor autentikasi (keluar kode 1 bila ada).
    #[command(name = "lint:routes")]
    LintRoutes,
    /// Cetak kontrak OpenAPI (untuk `openapi/openapi.json`).
    #[command(name = "openapi")]
    OpenApi,
    /// Cetak katalog kode galat (`openapi/error_codes.json`), sumber pemeriksaan mapper klien (DOD-07).
    #[command(name = "error-codes")]
    ErrorCodes,
    /// [DERIVED] Cabut semua sesi (refresh token + cookie admin) dan tolak access token lama (`auth_min_iat`).
    #[command(name = "sessions:revoke-all")]
    SessionsRevokeAll {
        /// Email admin untuk riwayat pengaturan (opsional).
        #[arg(long)]
        by: Option<String>,
    },
    /// [DERIVED] Ubah satu setting atas nama admin (validasi + riwayat + invalidasi cache).
    #[command(name = "settings:set")]
    SettingsSet {
        #[arg(long)]
        key: String,
        /// Nilai JSON, mis. `true` atau `"1.2.0"`.
        #[arg(long)]
        value: String,
        /// Email admin yang tercatat di riwayat.
        #[arg(long)]
        by: String,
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

async fn sessions_revoke_all(by: Option<&str>) -> Result<(), String> {
    let database_url = require_env("DATABASE_URL")?;
    let pool = sqlx::PgPool::connect(&database_url)
        .await
        .map_err(|e| format!("INTERNAL_ERROR: koneksi database gagal: {e}"))?;
    let operator = match by {
        Some(email) => Some(
            sqlx::query_scalar::<_, uuid::Uuid>(
                "SELECT id FROM users WHERE role = 'ADMIN' AND email = $1::citext",
            )
            .bind(email)
            .fetch_optional(&pool)
            .await
            .map_err(|e| format!("INTERNAL_ERROR: {e}"))?
            .ok_or_else(|| format!("NOT_FOUND: admin {email} tidak ada"))?,
        ),
        None => None,
    };
    let n = cli::sessions_revoke_all(&pool, chrono::Utc::now(), operator)
        .await
        .map_err(|e| e.to_string())?;
    println!("sesi dicabut: {n} refresh token; access token lama ditolak");
    Ok(())
}

async fn settings_set(key: &str, value: &str, by: &str) -> Result<(), String> {
    let database_url = require_env("DATABASE_URL")?;
    let redis_url = std::env::var("REDIS_URL").ok().filter(|v| !v.is_empty());
    let value: serde_json::Value = serde_json::from_str(value)
        .map_err(|e| format!("VALIDATION_ERROR: nilai bukan JSON: {e}"))?;
    let pool = sqlx::PgPool::connect(&database_url)
        .await
        .map_err(|e| format!("INTERNAL_ERROR: koneksi database gagal: {e}"))?;
    let admin: Option<uuid::Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE role = 'ADMIN' AND email = $1::citext")
            .bind(by)
            .fetch_optional(&pool)
            .await
            .map_err(|e| format!("INTERNAL_ERROR: {e}"))?;
    let admin = admin.ok_or_else(|| format!("NOT_FOUND: admin {by} tidak ada"))?;
    let redis = match &redis_url {
        Some(url) => cache::redis::RedisCache::connect(url).await.ok(),
        None => None,
    };
    services::settings::SettingsService::new(pool, redis)
        .update(key, value, admin)
        .await
        .map_err(|e| format!("{}: {e}", e.code()))?;
    println!("setting {key} diubah");
    Ok(())
}

/// Berhenti pada Ctrl-C atau SIGTERM (orkestrator kontainer).
async fn shutdown_signal() {
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("pasang handler SIGTERM");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
}

/// Jalankan proses menurut `--mode`: `api` (HTTP), `worker` (job), `all` (keduanya dalam satu proses).
async fn serve(mode: Mode) -> Result<(), String> {
    let config = api::config::Config::from_env_with(matches!(mode, Mode::Api | Mode::All))?;
    cache::keys::init_pepper(config.password_pepper.as_bytes());
    db::fraud::init_pepper(config.password_pepper.as_bytes());
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(20)
        .connect(&config.database_url)
        .await
        .map_err(|e| format!("koneksi database gagal: {e}"))?;

    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    let worker = matches!(mode, Mode::Worker | Mode::All)
        .then(|| tokio::spawn(worker::service::run(pool.clone(), stop_rx.clone())));

    let http_result = if matches!(mode, Mode::Api | Mode::All) {
        serve_http(config, pool).await
    } else {
        shutdown_signal().await;
        Ok(())
    };
    let _ = stop_tx.send(true);
    if let Some(w) = worker {
        let _ = w.await;
    }
    http_result
}

async fn serve_http(config: api::config::Config, pool: sqlx::PgPool) -> Result<(), String> {
    let redis = match &config.redis_url {
        Some(url) => match cache::redis::RedisCache::connect(url).await {
            Ok(r) => Some(r),
            Err(e) => {
                tracing::warn!(error = %e, "Redis tidak terjangkau saat start; berjalan dalam mode degradasi");
                Some(cache::redis::RedisCache::disconnected())
            }
        },
        None => None,
    };
    let addr = config.bind_addr;
    let state = api::state::Inner::new(config, pool, redis);
    let app = api::app::router(state).into_make_service_with_connect_info::<std::net::SocketAddr>();
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("gagal bind {addr}: {e}"))?;
    tracing::info!(%addr, "API mendengarkan");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|e| format!("server berhenti: {e}"))
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Some(Command::AdminCreate { email, name }) => admin_create(&email, &name).await,
        Some(Command::LintRoutes) => {
            let found = api::route_guard::lint_repo(env!("CARGO_MANIFEST_DIR"));
            if found.is_empty() {
                println!("route-guard-lint: OK");
                Ok(())
            } else {
                Err(found
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("\n"))
            }
        }
        Some(Command::ErrorCodes) => {
            let rows: Vec<serde_json::Value> = api::error::ErrorKind::ALL
                .iter()
                .map(|k| {
                    serde_json::json!({
                        "code": k.code(),
                        "status": k.status().as_u16(),
                        "message": k.message(),
                    })
                })
                .collect();
            serde_json::to_string_pretty(&rows)
                .map(|json| println!("{json}"))
                .map_err(|e| e.to_string())
        }
        Some(Command::OpenApi) => {
            println!("{}", api::openapi::json());
            Ok(())
        }
        Some(Command::SessionsRevokeAll { by }) => sessions_revoke_all(by.as_deref()).await,
        Some(Command::SettingsSet { key, value, by }) => settings_set(&key, &value, &by).await,
        None => {
            tracing_subscriber::fmt()
                .with_writer(api::redact::Redacting(std::io::stderr))
                .init();
            serve(cli.mode).await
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
