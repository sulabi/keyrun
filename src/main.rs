use anyhow::{Context, Result, ensure};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    output::{OutputHandler, OutputState},
    shell::{
        WaylandSurface,
        wlr_layer::{
            KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
};
use tracing::{Level, debug};
use tracing_subscriber::FmtSubscriber;
use wayland_client::{
    Connection, Dispatch, QueueHandle,
    globals::{GlobalList, GlobalListContents, registry_queue_init},
    protocol::{
        wl_output::{Transform, WlOutput},
        wl_registry::WlRegistry,
        wl_surface::WlSurface,
    },
};

fn main() -> Result<()> {
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::TRACE)
        .finish();
    tracing::subscriber::set_global_default(subscriber).expect("Setting default subscriber failed");

    let conn = Connection::connect_to_env().context("Failed not connect to wayland env")?;
    debug!("Connected to wayland");

    let (globals, mut queue) =
        registry_queue_init::<WaylandState>(&conn).context("Failed to read wayland registry")?;

    let qh = queue.handle();

    let contents = globals.contents();
    for interface in ["wl_seat", "zwlr_layer_shell_v1"] {
        ensure!(
            &contents.with_list(|list| { list.iter().any(|global| global.interface == interface) }),
            "Compositor does not include {interface}"
        );
    }

    let layer_shell = LayerShell::bind(&globals, &qh).context("Failed to bind layer shell")?;
    debug!("Binded layer shell");

    let compositor =
        CompositorState::bind(&globals, &qh).context("Failed to bind compositor state")?;
    debug!("Binded compositor state");

    let surface = compositor.create_surface(&qh);
    let layer =
        layer_shell.create_layer_surface(&qh, surface, Layer::Overlay, Some("keyrun"), None);

    layer.set_size(1, 1);
    layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    layer.commit();

    let mut state = WaylandState::new(&globals, &qh);

    while !state.configured && !state.closed {
        queue.blocking_dispatch(&mut state)?;
    }

    ensure!(state.configured, "Layer surface closed before configured");

    Ok(())
}

struct WaylandState {
    outputs: OutputState,
    configured: bool,
    closed: bool,
}
impl WaylandState {
    fn new(globals: &GlobalList, qh: &QueueHandle<Self>) -> Self {
        Self {
            outputs: OutputState::new(globals, qh),
            configured: false,
            closed: false,
        }
    }
}

impl LayerShellHandler for WaylandState {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _layer: &LayerSurface) {
        self.closed = true
    }
    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _layer: &LayerSurface,
        _configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        self.configured = true;
        debug!(size = ?&_configure.new_size, "Layer surface configured");
    }
}
impl Dispatch<WlRegistry, GlobalListContents> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &WlRegistry,
        _event: <WlRegistry as wayland_client::Proxy>::Event,
        _data: &GlobalListContents,
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
    }
}
impl CompositorHandler for WaylandState {
    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _time: u32,
    ) {
    }
    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _output: &WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _output: &WlOutput,
    ) {
    }
    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _new_transform: Transform,
    ) {
    }
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _new_factor: i32,
    ) {
    }
}
impl OutputHandler for WaylandState {
    fn update_output(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _output: WlOutput) {}
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _output: WlOutput) {}
    fn output_destroyed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _output: WlOutput) {
    }
}

smithay_client_toolkit::delegate_dispatch2!(WaylandState);
