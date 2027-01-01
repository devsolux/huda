//! What a screen reader is told, read from the accessibility tree of the real app without a
//! window. This proves what VoiceOver receives, not how it speaks it.
use super::*;
use eframe::egui::accesskit::{Live, Node, NodeId, Role, Toggled, TreeUpdate};
use huda::mcp::clients::{Activity, ClientId, ClientState, ClientStatus};
use serde_json::json;
use std::collections::HashMap;

#[derive(Debug)]
struct Spoken {
    id: NodeId,
    role: Role,
    name: String,
    toggled: Option<Toggled>,
    live: Option<Live>,
    level: Option<usize>,
    modal: bool,
}

fn walk(id: NodeId, nodes: &HashMap<NodeId, &Node>, order: &mut Vec<Spoken>) {
    let Some(node) = nodes.get(&id) else { return };
    let name = node.label().or(node.value()).unwrap_or_default().to_owned();
    order.push(Spoken {
        id,
        role: node.role(),
        name,
        toggled: node.toggled(),
        live: node.live(),
        level: node.level(),
        modal: node.is_modal(),
    });
    for child in node.children() {
        walk(*child, nodes, order);
    }
}

/// The tree in the order a screen reader walks it.
fn walked(update: &TreeUpdate) -> Vec<Spoken> {
    let nodes: HashMap<NodeId, &Node> = update.nodes.iter().map(|(id, node)| (*id, node)).collect();
    let mut order = Vec::new();
    let root = update.tree.as_ref().map_or(update.focus, |tree| tree.root);
    walk(root, &nodes, &mut order);
    order
}

pub(super) struct App {
    pub context: egui::Context,
    pub desktop: Desktop,
    _folder: tempfile::TempDir,
}

/// The language these tests run in, whatever this computer prefers.
fn english() -> Vec<String> {
    vec!["en-US".to_owned()]
}

impl App {
    pub fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let context = egui::Context::default();
        theme::apply(&context);
        context.enable_accesskit();
        let profile = Profile::new(folder.path().join("profile")).unwrap();
        let lease = profile.desktop_lease().unwrap();
        let desktop = Desktop::new(profile, false, context.clone(), lease, english);
        Self {
            context,
            desktop,
            _folder: folder,
        }
    }

    /// One frame and all that comes out of it.
    pub fn output(&mut self, input: egui::RawInput) -> egui::FullOutput {
        let mut output = self.context.run_ui(input, |ui| self.desktop.body(ui));
        output.textures_delta.clear();
        output
    }

    /// One frame, and what a screen reader is told after it.
    pub fn frame(&mut self, input: egui::RawInput) -> TreeUpdate {
        let update = self.output(input).platform_output.accesskit_update;
        update.expect("accessibility is enabled")
    }

    /// Enough frames for a row to measure itself and focus to arrive.
    fn tree(&mut self) -> (Vec<Spoken>, NodeId) {
        for _ in 0..5 {
            self.frame(egui::RawInput::default());
        }
        let update = self.frame(egui::RawInput::default());
        (walked(&update), update.focus)
    }

    fn area(&mut self, tab: Tab) -> Vec<Spoken> {
        self.desktop.tab = tab;
        self.tree().0
    }
}

fn client(id: ClientId, name: &'static str, state: ClientState) -> ClientStatus {
    ClientStatus {
        client: id,
        name,
        state,
        note: None,
        error: None,
        path: None,
        snippet: Some("{ }".to_owned()),
        link: Some("https://example.invalid/"),
        uses_command: false,
        activity: Activity::default(),
    }
}

pub(super) fn clients() -> Vec<ClientStatus> {
    vec![
        client(ClientId::Cursor, "Cursor", ClientState::Available),
        client(ClientId::Kiro, "Kiro", ClientState::Available),
        client(ClientId::VsCode, "VS Code", ClientState::NeedsRepair),
        client(ClientId::Codex, "Codex", ClientState::Configured),
        client(ClientId::Goose, "Goose", ClientState::Manual),
    ]
}

pub(super) fn operable(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::CheckBox
            | Role::Switch
            | Role::ComboBox
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::Link
    )
}

fn position(tree: &[Spoken], name: &str) -> usize {
    tree.iter()
        .position(|node| node.name == name)
        .unwrap_or_else(|| panic!("nothing called {name:?}"))
}

#[test]
fn every_control_in_every_area_has_a_name() {
    let mut app = App::new();
    app.desktop.clients.show_rows(clients());
    for tab in Tab::ORDER {
        for node in app.area(tab) {
            if operable(node.role) {
                assert!(!node.name.trim().is_empty(), "{tab:?}: unnamed {node:?}");
                assert_ne!(node.name, "…", "{tab:?}: a glyph is not a name");
            }
        }
    }
}

#[test]
fn a_list_of_clients_never_repeats_a_controls_name() {
    let mut app = App::new();
    app.desktop.clients.show_rows(clients());
    let tree = app.area(Tab::Clients);
    let mut names: Vec<_> = tree
        .iter()
        .filter(|node| operable(node.role))
        .map(|node| node.name.as_str())
        .collect();
    let all = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), all, "{names:?}");
    for name in [
        "Connect Cursor",
        "Repair VS Code",
        "Disconnect Codex",
        "More for Goose",
    ] {
        position(&tree, name);
    }
}

