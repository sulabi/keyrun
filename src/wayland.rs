use anyhow::{Context, Result, ensure};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    output::{OutputHandler, OutputState},
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
    },
    shell::{
        WaylandSurface,
        wlr_layer::{
            KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{
        Shm, ShmHandler,
        slot::{Buffer, SlotPool},
    },
};
use tracing::debug;
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle,
    globals::{GlobalList, GlobalListContents, registry_queue_init},
    protocol::{
        wl_keyboard::WlKeyboard,
        wl_output::{Transform, WlOutput},
        wl_registry::WlRegistry,
        wl_seat::WlSeat,
        wl_shm,
        wl_surface::WlSurface,
    },
};

pub fn create_overlay() -> Result<Overlay> {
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

    let shm = Shm::bind(&globals, &qh).context("Failed to bind shm")?;
    let mut state = WaylandState::new(&globals, &qh, shm);

    while !state.configured && !state.closed {
        queue.blocking_dispatch(&mut state)?;
    }

    ensure!(state.configured, "Layer surface closed before configured");

    let mut pool = SlotPool::new(4, &state.shm)?;
    let (buffer, canvas) = pool.create_buffer(1, 1, 4, wl_shm::Format::Argb8888)?;
    canvas.fill(0);

    buffer.attach_to(layer.wl_surface())?;
    layer.commit();

    queue.roundtrip(&mut state)?;
    debug!("Committed overlay buffer to layer");

    let seat = state
        .seats
        .seats()
        .find(|seat| state.seats.info(seat).is_some_and(|info| info.has_keyboard))
        .context("Seat does not include keyboard")?;

    let _keyboard = state.seats.get_keyboard(&qh, &seat, None)?;

    Ok(Overlay {
        state,
        queue,
        _layer: layer,
        _buffer: buffer,
        _keyboard,
    })
}

pub struct Overlay {
    queue: EventQueue<WaylandState>,
    state: WaylandState,

    _layer: LayerSurface,
    _buffer: Buffer,
    _keyboard: WlKeyboard,
}
impl Overlay {
    pub fn next_key(&mut self) -> Result<Option<KeyEvent>> {
        self.state.next_key(&mut self.queue)
    }
}

struct WaylandState {
    outputs: OutputState,
    configured: bool,
    closed: bool,

    shm: Shm,
    seats: SeatState,

    first_key: Option<KeyEvent>,
}
impl WaylandState {
    fn new(globals: &GlobalList, qh: &QueueHandle<Self>, shm: Shm) -> Self {
        Self {
            outputs: OutputState::new(globals, qh),
            configured: false,
            closed: false,

            shm,
            seats: SeatState::new(globals, qh),

            first_key: None,
        }
    }

    fn next_key(&mut self, queue: &mut EventQueue<Self>) -> Result<Option<KeyEvent>> {
        while self.first_key.is_none() && !self.closed {
            queue.blocking_dispatch(self)?;
        }

        Ok(self.first_key.take())
    }
}

impl ShmHandler for WaylandState {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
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

impl SeatHandler for WaylandState {
    fn seat_state(&mut self) -> &mut smithay_client_toolkit::seat::SeatState {
        &mut self.seats
    }
    fn new_capability(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _seat: WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard {
            debug!("Wayland seat has keyboard capability")
        }
    }

    fn new_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: WlSeat) {}

    fn remove_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: WlSeat) {}
    fn remove_capability(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _seat: WlSeat,
        _capability: Capability,
    ) {
    }
}

impl KeyboardHandler for WaylandState {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: &WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
    }

    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: &WlSurface,
        _: u32,
    ) {
    }
    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        key: KeyEvent,
    ) {
        if !self.closed {
            self.first_key.get_or_insert(key);
        }
    }
    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        _: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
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
