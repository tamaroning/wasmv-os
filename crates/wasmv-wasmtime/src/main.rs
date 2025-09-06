use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;
use tracing_subscriber::{filter::EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};
use wasmtime::{Engine, Module, Store};
use wasmv::{
    self,
    wasi::{preview1::wasi_snapshot_preview1, WasiCtx},
};

#[derive(Parser)]
struct Cli {
    /// Path to the WASM module to run.
    path: PathBuf,
    /// Start function to invoke defined in the WASM module.
    #[clap(long)]
    invoke: Option<String>,
    /// Enable network
    #[clap(long, default_value_t = false)]
    network: bool,
    /// Enable filesystem
    #[clap(long, default_value_t = false)]
    preopen_dir: bool,
    /// Inherit environment variables from the host
    #[clap(long, default_value_t = true)]
    inherit_envvars: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let subscriber = tracing_subscriber::Registry::default()
        .with(fmt::layer())
        .with(EnvFilter::from_default_env());
    subscriber.try_init()?;

    run_wasmtime(&cli).await
}

async fn run_wasmtime(cli: &Cli) -> Result<()> {
    let filecont = std::fs::read(&cli.path)?;

    let mut config = wasmtime::Config::new();
    config.async_support(true);
    let engine = Engine::new(&config).unwrap();

    let mut wasi = WasiCtx::new();
    wasi = wasi.with_filesystem().await;
    if cli.preopen_dir {
        wasi = wasi.with_preopen_dir().await;
    }
    if cli.network {
        wasi = wasi.with_network()?;
    }
    if cli.inherit_envvars {
        wasi = wasi.with_environment(std::env::vars().collect());
    }
    let mut store = Store::new(&engine, wasi);

    let mut linker: wasmtime::Linker<WasiCtx> = wasmtime::Linker::new(&engine);
    wasi_snapshot_preview1::add_to_linker(&mut linker, |cx| cx)?;

    let main_module = Module::new(&engine, filecont)?;
    let main_instance = linker.instantiate_async(&mut store, &main_module).await?;

    let invoke = cli.invoke.clone().unwrap_or_else(|| "_start".to_string());
    let start_func = main_instance
        .get_typed_func::<(), ()>(&mut store, &invoke)
        .map_err(|e| {
            anyhow::anyhow!(format!(
                "Failed to get the start function (Wasmtime: {})",
                e
            ))
        })?;
    tracing::info!("Starting a function: {}", invoke);
    start_func.call_async(&mut store, ()).await.map_err(|e| {
        anyhow::anyhow!(format!(
            "Failed to call the start function (Wasmtime: {})",
            e
        ))
    })?;

    Ok(())
}