#[test]
fn a_row_is_read_in_the_order_it_is_seen() {
    let mut app = App::new();
    app.desktop.clients.show_rows(clients());
    let tree = app.area(Tab::Clients);
    let (name, status) = (position(&tree, "Cursor"), position(&tree, "Ready"));
    let (action, more) = (
        position(&tree, "Connect Cursor"),
        position(&tree, "More for Cursor"),
    );
    assert!(
        name < status && status < action && action < more,
        "{tree:#?}"
    );
    let tree = app.area(Tab::Space);
    assert!(position(&tree, "Set up this profile") < position(&tree, "Initialize Profile"));
}

#[test]
fn each_area_has_one_top_heading_and_it_is_the_title() {
    let mut app = App::new();
    app.desktop.clients.show_rows(clients());
    for tab in Tab::ORDER {
        let tree = app.area(tab);
        let top: Vec<_> = tree
            .iter()
            .filter(|node| node.role == Role::Heading && node.level == Some(1))
            .map(|node| node.name.as_str())
            .collect();
        assert_eq!(top, tab.title().english, "{tab:?}");
    }
}

#[test]
fn a_section_title_is_a_heading_below_the_title() {
    let mut app = App::new();
    let tree = app.area(Tab::Settings);
    let startup = tree.iter().find(|node| node.name == "Startup").unwrap();
    assert_eq!((startup.role, startup.level), (Role::Heading, Some(2)));
}

#[test]
fn the_sidebar_is_navigation_and_says_where_you_are() {
    let mut app = App::new();
    let tree = app.area(Tab::Ask);
    assert!(tree.iter().any(|node| node.role == Role::Navigation));
    let selected: Vec<_> = tree
        .iter()
        .filter(|node| node.toggled == Some(Toggled::True))
        .map(|node| node.name.as_str())
        .collect();
    assert_eq!(selected, ["Ask Huda"]);
}

#[test]
fn a_compact_sidebar_keeps_its_names() {
    let mut app = App::new();
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(640.0, 480.0),
        )),
        ..Default::default()
    };
    app.frame(raw.clone());
    app.frame(raw.clone());
    let tree = walked(&app.frame(raw));
    for tab in Tab::ORDER {
        position(&tree, tab.title().english[0]);
    }
}

#[test]
fn a_setting_is_a_switch_that_reports_its_state() {
    let mut app = App::new();
    app.desktop.keep_running = true;
    let tree = app.area(Tab::Settings);
    let node = tree
        .iter()
        .find(|node| node.name == "Keep Running After Close" && node.role == Role::Switch)
        .unwrap();
    assert_eq!(node.toggled, Some(Toggled::True));
}

#[test]
fn a_core_that_does_not_stop_says_so_where_it_was_asked_to_and_keeps_the_answer() {
    let mut app = App::new();
    app.desktop.results.set(Ok(crate::graph::fixture()));
    app.desktop.tab = Tab::Space;
    let (sender, receiver) = mpsc::sync_channel(1);
    let busy = huda::error::Error::new("CORE_BUSY", "Try again");
    sender.send(Err(busy)).unwrap();
    app.desktop.stopping = Some(receiver);
    let context = app.context.clone();
    app.desktop.poll_stopping(&context);
    // The tray menu has the command too, so the page with the reason comes to the front.
    assert!(app.desktop.tab == Tab::Settings);
    let (tree, _) = app.tree();
    let reason = "The Core is still running. CORE_BUSY: Try again";
    assert!(position(&tree, reason) > position(&tree, "Quit Huda"));
    assert!(!app.desktop.results.is_empty());
    assert_eq!(app.desktop.results.shown(), "", "the answer is still there");
}

#[test]
fn closing_the_window_keeps_huda_in_the_tray_also_while_it_is_minimized() {
    let mut app = App::new();
    app.desktop.keep_running = true;
    let closed = |minimized| {
        let window = egui::ViewportInfo {
            events: vec![egui::ViewportEvent::Close],
            minimized: Some(minimized),
            ..Default::default()
        };
        egui::RawInput {
            viewports: std::iter::once((egui::ViewportId::ROOT, window)).collect(),
            ..Default::default()
        }
    };
    // eframe runs nothing but `logic` for a window that nobody sees.
    let stays = |app: &App, minimized, tray| {
        let output = app.context.run_logic(&closed(minimized), |context| {
            app.desktop.keep_running_after_close(context, tray);
        });
        let commands = output.viewport_commands.get(&egui::ViewportId::ROOT);
        commands.is_some_and(|all| all.contains(&egui::ViewportCommand::CancelClose))
    };
    assert!(stays(&app, false, true));
    assert!(stays(&app, true, true));
    assert!(!stays(&app, true, false), "no tray to come back from");
    app.desktop.keep_running = false;
    assert!(!stays(&app, true, true));
    app.desktop.keep_running = true;
    app.desktop.quitting = true;
    assert!(!stays(&app, true, true));
}

