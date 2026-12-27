use anyhow::Result;
use tracing::Level;
use tracing_subscriber::FmtSubscriber;

mod wayland;

fn main() -> Result<()> {
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::TRACE)
        .finish();
    tracing::subscriber::set_global_default(subscriber).expect("Setting default subscriber failed");

    wayland::create_overlay()?;

    Ok(())
}
