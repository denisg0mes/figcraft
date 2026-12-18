//! What an instance changed in each variant it showed ([`Node::variant_overrides`]).
//!
//! Switching variants keeps only the overrides both variants agree on, so an image put on a hover
//! variant was lost as soon as the instance switched back, and the prototype's hover showed the
//! main's image. Each rebuild of an instance switched to another main (a variant switch, a swap, a
//! prototype's Change to) first keeps the instance's overrides for the main it leaves, then puts
//! back what it kept for the main it now shows, on top of what the switch carried over. Kept layers are found again by the main layer they mirrored (the instance's own by
//! the main itself), so they need no name matching: coming back, every layer of that main is there.

use super::instances::copy_group;
use super::{BTreeMap, BTreeSet, Document, MAX_DEPTH, Node, NodeGuid, NodeId, NodeKind, SLOT, holds_content, inside_instance, owning_component};
use figcraft_doc::{KeptLayer, VariantOverrides};

/// The instance's own groups that a variant doesn't keep: what it shows and with which property
/// values (the switch itself), and its size and place, which stay the instance's whatever it shows.
const NOT_KEPT_ON_THE_INSTANCE: [&str; 6] = ["component", "props", "size", "position", "resizing", SLOT];

/// What a rebuild puts back: the layers an instance kept for the main it shows again.
#[derive(Default)]
pub(super) struct Recalled {
    /// The rebuilt instance's own overrides.
    pub(super) root: Option<Node>,
    /// Its layers', by the main layer each mirrors.
    pub(super) layers: BTreeMap<NodeId, Node>,
}

/// Before instance `inst` is rebuilt: each instance in it (itself included) switched to another
/// main keeps its overrides for the main it showed, and gives up what it kept for the main it
/// shows now, which the rebuild puts back. `before`: the document before this edit,
/// which tells what a nested instance showed (a top-level one records it as its `source`).
pub(super) fn switch(doc: &mut Document, inst: NodeId, before: Option<&Document>) -> Recalled {
    let rebuilt = match doc.node(inst).map(|n| &n.kind) {
        Some(NodeKind::Instance { component, .. }) => doc.node(*component).is_some_and(|m| matches!(m.kind, NodeKind::Component { .. })),
        _ => false,
    };
    if !rebuilt {
        // A missing main: the rebuild leaves the layers as they are, so nothing is switched.
        return Recalled::default();
    }
    let mut out = Recalled::default();
    for x in instances_in(doc, inst) {
        let Some(NodeKind::Instance { component, .. }) = doc.node(x).map(|n| &n.kind) else { continue };
        let current = *component;
        let Some(shown) = shown_main(doc, x, before).filter(|s| *s != current) else { continue };
        let layers = keep(doc, x, shown);
        let gone: BTreeSet<NodeId> =
            doc.node(x).map(|n| n.variant_overrides.iter().map(|v| v.main).filter(|m| !doc.contains(*m)).collect()).unwrap_or_default();
        let Some(n) = doc.node_mut(x) else { continue };
        n.variant_overrides.retain_mut(|v| v.main != shown && !gone.contains(&v.main));
        if !layers.is_empty() {
            n.variant_overrides.put(VariantOverrides { main: shown, layers });
        }
        let Some(back) = n.variant_overrides.take(current) else { continue };
        let own = if x == inst { None } else { n.source };
        for k in back.layers {
            match (k.mirrors == back.main, own) {
                (true, None) => out.root = Some(k.layer),
                (true, Some(s)) => {
                    out.layers.insert(s, k.layer);
                }
                (false, _) => {
                    out.layers.insert(k.mirrors, k.layer);
                }
            }
        }
    }
    out
}

/// The instances in `inst` (itself first, parents before their layers), but those in the content
/// of its slots, which stands on its own.
fn instances_in(doc: &Document, inst: NodeId) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut stack = vec![inst];
    while let Some(id) = stack.pop() {
        let Some(n) = doc.node(id) else { continue };
        if matches!(n.kind, NodeKind::Instance { .. }) {
            out.push(id);
        }
        if id == inst || !holds_content(n) {
            stack.extend(n.children.iter().rev());
        }
    }
    out
}

