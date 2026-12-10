//! Where a file dropped on the canvas lands: centred under the point it was let go at, inside the
//! frame there. A file dragged in from another app brings the window no pointer events on macOS,
//! so egui's pointer at the drop is the one from before the drag, or none: the drop asks the
//! system where the pointer is ([`crate::Services::pointer_in_window`]). With no position at all
//! the file lands in the middle of the view, where it can be seen, instead of at the page's 0, 0.

use egui::{Event, Pos2, RawInput};
use figcraft_doc::NodeId;
use figcraft_engine::Session;
use serde_json::json;

use crate::devmode_tail_tests::DroppedBytes;
use crate::layers_drag_tests::Ui;

/// A 4×4 red PNG.
fn png() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255])).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// The system's pointer as the platform reports it, in window points.
struct SystemPointer(Pos2);

impl crate::Services for SystemPointer {
    fn pointer_in_window(&self, _ctx: &egui::Context) -> Option<Pos2> {
        Some(self.0)
    }
}

/// Drops a file on the window with `events` in the same frame, then lets the import run.
/// The imported layer (the import selects it).
fn drop_file(u: &mut Ui, name: &str, bytes: Vec<u8>, events: Vec<Event>) -> NodeId {
    let file = std::sync::Arc::new(DroppedBytes(std::path::Path::new("figcraft-drop-position").join(name), bytes)) as egui::DroppedFileHandle;
    u.frame_raw(RawInput { events, dropped_files: vec![file], ..Default::default() });
    for _ in 0..4 {
        u.frame(vec![]);
    }
    let selection = &u.app.session.ds().unwrap().selection;
    assert_eq!(selection.len(), 1, "the file is imported and selected: {selection:?}");
    selection[0]
}

/// Drops `Photo.png` on the window with `events` in the same frame, then lets the import run.
fn drop_photo(u: &mut Ui, events: Vec<Event>) -> NodeId {
    drop_file(u, "Photo.png", png(), events)
}

/// The middle of layer `id` on the page.
fn middle(u: &Ui, id: NodeId) -> (f64, f64) {
    let b = u.app.session.doc().unwrap().world_bounds(id).unwrap();
    ((b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0)
}

/// Whether page points `a` and `b` are within a unit of each other (the drop rounds to whole units).
fn near(a: (f64, f64), b: figcraft_geom::Point) -> bool {
    (a.0 - b.x).abs() <= 1.0 && (a.1 - b.y).abs() <= 1.0
}

#[test]
fn a_file_dropped_with_no_pointer_position_lands_in_the_middle_of_the_view() {
    let mut u = Ui::new(Session::new());
    u.app.session.ds_mut().unwrap().view.cx = 5000.0;
    u.app.session.ds_mut().unwrap().view.cy = 3000.0;
    u.frame(vec![Event::PointerGone]);
    let view = u.app.to_page(u.app.canvas.rect.center());
    let photo = drop_photo(&mut u, vec![]);
    assert!(near(middle(&u, photo), view), "not at the page's 0, 0, out of view");

    // With the pointer over the canvas, the file lands centred under it.
    let at = u.app.canvas.rect.min + egui::vec2(100.0, 80.0);
    let under = u.app.to_page(at);
    let photo = drop_photo(&mut u, vec![Event::PointerMoved(at)]);
    assert!(near(middle(&u, photo), under));
}

/// macOS: the pointer moved over the window before the drag (or the window was raised under it
/// during the drag), then the file was let go somewhere else with no pointer event in between.
#[test]
fn a_file_lands_where_it_was_let_go_not_where_the_window_last_saw_the_pointer() {
    let mut u = Ui::new(Session::new());
    let seen = u.app.canvas.rect.min + egui::vec2(60.0, 60.0);
    u.frame(vec![Event::PointerMoved(seen)]);
    let let_go = u.app.canvas.rect.max - egui::vec2(120.0, 90.0);
    u.app.services = Box::new(SystemPointer(let_go));
    let photo = drop_photo(&mut u, vec![]);
    assert!(near(middle(&u, photo), u.app.to_page(let_go)), "under the pointer at the drop: {:?}", middle(&u, photo));
}

#[test]
fn a_file_let_go_over_a_frame_goes_into_it_under_the_pointer() {
    let mut s = Session::new();
    let frame = s.execute("node.create", &json!({"type": "frame", "x": 40, "y": 30, "width": 200, "height": 150})).unwrap()["id"]
        .as_u64()
        .map(NodeId)
        .unwrap();
    let mut u = Ui::new(s);
    u.frame(vec![]);
    let at = u.app.to_screen(140.0, 105.0);
    let photo = drop_photo(&mut u, vec![Event::PointerMoved(at)]);
    let doc = u.app.session.doc().unwrap();
    assert_eq!(doc.node(photo).unwrap().parent, Some(frame), "a child of the frame under the pointer");
    assert!(near(middle(&u, photo), u.app.to_page(at)), "still under the pointer: {:?}", middle(&u, photo));
}

/// A table keeps its top-left corner at the drop point: `center` and `drop` are for SVG and images.
#[test]
fn csv_dropped_on_a_board_lands_at_the_pointer_and_reports_truncation() {
    let mut session = Session::new();
    session.execute("file.newBoard", &serde_json::json!({})).unwrap();
    let mut u = Ui::new(session);
    let at = u.app.canvas.rect.center();
    let pos = u.app.to_page(at);
    let csv = vec!["cell"; figcraft_engine::board_table::MAX_COLUMNS + 1].join(",");
    let table = drop_file(&mut u, "example.csv", csv.into_bytes(), vec![Event::PointerMoved(at)]);
    let b = u.app.session.doc().unwrap().world_bounds(table).unwrap();
    assert_eq!((b.x0, b.y0), (pos.x, pos.y));
    assert!(u.app.ui.import_report.is_some(), "the extra column is reported");
}
