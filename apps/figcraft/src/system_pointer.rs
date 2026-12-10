//! Where the system's pointer is, asked of the system rather than read from the window's pointer
//! events ([`figcraft_ui_egui::Services::pointer_in_window`]).
//!
//! While a file is dragged in from another app (Finder, a browser), macOS sends the window no
//! pointer events, and winit 0.30 hands over a drop with no position. egui then still has the
//! position from before the drag (or none), and a file let go elsewhere landed there. The system
//! knows where the pointer is at the drop, so the drop asks it.

/// The system's pointer in `ctx`'s window, in egui points. `None` where this system can't tell,
/// or the window's position isn't known (a minimised window).
pub fn in_window(ctx: &egui::Context) -> Option<egui::Pos2> {
    let window = ctx.input(|i| i.viewport().inner_rect)?;
    Some(to_window(on_desktop()?, window.min, ctx.zoom_factor()))
}

/// `pointer`, in points on the desktop (from the top-left corner of the main display, the space
/// winit places windows in), as egui points in the window whose content starts at `window_min`.
/// egui's own zoom (`zoom`, its `zoom_factor`) scales both: `window_min` is egui's
/// `ViewportInfo::inner_rect`, the window's position divided by it as well.
fn to_window(pointer: egui::Pos2, window_min: egui::Pos2, zoom: f32) -> egui::Pos2 {
    (pointer.to_vec2() / zoom - window_min.to_vec2()).to_pos2()
}

/// The pointer now, in points from the top-left corner of the main display: Quartz's global
/// display coordinates, which are the ones winit gives a window's position in.
#[cfg(target_os = "macos")]
fn on_desktop() -> Option<egui::Pos2> {
    use objc2_core_graphics::CGEvent;
    let now = CGEvent::new(None)?;
    let p = CGEvent::location(Some(&now));
    Some(egui::pos2(p.x as f32, p.y as f32))
}

/// The pointer on the desktop: not asked of the system here, where the window's own pointer is
/// what the drop uses.
#[cfg(not(target_os = "macos"))]
fn on_desktop() -> Option<egui::Pos2> {
    None
}
