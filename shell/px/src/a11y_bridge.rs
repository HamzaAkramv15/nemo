// The screen-reader bridge for every Neri program (feature `a11y`): the model that `Ui` collects (`a11y::Node`: role, name, value, frame)
// becomes an AccessKit tree and goes out over AT-SPI. A program labels its controls through `Ui` (buttons, toggles, sliders and fields
// already do), then after each frame calls `Sync::frame` with the collected nodes; requests from the screen reader (focus, press) come
// back through the callback it was created with. Nothing is created until a screen reader switches accessibility on (the adapter wakes on
// that); until then a frame costs a comparison.
//
// The window's title is its name for the reader; the root is a window; every node is in drawing order (which is reading order, and
// is mirrored by the caller for right-to-left languages since the frames are in screen coordinates).

use crate::a11y::{Node as PxNode, Role};
use accesskit::{Action, ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, Node, NodeId, Rect, Role as KRole, Toggled, Tree, TreeUpdate};
use std::sync::{Arc, Mutex};

const ROOT: NodeId = NodeId(0);

/// the node at index i of the list is NodeId(i + 1)
fn id(i: usize) -> NodeId {
    NodeId(i as u64 + 1)
}

/// the whole tree of a window: the window as the root, then the controls in drawing order
pub fn tree(nodes: &[PxNode], focus: Option<usize>, title: &str) -> TreeUpdate {
    let mut out: Vec<(NodeId, Node)> = Vec::with_capacity(nodes.len() + 1);
    let mut kids = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        let role = match n.role {
            Role::Button if n.selected => KRole::Tab,
            Role::Button => KRole::Button,
            Role::Toggle => KRole::CheckBox,
            Role::Slider => KRole::Slider,
            Role::TextInput => KRole::TextInput,
            Role::Heading => KRole::Heading,
        };
        let mut k = Node::new(role);
        k.set_label(n.name.as_str());
        k.set_bounds(Rect { x0: n.rect.x as f64, y0: n.rect.y as f64, x1: n.rect.right() as f64, y1: n.rect.bottom() as f64 });
        match n.role {
            Role::Toggle => {
                k.set_toggled(if n.checked { Toggled::True } else { Toggled::False });
                if !n.value.is_empty() {
                    k.set_description(n.value.as_str());
                }
            }
            Role::Slider => {
                k.set_value(n.value.as_str());
                k.set_numeric_value(n.fraction as f64);
                k.set_min_numeric_value(0.0);
                k.set_max_numeric_value(1.0);
            }
            Role::TextInput => k.set_value(n.value.as_str()),
            _ => {}
        }
        if n.selected && n.role == Role::Button {
            k.set_selected(true);
        }
        if n.focusable() {
            k.add_action(Action::Focus);
            k.add_action(Action::Click);
        }
        out.push((id(i), k));
        kids.push(id(i));
    }
    let mut root = Node::new(KRole::Window);
    root.set_label(title);
    root.set_children(kids);
    out.push((ROOT, root));
    let mut t = Tree::new(ROOT);
    t.toolkit_name = Some("neri-px".into());
    t.toolkit_version = Some(env!("CARGO_PKG_VERSION").into());
    TreeUpdate { nodes: out, tree: Some(t), focus: focus.map_or(ROOT, id) }
}

/// a request of the screen reader: (the index of the node in the list, true for «press», false for «focus»)
pub type OnRequest = Box<dyn Fn(usize, bool) + Send>;

struct Act(OnRequest);
impl ActionHandler for Act {
    fn do_action(&mut self, r: ActionRequest) {
        if r.target.0 == 0 {
            return;
        }
        let click = matches!(r.action, Action::Click);
        if click || matches!(r.action, Action::Focus) {
            (self.0)((r.target.0 - 1) as usize, click);
        }
    }
}

struct Wake(Arc<Mutex<Option<TreeUpdate>>>);
impl ActivationHandler for Wake {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.lock().ok().and_then(|l| l.clone())
    }
}

