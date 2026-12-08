use std::{
    collections::{BTreeMap, HashSet},
    ffi::OsString,
    sync::Arc,
};

use onyx_land::{Rect, WindowId, WindowManager};

use smithay::{
    desktop::{PopupManager, Space, Window, WindowSurfaceType},
    input::{Seat, SeatState},
    reexports::{
        calloop::{EventLoop, Interest, LoopSignal, Mode, PostAction, generic::Generic},
        wayland_server::{
            Display, DisplayHandle,
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::wl_surface::WlSurface,
        },
    },
    utils::{Logical, Point},
    wayland::{
        compositor::{CompositorClientState, CompositorState},
        output::OutputManagerState,
        shell::xdg::XdgShellState,
        shm::ShmState,
        socket::ListeningSocketSource,
    },
};

pub struct OnyxLand {
    pub start_time: std::time::Instant,
    pub socket_name: OsString,
    pub display_handle: DisplayHandle,

    pub space: Space<Window>,
    pub loop_signal: LoopSignal,

    // Smithay State
    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub shm_state: ShmState,
    pub _output_manager_state: OutputManagerState,
    pub seat_state: SeatState<OnyxLand>,
    pub popups: PopupManager,

    pub seat: Seat<Self>,

    /// ONYX-owned policy for output geometry, workspaces, and window layouts.
    pub window_manager: WindowManager,
    pub windows: BTreeMap<WindowId, Window>,
    pub next_window_id: u64,
    pub suppressed_shortcuts: HashSet<u32>,
}

impl OnyxLand {
    pub fn new(event_loop: &mut EventLoop<Self>, display: Display<Self>) -> Self {
        let start_time = std::time::Instant::now();

        let dh = display.handle();

        // Here we initialize implementations of some wayland protocols
        // Some of them require us to implement traits on the OnyxLand state,
        // you can find those implementations in the `crate::handlers` module

        // Initialize protocols needed for displaying windows
        let compositor_state = CompositorState::new::<Self>(&dh);
        let xdg_shell_state = XdgShellState::new::<Self>(&dh);
        let shm_state = ShmState::new::<Self>(&dh, vec![]);
        let popups = PopupManager::default();

        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&dh);

        // A seat is a group of keyboards, pointer and touch devices.
        // A seat typically has a pointer and maintains a keyboard focus and a pointer focus.
        let mut seat_state = SeatState::new();
        let mut seat: Seat<Self> = seat_state.new_wl_seat(&dh, "winit");

        // Notify clients that we have a keyboard, for the sake of the example we assume that keyboard is always present.
        // You may want to track keyboard hot-plug in real compositor.
        seat.add_keyboard(Default::default(), 200, 25).unwrap();

        // Notify clients that we have a pointer (mouse)
        // Here we assume that there is always pointer plugged in
        seat.add_pointer();

        // A space represents a two-dimensional plane. Windows and Outputs can be mapped onto it.
        //
        // Windows get a position and stacking order through mapping.
        // Outputs become views of a part of the Space and can be rendered via Space::render_output.
        let space = Space::default();

        // Setup a wayland socket that will be used to accept clients
        let socket_name = Self::init_wayland_listener(display, event_loop);

        // Get the loop signal, used to stop the event loop
        let loop_signal = event_loop.get_signal();

        Self {
            start_time,
            display_handle: dh,

            space,
            loop_signal,
            socket_name,

            compositor_state,
            xdg_shell_state,
            shm_state,
            _output_manager_state: output_manager_state,
            seat_state,
            popups,
            seat,
            window_manager: WindowManager::default(),
            windows: BTreeMap::new(),
            next_window_id: 1,
            suppressed_shortcuts: HashSet::new(),
        }
    }

    pub fn register_output(&mut self, name: &str, width: i32, height: i32) {
        if let Some(geometry) = Rect::new(0, 0, width, height) {
            self.window_manager.add_output(name, geometry);
            self.arrange_windows(name);
        }
    }

    pub fn arrange_windows(&mut self, output: &str) {
        let visible = self
            .window_manager
            .layout(output, self.window_manager.active_workspace());
        let visible_locations: BTreeMap<_, _> = visible.into_iter().collect();
        let ids: Vec<_> = self.windows.keys().copied().collect();

        for id in ids {
            let Some(window) = self.windows.get(&id).cloned() else {
                continue;
            };
            if let Some(rect) = visible_locations.get(&id) {
                self.space
                    .map_element(window.clone(), (rect.x, rect.y), false);
                if let Some(toplevel) = window.toplevel() {
                    toplevel.with_pending_state(|state| {
                        state.size = Some((rect.width, rect.height).into());
                    });
                    toplevel.send_pending_configure();
                }
            } else {
                self.space.unmap_elem(&window);
            }
        }
    }

    pub fn switch_workspace(&mut self, workspace: u8) {
        if self.window_manager.switch_workspace(workspace).is_ok() {
            let outputs: Vec<_> = self.space.outputs().map(|output| output.name()).collect();
            for output in outputs {
                self.arrange_windows(&output);
            }
            let focused = self.window_manager.focused_window();
            let surface = focused
                .and_then(|id| self.windows.get(&id))
                .and_then(Window::toplevel)
                .map(|toplevel| toplevel.wl_surface().clone());
            if let Some(keyboard) = self.seat.get_keyboard() {
                keyboard.set_focus(self, surface, smithay::utils::SERIAL_COUNTER.next_serial());
            }
        }
    }

    fn init_wayland_listener(
        display: Display<OnyxLand>,
        event_loop: &mut EventLoop<Self>,
    ) -> OsString {
        // Creates a new listening socket, automatically choosing the next available `wayland` socket name.
        let listening_socket = ListeningSocketSource::new_auto().unwrap();

        // Get the name of the listening socket.
        // Clients will connect to this socket.
        let socket_name = listening_socket.socket_name().to_os_string();

        let loop_handle = event_loop.handle();

        loop_handle
            .insert_source(listening_socket, move |client_stream, _, state| {
                // Inside the callback, you should insert the client into the display.
                //
                // You may also associate some data with the client when inserting the client.
                state
                    .display_handle
                    .insert_client(client_stream, Arc::new(ClientState::default()))
                    .unwrap();
            })
            .expect("Failed to init the wayland event source.");

        // You also need to add the display itself to the event loop, so that client events will be processed by wayland-server.
        loop_handle
            .insert_source(
                Generic::new(display, Interest::READ, Mode::Level),
                |_, display, state| {
                    // Safety: we don't drop the display
                    unsafe {
                        display.get_mut().dispatch_clients(state).unwrap();
                    }
                    Ok(PostAction::Continue)
                },
            )
            .unwrap();

        socket_name
    }

    pub fn surface_under(
        &self,
        pos: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        self.space
            .element_under(pos)
            .and_then(|(window, location)| {
                window
                    .surface_under(pos - location.to_f64(), WindowSurfaceType::ALL)
                    .map(|(s, p)| (s, (p + location).to_f64()))
            })
    }
}

/// Data associated with a wayland client that connects to OnyxLand.
/// One instance of this type per client.
#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}