/// The main instance `x` showed until now: what a top-level instance was last built from (its
/// `source`), or what a nested one showed `before` this edit. `None` when its layers show another
/// main than that (a rebuild already done in this edit), or it isn't known.
fn shown_main(doc: &Document, x: NodeId, before: Option<&Document>) -> Option<NodeId> {
    let n = doc.node(x)?;
    let recorded = if inside_instance(doc, x) {
        match before?.node(x).map(|b| &b.kind) {
            Some(NodeKind::Instance { component, .. }) => *component,
            _ => return None,
        }
    } else {
        n.source.filter(|s| doc.node(*s).is_some_and(|m| matches!(m.kind, NodeKind::Component { .. })))?
    };
    let by_layers = n.children.iter().filter_map(|c| doc.node(*c)?.source).find_map(|s| main_of_layer(doc, s));
    by_layers.is_none_or(|m| m == recorded).then_some(recorded)
}

/// The main component main layer `s` belongs to, following `s` out of the nested instances it
/// sits in to the layer they copy.
fn main_of_layer(doc: &Document, s: NodeId) -> Option<NodeId> {
    let mut cur = s;
    for _ in 0..=MAX_DEPTH {
        if !inside_instance(doc, cur) {
            return owning_component(doc, cur);
        }
        cur = doc.node(cur)?.source?;
    }
    None
}

/// Instance `x`'s overrides while it shows `shown`: its own, by `shown`, and its layers' (not the
/// content of its slots), by the main layer each mirrors. A main layer two of its layers mirror
/// (two nested instances swapped to one main) keeps neither: coming back, either could take it.
fn keep(doc: &Document, x: NodeId, shown: NodeId) -> Vec<KeptLayer> {
    let mut out = Vec::new();
    if let Some(n) = doc.node(x) {
        let own: BTreeSet<String> = n.overrides.iter().filter(|g| !NOT_KEPT_ON_THE_INSTANCE.contains(&g.as_str())).cloned().collect();
        if !own.is_empty() {
            out.push(KeptLayer { mirrors: shown, layer: kept_copy(n, own) });
        }
    }
    let mut seen: BTreeMap<NodeId, usize> = BTreeMap::new();
    let mut layers = Vec::new();
    let mut stack: Vec<NodeId> = doc.node(x).map(|n| n.children.clone()).unwrap_or_default();
    while let Some(id) = stack.pop() {
        let Some(n) = doc.node(id) else { continue };
        if !holds_content(n) {
            stack.extend(n.children.iter().copied());
        }
        let Some(s) = n.source else { continue };
        *seen.entry(s).or_default() += 1;
        let groups: BTreeSet<String> = n.overrides.iter().filter(|g| *g != SLOT).cloned().collect();
        if !groups.is_empty() {
            layers.push((s, kept_copy(n, groups)));
        }
    }
    layers.sort_by_key(|(s, _)| *s);
    out.extend(layers.into_iter().filter(|(s, _)| seen.get(s) == Some(&1)).map(|(mirrors, layer)| KeptLayer { mirrors, layer }));
    out
}

/// Layer `n` as kept: with `groups` as its overrides, and without its place in the tree, what it
/// keeps itself and what belongs to the layer rather than to the variant (annotations,
/// measurements).
fn kept_copy(n: &Node, groups: BTreeSet<String>) -> Node {
    let mut k = n.clone();
    k.overrides = groups;
    k.parent = None;
    k.children.clear();
    k.variant_overrides.clear();
    k.annotations.clear();
    k.measurements.clear();
    k
}

/// Put what `kept` overrides on `to`, on top of what `to` overrides already.
pub(super) fn put_back(kept: &Node, to: &mut Node) {
    for g in &kept.overrides {
        if g != SLOT {
            to.overrides.insert(g.clone());
            copy_group(kept, to, g);
        }
    }
}

/// Before a rebuild copies main layers into new ids (`map`): the old layer each copy replaces
/// (`old`) takes what `recalled` keeps for its main layer, and a main layer no old layer matched
/// gets the kept layer as the one it replaces, so the copy takes its overrides as any rebuild does.
pub(super) fn recall_layers(recalled: &Recalled, map: &BTreeMap<NodeId, NodeId>, old: &mut BTreeMap<NodeId, std::sync::Arc<Node>>) {
    if recalled.layers.is_empty() {
        return;
    }
    for (s, nid) in map {
        let Some(kept) = recalled.layers.get(s) else { continue };
        let base = match old.get(nid) {
            Some(o) => {
                let mut base = (**o).clone();
                put_back(kept, &mut base);
                base
            }
            None => {
                let mut base = kept.clone();
                base.id = *nid;
                base.guid = NodeGuid::fresh();
                base.source = None;
                base
            }
        };
        old.insert(*nid, std::sync::Arc::new(base));
    }
}
