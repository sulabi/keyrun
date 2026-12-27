use anyhow::{Context, Result, ensure};
use tracing::{Level, debug};
use tracing_subscriber::FmtSubscriber;
use wayland_client::{
    Connection, Dispatch, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry,
};

fn main() -> Result<()> {
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::TRACE)
        .finish();
    tracing::subscriber::set_global_default(subscriber).expect("setting default subscriber failed");

    let conn = Connection::connect_to_env().context("Could not connect to wayland env")?;
    debug!("Connected to wayland");

    let (globals, _queue) =
        registry_queue_init::<WaylandState>(&conn).context("Failed to read wayland registry")?;

    let contents = globals.contents();
    for interface in ["wl_seat", "zwlr_layer_shell_v1"] {
        ensure!(
            &contents.with_list(|list| { list.iter().any(|global| global.interface == interface) }),
            "Compositor does not include {interface}"
        );
    }

    Ok(())
}

struct WaylandState;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_registry::WlRegistry,
        _event: <wl_registry::WlRegistry as wayland_client::Proxy>::Event,
        _data: &GlobalListContents,
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
    }
}
