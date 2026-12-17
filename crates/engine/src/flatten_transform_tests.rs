//! Flatten (Cmd/Ctrl+E) applies the layers' transforms: a turned or flipped layer becomes a vector
//! with rotation 0 whose points are the turned shape's, its box the shape's bounds, and it draws
//! exactly where the layer did. Inside a turned frame the vector is straight in the frame; inside
//! a turned group, which in Figma has no turn of its own, it is straight in the frame around the
//! group. One undo brings the layers back.

use figcraft_doc::{Node, NodeId, NodeKind};
use figcraft_geom::{Affine, Point, Rect};
use serde_json::{Value, json};

use crate::Session;
use crate::params::id_of;

fn made(s: &mut Session, cmd: &str, p: Value) -> NodeId {
    id_of(&s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"))["id"]).unwrap()
}

fn set(s: &mut Session, id: NodeId, props: Value) {
    s.execute("node.set", &json!({"id": id, "props": props})).unwrap();
}

fn node(s: &Session, id: NodeId) -> Node {
    s.doc().unwrap().node(id).unwrap().clone()
}

fn world(s: &Session, id: NodeId) -> Affine {
    s.doc().unwrap().world_transform(id)
}

/// Whether `xf` neither turns, flips, skews nor scales.
fn straight(xf: Affine) -> bool {
    let [a, b, c, d, _, _] = xf.as_coeffs();
    (a - 1.0).abs() < 1e-9 && b.abs() < 1e-9 && c.abs() < 1e-9 && (d - 1.0).abs() < 1e-9
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// The corners of layer `id`'s box on the page.
fn page_corners(s: &Session, id: NodeId) -> Vec<Point> {
    let n = node(s, id);
    let w = world(s, id);
    [(0.0, 0.0), (n.width, 0.0), (n.width, n.height), (0.0, n.height)].into_iter().map(|p| w * Point::from(p)).collect()
}

/// The points of vector `id` on the page.
fn page_points(s: &Session, id: NodeId) -> Vec<Point> {
    let NodeKind::Vector { network } = node(s, id).kind else { panic!("not a vector") };
    let w = world(s, id);
    network.vertices.iter().map(|v| w * v.point()).collect()
}

/// Whether `a` and `b` hold the same points, in any order.
fn same_points(a: &[Point], b: &[Point]) -> bool {
    a.len() == b.len() && a.iter().all(|p| b.iter().any(|q| p.distance(*q) < 1e-6))
}

/// The bounds on the page of `points`.
fn bounds(points: &[Point]) -> Rect {
    points.iter().fold(Rect::from_points(points[0], points[0]), |r, p| r.union_pt(*p))
}

/// The bounds on the page of layer `id`'s outline.
fn drawn_bounds(s: &Session, id: NodeId) -> Rect {
    let doc = s.doc().unwrap();
    let (mut path, _) = figcraft_render::node_outline(doc, doc.node(id).unwrap()).unwrap();
    path.apply_affine(doc.world_transform(id));
    figcraft_geom::Shape::bounding_box(&path)
}

/// The page's layers drawn over `area`, as RGBA bytes.
fn drawn(s: &Session, area: Rect) -> Vec<u8> {
    let doc = s.doc().unwrap();
    let layers = doc.node(s.page().unwrap()).unwrap().children.clone();
    figcraft_render::render_area(doc, &layers, area, 1.0).unwrap().data().to_vec()
}

/// How far apart two renders are: the largest difference of a channel, and the share of the
/// bytes that differ at all.
fn apart(a: &[u8], b: &[u8]) -> (u8, f64) {
    assert_eq!(a.len(), b.len());
    let worst = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
    let differ = a.iter().zip(b).filter(|(x, y)| x != y).count();
    (worst, differ as f64 / a.len() as f64)
}

/// Flatten `ids` with `vector.flatten`, check the page draws as before and that one undo brings
/// back what was there, then flatten again and return the vector.
fn flatten_drawn_alike(s: &mut Session, ids: &[NodeId], area: Rect) -> NodeId {
    let before = drawn(s, area);
    let nodes: Vec<Node> = ids.iter().map(|i| node(s, *i)).collect();
    let v = made(s, "vector.flatten", json!({"ids": ids}));
    let (worst, share) = apart(&before, &drawn(s, area));
    assert!(worst <= 2 && share < 0.01, "the page draws as before: off by up to {worst} in {:.3}% of the bytes", share * 100.0);
    assert_eq!(s.selection(), vec![v], "the vector is selected");
    s.undo().unwrap();
    assert!(s.doc().unwrap().node(v).is_none(), "one undo takes the vector away");
    for n in &nodes {
        let back = node(s, n.id);
        assert_eq!((back.transform, back.width, back.height), (n.transform, n.width, n.height), "and brings {} back as it was", n.name);
    }
    assert_eq!(drawn(s, area), before);
    made(s, "vector.flatten", json!({"ids": ids}))
}

#[test]
fn a_turned_rectangle_flattens_straight_with_its_turned_corners() {
    let mut s = Session::new();
    let r = made(&mut s, "shape.rectangle", json!({"x": 100, "y": 50, "width": 80, "height": 40, "props": {"fill": "#3366FF"}}));
    set(&mut s, r, json!({"rotation": 30}));
    let corners = page_corners(&s, r);
    let bb = s.doc().unwrap().world_bounds(r).unwrap();
    let v = flatten_drawn_alike(&mut s, &[r], Rect::new(60.0, 0.0, 220.0, 140.0));
    let n = node(&s, v);
    assert!(matches!(n.kind, NodeKind::Vector { .. }));
    assert!(straight(n.transform), "rotation 0: {:?}", n.transform);
    assert!(near(figcraft_geom::rotation_degrees(world(&s, v)), 0.0));
    assert!(same_points(&page_points(&s, v), &corners), "the points are the turned corners: {:?} vs {corners:?}", page_points(&s, v));
    assert!(near(n.width, bb.width()) && near(n.height, bb.height()), "the box is the turned shape's bounds: {} x {} vs {bb:?}", n.width, n.height);
    let [.., x, y] = n.transform.as_coeffs();
    assert!(near(x, bb.x0) && near(y, bb.y0), "at their top left: {x}, {y} vs {bb:?}");
    assert!(near(bounds(&corners).width(), n.width));
    assert_eq!(n.name, "Rectangle", "the layer's name");
}

#[test]
fn a_flipped_and_turned_layer_flattens_unflipped() {
    let mut s = Session::new();
    let tri = made(&mut s, "vector.create", json!({"points": [[0, 0], [120, 0], [20, 70]], "closed": true, "x": 40, "y": 40}));
    s.execute("object.flipH", &json!({"ids": [tri]})).unwrap();
    set(&mut s, tri, json!({"rotation": 25}));
    assert!(world(&s, tri).determinant() < 0.0, "flipped");
    let NodeKind::Vector { network } = node(&s, tri).kind else { panic!() };
    let w = world(&s, tri);
    let points: Vec<Point> = network.vertices.iter().map(|p| w * p.point()).collect();
    let v = flatten_drawn_alike(&mut s, &[tri], Rect::new(0.0, 0.0, 220.0, 180.0));
    let n = node(&s, v);
    assert!(straight(n.transform), "neither turned nor flipped: {:?}", n.transform);
    assert!(same_points(&page_points(&s, v), &points), "the points stay where they were drawn");
    let bb = bounds(&points);
    assert!(near(n.width, bb.width()) && near(n.height, bb.height()));
}

#[test]
fn a_scaled_transform_is_baked_too() {
    // The editor's Scale tool resizes instead of scaling a transform; a transform that holds a
    // scale (read from elsewhere) bakes into the points as well.
    let mut s = Session::new();
    let r = made(&mut s, "shape.rectangle", json!({"x": 0, "y": 0, "width": 40, "height": 20, "props": {"fill": "#CC3300"}}));
    s.doc_mut().unwrap().get_mut(r).unwrap().transform = Affine::translate((60.0, 30.0)) * Affine::rotate(0.4) * Affine::scale_non_uniform(2.0, 1.5);
    let corners = page_corners(&s, r);
    let v = flatten_drawn_alike(&mut s, &[r], Rect::new(0.0, 0.0, 200.0, 160.0));
    assert!(straight(node(&s, v).transform));
    assert!(same_points(&page_points(&s, v), &corners));
}

#[test]
fn in_a_turned_frame_the_vector_is_straight_in_the_frame() {
    let mut s = Session::new();
    let f = made(&mut s, "frame.create", json!({"x": 100, "y": 100, "width": 300, "height": 200}));
    set(&mut s, f, json!({"rotation": 20, "clip": false}));
    let r = made(&mut s, "shape.rectangle", json!({"x": 40, "y": 30, "width": 90, "height": 50, "parent": f, "props": {"fill": "#00AA55"}}));
    set(&mut s, r, json!({"rotation": 15}));
    let corners = page_corners(&s, r);
    let to_frame = world(&s, f).inverse();
    let in_frame = bounds(&corners.iter().map(|p| to_frame * *p).collect::<Vec<_>>());
    let v = flatten_drawn_alike(&mut s, &[r], Rect::new(0.0, 0.0, 460.0, 420.0));
    let n = node(&s, v);
    assert_eq!(n.parent, Some(f), "it stays in the frame");
    assert!(straight(n.transform), "straight in the frame: {:?}", n.transform);
    assert!(near(figcraft_geom::rotation_degrees(world(&s, v)), 20.0), "turned with the frame on the page");
    assert!(same_points(&page_points(&s, v), &corners));
    assert!(near(n.width, in_frame.width()) && near(n.height, in_frame.height()), "its box is the shape's bounds in the frame");
}

#[test]
fn in_a_turned_group_the_vector_is_straight_in_the_frame_around_it() {
    let mut s = Session::new();
    let a = made(&mut s, "shape.rectangle", json!({"x": 500, "y": 300, "width": 80, "height": 40, "props": {"fill": "#3366FF"}}));
    let b = made(&mut s, "shape.ellipse", json!({"x": 600, "y": 300, "width": 40, "height": 40, "props": {"fill": "#FF6633"}}));
    let g = made(&mut s, "object.group", json!({"ids": [a, b]}));
    set(&mut s, g, json!({"rotation": 30}));
    assert!(straight(node(&s, a).transform), "the group holds the turn");
    let corners = page_corners(&s, a);
    let bb = s.doc().unwrap().world_bounds(a).unwrap();
    let v = flatten_drawn_alike(&mut s, &[a], Rect::new(440.0, 220.0, 700.0, 420.0));
    let n = node(&s, v);
    assert_eq!(n.parent, Some(g), "it stays in the group");
    assert_eq!(node(&s, g).children, vec![v, b], "in the rectangle's place");
    assert!(straight(world(&s, v)), "straight on the page: {:?}", world(&s, v));
    assert!(same_points(&page_points(&s, v), &corners));
    assert!(near(n.width, bb.width()) && near(n.height, bb.height()), "its box is the turned rectangle's bounds: {} x {}", n.width, n.height);
    let wb = s.doc().unwrap().world_bounds(v).unwrap();
    assert!(near(wb.x0, bb.x0) && near(wb.y0, bb.y0));

    // A group inside a turned frame: straight in the frame.
    let mut s = Session::new();
    let f = made(&mut s, "frame.create", json!({"x": 0, "y": 0, "width": 400, "height": 300}));
    set(&mut s, f, json!({"rotation": -12, "clip": false}));
    let a = made(&mut s, "shape.rectangle", json!({"x": 50, "y": 60, "width": 70, "height": 30, "parent": f, "props": {"fill": "#3366FF"}}));
    let b = made(&mut s, "shape.rectangle", json!({"x": 150, "y": 60, "width": 30, "height": 30, "parent": f}));
    let g = made(&mut s, "object.group", json!({"ids": [a, b]}));
    set(&mut s, g, json!({"rotation": 40}));
    let corners = page_corners(&s, a);
    let v = flatten_drawn_alike(&mut s, &[a], Rect::new(-60.0, -120.0, 460.0, 360.0));
    assert_eq!(node(&s, v).parent, Some(g));
    let in_frame = world(&s, f).inverse() * world(&s, v);
    assert!(straight(in_frame), "straight in the frame: {in_frame:?}");
    assert!(same_points(&page_points(&s, v), &corners));
}

#[test]
fn several_turned_layers_flatten_into_one_straight_vector() {
    let mut s = Session::new();
    let a = made(&mut s, "shape.rectangle", json!({"x": 20, "y": 20, "width": 80, "height": 40, "props": {"fill": "#3366FF"}}));
    set(&mut s, a, json!({"rotation": 30}));
    let b = made(&mut s, "shape.rectangle", json!({"x": 140, "y": 40, "width": 50, "height": 70, "props": {"fill": "#FF6633"}}));
    set(&mut s, b, json!({"rotation": -55}));
    let c = made(&mut s, "shape.ellipse", json!({"x": 60, "y": 110, "width": 90, "height": 40, "props": {"fill": "#22AA66"}}));
    set(&mut s, c, json!({"rotation": 70}));
    let all: Vec<Point> = [a, b].iter().flat_map(|i| page_corners(&s, *i)).collect();
    // An ellipse's box turned is wider than the ellipse: the vector's box fits the curve.
    let bb = [a, b, c].iter().map(|i| drawn_bounds(&s, *i)).reduce(|x, y| x.union(y)).unwrap();
    let page = s.page().unwrap();
    let v = flatten_drawn_alike(&mut s, &[a, b, c], Rect::new(0.0, 0.0, 260.0, 220.0));
    assert_eq!(s.doc().unwrap().node(page).unwrap().children, vec![v], "one layer");
    let n = node(&s, v);
    assert!(straight(n.transform));
    let points = page_points(&s, v);
    assert!(all.iter().all(|p| points.iter().any(|q| p.distance(*q) < 1e-6)), "the rectangles' turned corners are its points");
    assert!(near(n.width, bb.width()) && near(n.height, bb.height()), "its box is the bounds of all three: {} x {} vs {bb:?}", n.width, n.height);
}