struct Off;
impl DeactivationHandler for Off {
    fn deactivate_accessibility(&mut self) {}
}

pub struct Bridge {
    adapter: accesskit_unix::Adapter,
    latest: Arc<Mutex<Option<TreeUpdate>>>,
}

impl Bridge {
    pub fn new(on_request: OnRequest) -> Bridge {
        let latest = Arc::new(Mutex::new(None));
        Bridge { adapter: accesskit_unix::Adapter::new(Wake(latest.clone()), Act(on_request), Off), latest }
    }

    /// a new tree: kept for a reader that connects later, and handed to one that is connected
    pub fn publish(&mut self, update: TreeUpdate) {
        if let Ok(mut l) = self.latest.lock() {
            *l = Some(update.clone());
        }
        self.adapter.update_if_active(|| update);
    }

    pub fn window_focus(&mut self, on: bool) {
        self.adapter.update_window_focus_state(on);
    }
}

/// everything the reader is told about a window, as one number
pub fn content_hash(nodes: &[PxNode], focus: Option<usize>, page: &str, title: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (focus, page, title, nodes.len()).hash(&mut h);
    for n in nodes {
        (n.role as u8, &n.name, &n.value, n.rect.x, n.rect.y, n.rect.w, n.rect.h, n.checked, n.selected, n.enabled, n.fraction.to_bits(), n.visible).hash(&mut h);
    }
    h.finish()
}

/// what a program keeps to talk to the reader: the bridge (made on the first frame that has something to say) and the stamp of the last tree
/// that went out, so an unchanged window costs a comparison
#[derive(Default)]
pub struct Sync {
    bridge: Option<Bridge>,
    /// a hash of everything the reader is told: an unchanged window costs a hash, a toggled switch or a moved selection goes out at once
    stamp: Option<u64>,
}

impl Sync {
    /// after a frame: the nodes `Ui` collected, the focused one, the name of the page (changes when the content changes), the title
    pub fn frame(&mut self, nodes: &[PxNode], focus: Option<usize>, page: &str, title: &str, on_request: impl FnOnce() -> OnRequest) {
        let stamp = content_hash(nodes, focus, page, title);
        if self.stamp == Some(stamp) && self.bridge.is_some() {
            return;
        }
        let b = self.bridge.get_or_insert_with(|| Bridge::new(on_request()));
        b.publish(tree(nodes, focus, title));
        b.window_focus(true);
        self.stamp = Some(stamp);
    }

    /// the window lost focus or was closed
    pub fn blur(&mut self) {
        if let Some(b) = self.bridge.as_mut() {
            b.window_focus(false);
            // the next frame tells the reader again (and that the window has focus)
            self.stamp = None;
        }
    }
}

/// What an app keeps: records the controls `Ui` draws, hands the tree to the screen reader after each frame and finds the control a request
/// of the reader names. Three calls in the app: `begin` before drawing, `end` after (with the zones of the frame kept by the app), and
/// `node` when a request arrives.
///
/// ```ignore
/// self.reader.begin();            // before the frame is drawn
/// /* draw: Ui records buttons, toggles, sliders, fields */
/// self.reader.end("page", "window title", || { let tx = tx.clone(); Box::new(move |i, press| { let _ = tx.send(Ev::A11y(i, press)); }) });
/// // on Ev::A11y(i, press): if let Some(n) = self.reader.node(i) { if let Some(z) = a11y::zone_for(&self.zones, n) { /* act as a click on z */ } }
/// ```
#[derive(Default)]
pub struct Reader {
    sync: Sync,
    nodes: Vec<PxNode>,
}

impl Reader {
    pub fn begin(&self) {
        crate::a11y::enable(true);
    }

    pub fn end(&mut self, page: &str, title: &str, on_request: impl FnOnce() -> OnRequest) {
        self.nodes = crate::a11y::take();
        self.sync.frame(&self.nodes, None, page, title, on_request);
    }