#[test]
fn a_sheet_is_a_modal_dialog_and_focus_lands_on_cancel() {
    let mut app = App::new();
    let rows = clients();
    app.desktop.clients.show_sheet(&rows[3]);
    app.desktop.clients.show_rows(rows);
    app.desktop.tab = Tab::Clients;
    let (tree, focus) = app.tree();
    let dialog = tree.iter().find(|node| node.role == Role::Dialog).unwrap();
    assert_eq!(dialog.name, "Disconnect Codex");
    assert!(dialog.modal);
    let focused = tree.iter().find(|node| node.id == focus).unwrap();
    assert_eq!(focused.name, "Cancel");
}

#[test]
fn a_problem_interrupts_and_a_result_waits_its_turn() {
    let mut app = App::new();
    app.desktop
        .results
        .set(Err(huda::error::Error::new("AUTH_REQUIRED", "Unlock it")));
    let tree = app.area(Tab::Diagnostics);
    let alert = tree.iter().find(|node| node.role == Role::Alert).unwrap();
    assert_eq!(alert.name, "AUTH_REQUIRED: Unlock it");
    assert_eq!(alert.live, Some(Live::Assertive));
    app.desktop
        .results
        .message(Text::Verbatim("Done".to_owned()));
    let tree = app.area(Tab::Diagnostics);
    let status = tree.iter().find(|node| node.role == Role::Status).unwrap();
    assert_eq!(status.live, Some(Live::Polite));
}

#[test]
fn a_negation_is_heard_before_the_parties_it_changes() {
    let mut app = App::new();
    app.desktop.results.set(Ok(json!({
        "entities": [{"entity_id": "e", "labels": ["rustls"]}],
        "relations": [{
            "relation": {
                "relation_type": "core:DEPENDS_ON@1",
                "roles": {"dependency": [{"kind": "entity", "entity_id": "e"}]},
                "polarity": "negative",
                "modality": "planned",
            },
            "assertions": [{"publication_status": "active", "stale": false}],
        }],
    })));
    let tree = app.area(Tab::Space);
    assert!(position(&tree, "Not, Planned, Depends on") < position(&tree, "rustls"));
}

#[test]
fn the_graph_is_named_controls_in_the_order_of_the_model() {
    let mut app = App::new();
    app.desktop.results.set(Ok(crate::graph::fixture()));
    app.desktop.results.view = results::View::Graph;
    let tree = app.area(Tab::Space);
    for node in tree.iter().filter(|node| operable(node.role)) {
        assert!(!node.name.trim().is_empty(), "an unnamed control: {node:?}");
    }
    let negation = position(
        &tree,
        "Not, Depends on: Supplier C as dependency, Library B as dependent. Active",
    );
    let first = position(
        &tree,
        "Depends on: Library B as dependency, Project A as dependent. Active",
    );
    let a = position(&tree, "Project A, Project, 2 relations in this graph");
    assert!(
        first < a && a < negation,
        "relations meet their parties in model order"
    );
    assert_eq!(tree[a].role, Role::Button);
    assert_eq!(
        tree[a].toggled,
        Some(Toggled::False),
        "a node says whether it is selected"
    );
    for name in ["List", "Graph", "JSON", "Fit", "Rearrange"] {
        position(&tree, name);
    }
}

#[test]
fn one_view_of_an_answer_is_chosen_and_says_so() {
    let mut app = App::new();
    app.desktop.results.set(Ok(crate::graph::fixture()));
    for (view, chosen) in [
        (results::View::Readable, "List"),
        (results::View::Graph, "Graph"),
        (results::View::Json, "JSON"),
    ] {
        app.desktop.results.view = view;
        let tree = app.area(Tab::Space);
        for name in ["List", "Graph", "JSON"] {
            let expected = if name == chosen {
                Toggled::True
            } else {
                Toggled::False
            };
            assert_eq!(tree[position(&tree, name)].toggled, Some(expected));
        }
    }
}

#[test]
fn an_area_with_no_answer_says_what_belongs_there_and_makes_way_for_one() {
    let mut app = App::new();
    let profile = app.desktop.client.profile.clone();
    let empty = "Your relations appear here";
    let says = |tree: &[Spoken]| tree.iter().any(|node| node.name == empty);
    assert!(!says(&app.area(Tab::Space)), "setup comes first");
    drop(huda::storage::Store::open(profile).unwrap());
    assert!(says(&app.area(Tab::Space)));
    app.desktop.results.set(Ok(crate::graph::fixture()));
    assert!(!says(&app.area(Tab::Space)));
}

/// They belong to the About window alone.
#[test]
fn settings_name_neither_the_version_nor_its_notes() {
    let mut app = App::new();
    let tree = app.area(Tab::Settings);
    position(&tree, "This Profile");
    for node in &tree {
        for word in [
            huda::VERSION,
            "Version",
            "What's New",
            "Released",
            huda::DESCRIPTION,
        ] {
            assert!(!node.name.contains(word), "{word:?} in {node:?}");
        }
        assert!(!node.name.contains("huda-desktop") && !node.name.contains("huda-app"));
    }
}
