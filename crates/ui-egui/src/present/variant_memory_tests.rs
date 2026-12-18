//! A prototype's hover shows the hover variant as it was changed on the instance: an image put on
//! the instance's Variant2, then switched back to Default, is what hovering it presents, each time.

use std::sync::Arc;

use figcraft_doc::color::PaintKind;
use figcraft_doc::{NodeId, NodeKind};
use figcraft_engine::Session;
use serde_json::{Value, json};

use crate::present_tests::{Ui as Harness, id};

fn ex(s: &mut Session, cmd: &str, p: Value) -> Value {
    s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"))
}

/// An image of its own in `s`'s file (`seed` makes it differ from the others), by its key.
fn image(s: &mut Session, seed: u8) -> String {
    let img = image::RgbImage::from_fn(16, 8, |x, y| image::Rgb([x as u8 * 16, y as u8 * 32, seed]));
    let mut bytes = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
    let key = figcraft_format::image_hash(&bytes);
    s.doc_mut().unwrap().images.insert(key.clone(), figcraft_doc::ImageData::new(Arc::new(bytes), 16, 8));
    key
}

/// What the presented instance `inst` shows: its variant (index in `variants`) and the image its
/// own fill paints (`None` for another paint).
fn presented(u: &Harness, inst: NodeId, variants: &[NodeId]) -> (Option<usize>, Option<String>) {
    let Some(d) = crate::tabs::shown_or_paused(&u.app).and_then(|p| p.doc.as_ref()) else { return (None, None) };
    let Some(n) = d.node(inst) else { return (None, None) };
    let variant = match n.kind {
        NodeKind::Instance { component, .. } => variants.iter().position(|v| *v == component),
        _ => None,
    };
    let image = n.fills.first().and_then(|p| match &p.kind {
        PaintKind::Image(img) => Some(img.image.clone()),
        _ => None,
    });
    (variant, image)
}

#[test]
fn hovering_shows_the_image_put_on_the_instances_hover_variant() {
    let mut s = Session::new();
    let main_image = image(&mut s, 1);
    let own = image(&mut s, 2);
    let d = id(&ex(&mut s, "frame.create", json!({"x": 0, "y": 600, "width": 200, "height": 120, "name": "Property 1=Default"})));
    ex(&mut s, "node.set", json!({"id": d, "props": {"fill": "#ffffff"}}));
    ex(&mut s, "frame.create", json!({"x": 20, "y": 70, "width": 80, "height": 30, "parent": d, "name": "button"}));
    let v = id(&ex(&mut s, "frame.create", json!({"x": 300, "y": 600, "width": 200, "height": 120, "name": "Property 1=Variant2"})));
    ex(&mut s, "node.set", json!({"id": v, "props": {"fills": [{"type": "image", "image": main_image}]}}));
    ex(&mut s, "text.create", json!({"text": "Explore the collection", "x": 20, "y": 20, "parent": v}));
    let variants: Vec<NodeId> = [d, v].iter().map(|f| id(&ex(&mut s, "component.create", json!({"ids": [f]})))).collect();
    let set = id(&ex(&mut s, "component.combineVariants", json!({"ids": variants.clone()})));
    let hover = json!({"id": variants[0], "trigger": {"type": "onHover"}, "action": {"type": "changeTo", "dest": variants[1]}, "transition": {"type": "instant"}, "durationMs": 0});
    ex(&mut s, "proto.interaction.add", hover);
    let screen = id(&ex(&mut s, "frame.create", json!({"x": 0, "y": 0, "width": 400, "height": 300, "name": "Screen"})));
    let inst = id(&ex(&mut s, "instance.create", json!({"component": set, "x": 20, "y": 20, "parent": screen})));
    // The instance's Variant2 gets an image of its own; the instance goes back to Default.
    let state = |s: &mut Session, value: &str| ex(s, "instance.setProperties", json!({"ids": [inst], "properties": {"Property 1": value}}));
    state(&mut s, "Variant2");
    ex(&mut s, "node.set", json!({"id": inst, "props": {"fills": [{"type": "image", "image": own}]}}));
    state(&mut s, "Default");

    let mut u = Harness::new(s);
    u.run("proto.present", json!({"start": screen}));
    u.frame(Vec::new());
    assert_eq!(presented(&u, inst, &variants), (Some(0), None), "Default, white");
    let hot = u.app.inspect()["presenter"]["hotspots"].as_array().cloned().unwrap_or_default();
    let h = hot.iter().find(|h| h["id"] == json!(inst)).unwrap_or_else(|| panic!("no hotspot on the instance: {hot:?}"));
    let r: Vec<f32> = h["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
    let (on, away) = (egui::pos2((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0), egui::pos2(r[0] - 40.0, r[1] - 40.0));
    for round in 0..2 {
        u.frame(vec![egui::Event::PointerMoved(on)]);
        u.frame(Vec::new());
        assert_eq!(presented(&u, inst, &variants), (Some(1), Some(own.clone())), "hover {round}: Variant2 with the instance's own image");
        u.frame(vec![egui::Event::PointerMoved(away)]);
        u.frame(Vec::new());
        assert_eq!(presented(&u, inst, &variants), (Some(0), None), "left {round}: Default again");
    }
}
