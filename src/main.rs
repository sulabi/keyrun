use anyhow::{Context, Result, ensure};
use smithay_client_toolkit::shell::wlr_layer::{
    LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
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

    let (globals, queue) =
        registry_queue_init::<WaylandState>(&conn).context("Failed to read wayland registry")?;

    let contents = globals.contents();
    for interface in ["wl_seat", "zwlr_layer_shell_v1"] {
        ensure!(
            &contents.with_list(|list| { list.iter().any(|global| global.interface == interface) }),
            "Compositor does not include {interface}"
        );
    }

    let _layer_shell =
        LayerShell::bind(&globals, &queue.handle()).context("Failed to bind layer_shell")?;

    debug!("Bound layer shell");

    Ok(())
}

struct WaylandState;

impl LayerShellHandler for WaylandState {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _layer: &LayerSurface) {}
    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _layer: &LayerSurface,
        _configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
    }
}
smithay_client_toolkit::delegate_dispatch2!(WaylandState);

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
