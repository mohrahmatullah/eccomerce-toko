//! Binary `api`: server HTTP + worker (FRD §8.1). Kerangka awal; bootstrap penuh di tugas 4.3.

use clap::{Parser, ValueEnum};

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
}

fn main() {
    let cli = Cli::parse();
    println!(
        "api scaffold: mode={:?} (belum diimplementasikan)",
        cli.mode
    );
}
