//! A stroke never changes a frame's size or position (Figma's rule: inside, center and outside
//! strokes only paint; with auto layout, strokes are excluded from the layout unless the frame
//! opts in with `strokesIncluded`). Edits go through the commands the Design panel runs:
//! `stroke.add` for its `+`, `node.set` for the weight and alignment fields.

use serde_json::{Value, json};

use crate::Session;
use crate::params::id_of;
use figcraft_doc::NodeId;

fn id(v: Value) -> NodeId {
    id_of(&v["id"]).unwrap()
}

fn ex(s: &mut Session, cmd: &str, p: Value) -> Value {
    s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"))
}

fn set(s: &mut Session, node: NodeId, props: Value) {
    ex(s, "node.set", json!({"id": node, "props": props}));
}

/// `(x, y, width, height)` of `node`, x/y relative to its parent.
fn geom(s: &Session, node: NodeId) -> (f64, f64, f64, f64) {
    let n = s.doc().unwrap().node(node).unwrap();
    let c = n.transform.as_coeffs();
    (c[4], c[5], n.width, n.height)
}

/// A top-level frame (the artboard) and, when `nested`, a frame inside it; the frame under test
/// gets auto layout with one 30 × 20 child and the given sizing on both axes when `sizing` is set.
fn scene(nested: bool, sizing: Option<&str>) -> (Session, NodeId, NodeId) {
    let mut s = Session::new();
    let root = id(ex(&mut s, "frame.create", json!({"x": 10, "y": 20, "width": 200, "height": 100})));
    let f = if nested { id(ex(&mut s, "frame.create", json!({"parent": root, "x": 5, "y": 7, "width": 80, "height": 40}))) } else { root };
    if let Some(sizing) = sizing {
        set(&mut s, f, json!({"layout": "horizontal", "padding": 0, "gap": 0}));
        ex(&mut s, "shape.rectangle", json!({"parent": f, "x": 0, "y": 0, "width": 30, "height": 20}));
        set(&mut s, f, json!({"sizingH": sizing, "sizingV": sizing}));
    }
    (s, root, f)
}

#[test]
fn adding_and_editing_a_stroke_keeps_the_frame_size() {
    for sizing in [None, Some("fixed"), Some("hug")] {
        for nested in [false, true] {
            for align in ["inside", "center", "outside"] {
                let (mut s, root, f) = scene(nested, sizing);
                let before = (geom(&s, f), geom(&s, root));
                let case = format!("auto layout {sizing:?}, nested {nested}, {align}");
                // The panel's `+` on a frame without strokes.
                ex(&mut s, "stroke.add", json!({"ids": [f], "replace": true}));
                assert_eq!((geom(&s, f), geom(&s, root)), before, "{case}: adding the stroke");
                set(&mut s, f, json!({"strokeAlign": align}));
                set(&mut s, f, json!({"strokeWeight": 8}));
                assert_eq!((geom(&s, f), geom(&s, root)), before, "{case}: weight 8");
                set(&mut s, f, json!({"strokeSides": [1, 2, 3, 4]}));
                assert_eq!((geom(&s, f), geom(&s, root)), before, "{case}: individual weights");
            }
        }
    }
}

#[test]
fn a_hugging_parent_keeps_its_size_when_a_child_frame_gets_a_stroke() {
    let mut s = Session::new();
    let parent = id(ex(&mut s, "frame.create", json!({"x": 0, "y": 0, "width": 200, "height": 100})));
    set(&mut s, parent, json!({"layout": "vertical", "padding": 10, "gap": 5}));
    let child = id(ex(&mut s, "frame.create", json!({"parent": parent, "x": 0, "y": 0, "width": 10, "height": 10})));
    set(&mut s, child, json!({"layout": "horizontal", "padding": 4, "gap": 0}));
    ex(&mut s, "shape.rectangle", json!({"parent": child, "x": 0, "y": 0, "width": 30, "height": 20}));
    set(&mut s, child, json!({"sizingH": "hug", "sizingV": "hug"}));
    set(&mut s, parent, json!({"sizingH": "hug", "sizingV": "hug"}));
    let before = (geom(&s, parent), geom(&s, child));
    assert_eq!(before.0, (0.0, 0.0, 58.0, 48.0));
    ex(&mut s, "stroke.add", json!({"ids": [child], "replace": true}));
    set(&mut s, child, json!({"strokeWeight": 6}));
    assert_eq!((geom(&s, parent), geom(&s, child)), before);
}

#[test]
fn included_strokes_still_take_space_when_the_frame_opts_in() {
    let (mut s, _, f) = scene(false, Some("hug"));
    ex(&mut s, "stroke.add", json!({"ids": [f], "replace": true}));
    set(&mut s, f, json!({"strokeWeight": 4, "strokeAlign": "inside"}));
    assert_eq!(geom(&s, f), (10.0, 20.0, 30.0, 20.0));
    set(&mut s, f, json!({"strokesIncluded": true}));
    assert_eq!(geom(&s, f), (10.0, 20.0, 38.0, 28.0), "inside stroke included like padding");
    // Center and outside strokes never take space, included or not.
    for align in ["center", "outside"] {
        set(&mut s, f, json!({"strokeAlign": align}));
        assert_eq!(geom(&s, f), (10.0, 20.0, 30.0, 20.0), "{align}");
    }
}
