use anyhow::Result;
use tracing::{Level, info};
use tracing_subscriber::FmtSubscriber;

mod wayland;

fn main() -> Result<()> {
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::TRACE)
        .finish();
    tracing::subscriber::set_global_default(subscriber).expect("Setting default subscriber failed");

    let mut overlay = wayland::create_overlay()?;
    let next_key = overlay.next_key()?;
    info!("keypress = {:?}", &next_key);

    Ok(())
}
