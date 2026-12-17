//! Cmd/Ctrl+E on the canvas flattens the selection and applies its turn: a turned rectangle, on
//! the page or inside a turned group, becomes a vector standing straight on the page, and one
//! Cmd/Ctrl+Z brings the rectangle back.

use egui::{Key, Modifiers};
use figcraft_doc::{NodeId, NodeKind};
use figcraft_engine::Session;
use figcraft_geom::Affine;
use serde_json::json;

use crate::layers_drag_tests::Ui;
use crate::shortcuts_tests::press;

fn id(v: serde_json::Value) -> NodeId {
    NodeId(v["id"].as_u64().unwrap())
}

/// Whether `xf` neither turns, flips, skews nor scales.
fn straight(xf: Affine) -> bool {
    let [a, b, c, d, _, _] = xf.as_coeffs();
    (a - 1.0).abs() < 1e-9 && b.abs() < 1e-9 && c.abs() < 1e-9 && (d - 1.0).abs() < 1e-9
}

/// Select `r`, press Cmd/Ctrl+E and check the vector that replaces it stands straight on the page
/// over the turned rectangle's bounds; then Cmd/Ctrl+Z.
fn cmd_e_straightens(s: Session, r: NodeId) {
    let turned = s.doc().unwrap().world_transform(r);
    let bb = s.doc().unwrap().world_bounds(r).unwrap();
    assert!(!straight(turned));
    let mut u = Ui::new(s);
    u.app.run("select.set", json!({"ids": [r]}));
    press(&mut u, Key::E, Modifiers::COMMAND);
    let doc = u.app.session.doc().unwrap();
    assert!(doc.node(r).is_none(), "Cmd+E flattened the rectangle");
    let [v] = u.app.session.selection()[..] else { panic!("one layer selected") };
    assert!(matches!(doc.node(v).unwrap().kind, NodeKind::Vector { .. }));
    let w = doc.world_transform(v);
    assert!(straight(w), "rotation 0 on the page: {w:?}");
    let got = doc.world_bounds(v).unwrap();
    for (a, b) in [(got.x0, bb.x0), (got.y0, bb.y0), (got.x1, bb.x1), (got.y1, bb.y1)] {
        assert!((a - b).abs() < 1e-6, "its box is the turned rectangle's bounds: {got:?} vs {bb:?}");
    }
    press(&mut u, Key::Z, Modifiers::COMMAND);
    let doc = u.app.session.doc().unwrap();
    assert!(doc.node(v).is_none() && doc.world_transform(r) == turned, "one undo brings the turned rectangle back");
}

#[test]
fn cmd_e_flattens_a_turned_rectangle_straight() {
    let mut s = Session::new();
    let r = id(s.execute("shape.rectangle", &json!({"x": 100, "y": 50, "width": 80, "height": 40})).unwrap());
    s.execute("node.set", &json!({"id": r, "props": {"rotation": 30}})).unwrap();
    cmd_e_straightens(s, r);
}

#[test]
fn cmd_e_flattens_a_rectangle_in_a_turned_group_straight() {
    let mut s = Session::new();
    let r = id(s.execute("shape.rectangle", &json!({"x": 100, "y": 50, "width": 80, "height": 40})).unwrap());
    let e = id(s.execute("shape.ellipse", &json!({"x": 200, "y": 50, "width": 40, "height": 40})).unwrap());
    let g = id(s.execute("object.group", &json!({"ids": [r, e]})).unwrap());
    s.execute("node.set", &json!({"id": g, "props": {"rotation": 30}})).unwrap();
    cmd_e_straightens(s, r);
}
