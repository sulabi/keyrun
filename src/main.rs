use anyhow::{Context, Result};
use tracing::{Level, debug};
use tracing_subscriber::FmtSubscriber;
use wayland_client::Connection;

fn main() -> Result<()> {
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::TRACE)
        .finish();
    tracing::subscriber::set_global_default(subscriber).expect("setting default subscriber failed");

    let _con = Connection::connect_to_env().context("Could not connect to wayland env")?;
    debug!("Connected to wayland");

    Ok(())
}
