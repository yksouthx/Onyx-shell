mod compositor;
mod xdg_shell;

use crate::OnyxLand;

//
// Wl Seat
//

use smithay::input::{Seat, SeatHandler, SeatState};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::wayland::output::OutputHandler;

impl SeatHandler for OnyxLand {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<OnyxLand> {
        &mut self.seat_state
    }

    fn cursor_image(
        &mut self,
        _seat: &Seat<Self>,
        _image: smithay::input::pointer::CursorImageStatus,
    ) {
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        let _ = (seat, focused);
    }
}

//
// Wl Output & Xdg Output
//

impl OutputHandler for OnyxLand {}

smithay::delegate_compositor!(OnyxLand);
smithay::delegate_shm!(OnyxLand);
smithay::delegate_xdg_shell!(OnyxLand);
smithay::delegate_output!(OnyxLand);
smithay::delegate_seat!(OnyxLand);