    /// like `end`, for a program that draws several surfaces and only some have controls: a frame with nothing recorded leaves the tree as it was
    /// (returns false then; true when this frame went out)
    pub fn end_if_any(&mut self, page: &str, title: &str, on_request: impl FnOnce() -> OnRequest) -> bool {
        let n = crate::a11y::take();
        if n.is_empty() {
            return false;
        }
        self.nodes = n;
        self.sync.frame(&self.nodes, None, page, title, on_request);
        true
    }

    pub fn node(&self, i: usize) -> Option<&PxNode> {
        self.nodes.get(i)
    }

    pub fn blur(&mut self) {
        self.sync.blur();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::R;

    fn node(role: Role, name: &str) -> PxNode {
        PxNode { role, name: name.into(), value: String::new(), rect: R::new(10, 20, 100, 24), checked: false, selected: false, enabled: true, fraction: 0.0, visible: true }
    }

    #[test]
    fn the_tree_has_a_window_root_and_the_controls_in_drawing_order() {
        let mut t = node(Role::Toggle, "sound");
        t.checked = true;
        let mut s = node(Role::Slider, "volume");
        s.value = "40 %".into();
        s.fraction = 0.4;
        let nodes = vec![node(Role::Heading, "page"), t, s, node(Role::Button, "ok")];
        let u = tree(&nodes, Some(1), "settings");
        assert_eq!(u.nodes.len(), 5, "four controls and the window");
        assert_eq!(u.focus, NodeId(2), "the second control (index 1) is NodeId(2)");
        let (rid, root) = u.nodes.last().unwrap();
        assert_eq!(*rid, ROOT);
        assert_eq!(root.role(), KRole::Window);
        assert_eq!(root.children().len(), 4);
        let by = |i: u64| &u.nodes.iter().find(|(id, _)| id.0 == i).unwrap().1;
        assert_eq!(by(1).role(), KRole::Heading);
        assert_eq!(by(2).role(), KRole::CheckBox);
        assert_eq!(by(2).toggled(), Some(Toggled::True));
        assert_eq!(by(3).role(), KRole::Slider);
        assert_eq!(by(3).numeric_value(), Some(0.4f32 as f64));
        assert_eq!(by(4).role(), KRole::Button);
    }

    #[test]
    fn a_heading_cannot_be_pressed_but_a_button_can() {
        let u = tree(&[node(Role::Heading, "h"), node(Role::Button, "b")], None, "w");
        let by = |i: u64| &u.nodes.iter().find(|(id, _)| id.0 == i).unwrap().1;
        assert!(!by(1).supports_action(Action::Click));
        assert!(by(2).supports_action(Action::Click) && by(2).supports_action(Action::Focus));
        assert_eq!(u.focus, ROOT, "no focused control: the window");
    }

    #[test]
    fn a_change_of_state_changes_the_hash_and_nothing_else_does() {
        let a = vec![node(Role::Toggle, "t"), node(Role::Button, "b")];
        let h0 = content_hash(&a, None, "p", "w");
        assert_eq!(h0, content_hash(&a.clone(), None, "p", "w"), "the same window hashes the same");
        let mut b = a.clone();
        b[0].checked = true;
        assert_ne!(h0, content_hash(&b, None, "p", "w"), "a toggled switch must reach the reader");
        let mut c = a.clone();
        c[1].selected = true;
        assert_ne!(h0, content_hash(&c, None, "p", "w"), "a moved selection must reach the reader");
        assert_ne!(h0, content_hash(&a, Some(1), "p", "w"), "a moved focus must too");
    }

    #[test]
    fn a_selected_button_is_a_tab() {
        let mut b = node(Role::Button, "general");
        b.selected = true;
        let u = tree(&[b], None, "w");
        assert_eq!(u.nodes[0].1.role(), KRole::Tab);
        assert!(u.nodes[0].1.is_selected().unwrap_or(false));
    }
}
