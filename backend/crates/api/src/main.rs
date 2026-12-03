//! Binary `api`: server HTTP + worker (FRD §8.1) dan perintah operator.
//! Mode `worker` dan jalannya job dikerjakan di tugas 4.x.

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
    /// Cetak kontrak OpenAPI (untuk `openapi/openapi.json`).
    #[command(name = "openapi")]
    OpenApi,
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

async fn settings_set(key: &str, value: &str, by: &str) -> Result<(), String> {
    let config = api::config::Config::from_env()?;
    let value: serde_json::Value = serde_json::from_str(value)
        .map_err(|e| format!("VALIDATION_ERROR: nilai bukan JSON: {e}"))?;
    let pool = sqlx::PgPool::connect(&config.database_url)
        .await
        .map_err(|e| format!("INTERNAL_ERROR: koneksi database gagal: {e}"))?;
    let admin: Option<uuid::Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE role = 'ADMIN' AND email = $1::citext")
            .bind(by)
            .fetch_optional(&pool)
            .await
            .map_err(|e| format!("INTERNAL_ERROR: {e}"))?;
    let admin = admin.ok_or_else(|| format!("NOT_FOUND: admin {by} tidak ada"))?;
    let redis = match &config.redis_url {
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

async fn serve() -> Result<(), String> {
    let config = api::config::Config::from_env()?;
    cache::keys::init_pepper(config.password_pepper.as_bytes());
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(20)
        .connect(&config.database_url)
        .await
        .map_err(|e| format!("koneksi database gagal: {e}"))?;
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
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(|e| format!("server berhenti: {e}"))
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Some(Command::AdminCreate { email, name }) => admin_create(&email, &name).await,
        Some(Command::OpenApi) => {
            println!("{}", api::openapi::json());
            Ok(())
        }
        Some(Command::SettingsSet { key, value, by }) => settings_set(&key, &value, &by).await,
        None => {
            tracing_subscriber::fmt().init();
            match cli.mode {
                Mode::Api | Mode::All => serve().await,
                Mode::Worker => Err("mode worker dikerjakan di tugas 4.1".into()),
            }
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
