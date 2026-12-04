use std::{env, fs, path::PathBuf};
use clap::{Parser};
use serde::{Deserialize};
use anyhow::{Result, Context};

#[derive(Parser, Debug)]
#[command(version, about, long_about=None)]
struct Args {
    #[arg(short, long, default_value = "~/.config/ancr.toml")]
    config: String,
}

#[derive(Debug, Deserialize, Default)]
struct ServerConfig {
    addr: Option<String>,
    port: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct Config {
    cache_dir: String,
    server: Option<ServerConfig>,
}

fn main() -> Result<()> {
    let args = Args::parse();

    let config_path = if args.config.starts_with('~') {
        let home = env::var_os("HOME").expect("Error finding home directory.");
        PathBuf::from(home).join(&args.config[2..])
    } else {
        PathBuf::from(args.config)
    };

    let config_path = fs::canonicalize(config_path).expect("Error looking for config, does it exist?");
    let config_content = fs::read_to_string(&config_path).expect("Error loading config file, is it readable!");
    let config: Config = toml::from_str::<Config>(&config_content).context("Error parsing config file!")?;
    println!("> ancr");
    println!("> Config: {}", config_path.display());
    println!("> Cache directory: {}", config.cache_dir);

    let server = config.server.unwrap_or_default();
    let addr = server.addr.unwrap_or("127.0.0.1".to_string());
    let port = server.port.unwrap_or(8080);
    println!("> Server Address: {}", addr);
    println!("> Server Port: {}", port);

    Ok(())
}
