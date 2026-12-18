//! An instance keeps what was changed in each of its variants: switched away and back (by its
//! properties, a swap, or a prototype's Change to), a variant shows what was changed in it again,
//! where the usual rule keeps only what both variants agree on. Saved with the file, copied with
//! the instance, forgotten by Reset all changes.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::Session;
use crate::components::tests::{chars, ex, fill, healthy, idv, node};
use figcraft_doc::{NodeId, NodeKind};

/// A set of two states, as a site's card might have: Default is white, with a "Frame 617" frame of
/// texts and a separator and a "button" frame; Variant2's own fill is an image, with one text
/// "Explore the collection". Hovering Default changes it to Variant2. One instance of the set in a
/// screen frame.
struct Kit {
    default: NodeId,
    variant2: NodeId,
    inst: NodeId,
    screen: NodeId,
    /// The image Variant2's main shows.
    main_image: String,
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

fn image_fill(key: &str) -> Value {
    json!([{"type": "image", "image": key}])
}

fn kit(s: &mut Session) -> Kit {
    let main_image = image(s, 1);
    let d = idv(&ex(s, "frame.create", json!({"x": 0, "y": 600, "width": 400, "height": 300, "name": "Property 1=Default"})));
    ex(s, "node.set", json!({"id": d, "props": {"fill": "#ffffff"}}));
    let texts = idv(&ex(s, "frame.create", json!({"x": 20, "y": 20, "width": 300, "height": 120, "parent": d, "name": "Frame 617"})));
    ex(s, "text.create", json!({"text": "Collection", "x": 0, "y": 0, "parent": texts, "props": {"name": "Title"}}));
    ex(s, "shape.rectangle", json!({"x": 0, "y": 40, "width": 300, "height": 1, "parent": texts, "props": {"name": "Separator"}}));
    ex(s, "text.create", json!({"text": "Autumn", "x": 0, "y": 60, "parent": texts, "props": {"name": "Subtitle"}}));
    let button = idv(&ex(s, "frame.create", json!({"x": 20, "y": 200, "width": 120, "height": 40, "parent": d, "name": "button"})));
    ex(s, "node.set", json!({"id": button, "props": {"fill": "#000000"}}));
    let v = idv(&ex(s, "frame.create", json!({"x": 500, "y": 600, "width": 400, "height": 300, "name": "Property 1=Variant2"})));
    ex(s, "node.set", json!({"id": v, "props": {"fills": image_fill(&main_image)}}));
    ex(s, "text.create", json!({"text": "Explore the collection", "x": 20, "y": 20, "parent": v, "props": {"name": "Explore the collection"}}));
    let default = idv(&ex(s, "component.create", json!({"ids": [d]})));
    let variant2 = idv(&ex(s, "component.create", json!({"ids": [v]})));
    let set = idv(&ex(s, "component.combineVariants", json!({"ids": [default, variant2]})));
    let hover = json!({"id": default, "trigger": {"type": "onHover"}, "action": {"type": "changeTo", "dest": variant2}, "transition": {"type": "instant"}, "durationMs": 0});
    ex(s, "proto.interaction.add", hover);
    let screen = idv(&ex(s, "frame.create", json!({"x": 0, "y": 0, "width": 500, "height": 400, "name": "Screen"})));
    let inst = idv(&ex(s, "instance.create", json!({"component": set, "x": 20, "y": 20, "parent": screen})));
    assert_eq!(component_of(s, inst), default);
    Kit { default, variant2, inst, screen, main_image }
}

fn component_of(s: &Session, id: NodeId) -> NodeId {
    match node(s, id).kind {
        NodeKind::Instance { component, .. } => component,
        _ => panic!("{id} is not an instance"),
    }
}

/// The image key layer `id`'s first fill shows (`None` for another paint).
fn image_of(s: &Session, id: NodeId) -> Option<String> {
    match &node(s, id).fills.first()?.kind {
        figcraft_doc::color::PaintKind::Image(img) => Some(img.image.clone()),
        _ => None,
    }
}

/// The instance layer showing main layer `name`.
fn layer(s: &Session, inst: NodeId, name: &str) -> Option<NodeId> {
    let doc = s.doc().unwrap();
    doc.subtree(inst).into_iter().find(|i| doc.node(*i).and_then(|n| n.source).and_then(|m| doc.node(m)).is_some_and(|m| m.name == name))
}

fn show(s: &mut Session, inst: NodeId, state: &str) {
    ex(s, "instance.setProperties", json!({"ids": [inst], "properties": {"Property 1": state}}));
}

fn undo_len(s: &Session) -> usize {
    s.ds().unwrap().history.undo.len()
}

/// The instance changed on Variant2: its own image replaced, the text retyped; then back on Default.
/// Returns the image put on it.
fn change_variant2_then_go_back(s: &mut Session, k: &Kit) -> String {
    let own = image(s, 2);
    show(s, k.inst, "Variant2");
    assert_eq!(image_of(s, k.inst), Some(k.main_image.clone()), "Variant2 shows its main's image");
    ex(s, "node.set", json!({"id": k.inst, "props": {"fills": image_fill(&own)}}));
    let t = layer(s, k.inst, "Explore the collection").unwrap();
    ex(s, "node.set", json!({"id": t, "props": {"characters": "Shop the autumn edit"}}));
    show(s, k.inst, "Default");
    own
}

#[test]
fn a_variant_shows_what_was_changed_in_it_after_switching_away_and_back() {
    let mut s = Session::new();
    let k = kit(&mut s);
    let own = image(&mut s, 2);
    show(&mut s, k.inst, "Variant2");
    ex(&mut s, "node.set", json!({"id": k.inst, "props": {"fills": image_fill(&own)}}));
    assert!(node(&s, k.inst).overrides.contains("fills"));
    let t = layer(&s, k.inst, "Explore the collection").unwrap();
    ex(&mut s, "node.set", json!({"id": t, "props": {"characters": "Shop the autumn edit"}}));
    let steps = undo_len(&s);
    show(&mut s, k.inst, "Default");
    assert_eq!(undo_len(&s), steps + 1, "switching back is one undo step");
    healthy(&s);
    assert_eq!(component_of(&s, k.inst), k.default);
    assert_eq!(fill(&s, k.inst), "FFFFFF", "Default shows its own white: the variants differ in it");
    assert!(layer(&s, k.inst, "Explore the collection").is_none());
    show(&mut s, k.inst, "Variant2");
    healthy(&s);
    assert_eq!(image_of(&s, k.inst), Some(own.clone()), "Variant2 shows the image put on it, not its main's");
    let t = layer(&s, k.inst, "Explore the collection").unwrap();
    assert_eq!(chars(&s, t), "Shop the autumn edit", "and the text typed in it, though Default has no such layer");
    assert!(node(&s, k.inst).variant_overrides.is_empty(), "what it shows now is held as its overrides, not kept twice");
    // Undo goes back to Default and redo to the changed Variant2.
    s.undo().unwrap();
    assert_eq!(fill(&s, k.inst), "FFFFFF");
    s.redo().unwrap();
    assert_eq!(image_of(&s, k.inst), Some(own));
}

#[test]
fn a_swap_away_and_back_brings_the_changes_back_too() {
    let mut s = Session::new();
    let k = kit(&mut s);
    let own = change_variant2_then_go_back(&mut s, &k);
    ex(&mut s, "instance.swap", json!({"ids": [k.inst], "component": k.variant2}));
    assert_eq!(image_of(&s, k.inst), Some(own));
    healthy(&s);
}

#[test]
fn the_main_still_reaches_what_a_variant_kept_no_change_of() {
    let mut s = Session::new();
    let k = kit(&mut s);
    let own = change_variant2_then_go_back(&mut s, &k);
    // While the instance shows Default, Variant2's main changes its text's colour and its image.
    let text = node(&s, k.variant2).children[0];
    ex(&mut s, "node.set", json!({"id": text, "props": {"fill": "#ff0000"}}));
    let newer = image(&mut s, 3);
    ex(&mut s, "node.set", json!({"id": k.variant2, "props": {"fills": image_fill(&newer)}}));
    show(&mut s, k.inst, "Variant2");
    let t = layer(&s, k.inst, "Explore the collection").unwrap();
    assert_eq!(fill(&s, t), "FF0000", "the text's colour was never changed on the instance: it follows the main");
    assert_eq!(chars(&s, t), "Shop the autumn edit", "its characters were");
    assert_eq!(image_of(&s, k.inst), Some(own), "and so was the image");
}

#[test]
fn reset_all_changes_forgets_what_other_variants_kept() {
    let mut s = Session::new();
    let k = kit(&mut s);
    change_variant2_then_go_back(&mut s, &k);
    assert!(!node(&s, k.inst).variant_overrides.is_empty());
    ex(&mut s, "component.resetInstance", json!({"ids": [k.inst]}));
    assert!(node(&s, k.inst).variant_overrides.is_empty());
    show(&mut s, k.inst, "Variant2");
    assert_eq!(image_of(&s, k.inst), Some(k.main_image.clone()), "Variant2 shows its main's image again");
    assert_eq!(chars(&s, layer(&s, k.inst, "Explore the collection").unwrap()), "Explore the collection");
}

#[test]
fn what_a_variant_kept_survives_saving_reopening_duplicating_and_pasting() {
    let mut s = Session::new();
    let k = kit(&mut s);
    let own = change_variant2_then_go_back(&mut s, &k);
    let shows_own = |s: &mut Session, inst: NodeId, how: &str| {
        show(s, inst, "Variant2");
        healthy(s);
        assert_eq!(image_of(s, inst), Some(own.clone()), "{how}: Variant2 shows the image put on it");
        assert_eq!(chars(s, layer(s, inst, "Explore the collection").unwrap()), "Shop the autumn edit", "{how}: and its text");
    };
    let dir = std::env::temp_dir().join(format!("figcraft-variant-memory-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("states.figcraft").to_string_lossy().to_string();
    ex(&mut s, "file.save", json!({"path": path}));
    let mut t = Session::empty();
    ex(&mut t, "file.open", json!({"path": path}));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(node(&t, k.inst).variant_overrides, node(&s, k.inst).variant_overrides, "the file keeps it as it was");
    assert!(t.doc().unwrap().images.get(&own).and_then(|i| i.bytes()).is_some(), "and the image only Variant2 shows");
    shows_own(&mut t, k.inst, "reopened");

    let dup = id_of(&ex(&mut s, "edit.duplicate", json!({"ids": [k.inst]}))["ids"][0]);
    shows_own(&mut s, dup, "a duplicate");
    ex(&mut s, "edit.copy", json!({"ids": [k.inst]}));
    let pasted = id_of(&ex(&mut s, "edit.paste", json!({"parent": k.screen}))["ids"][0]);
    shows_own(&mut s, pasted, "a pasted copy");
    shows_own(&mut s, k.inst, "the original");
}

fn id_of(v: &Value) -> NodeId {
    crate::params::id_of(v).unwrap()
}
