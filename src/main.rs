use anyhow::{Context, Result};
use wayland_client::Connection;

fn main() -> Result<()> {
    let _con = Connection::connect_to_env().context("Could not connect to wayland env")?;
    println!("Connected to wayland");

    Ok(())
}
