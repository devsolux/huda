//! The languages in the real app without a window: what a change of language keeps, what a
//! keyboard and a screen reader get, and where everything is in each language.
use super::accessibility_tests::{App, clients, operable};
use super::*;
use eframe::egui::accesskit::{HasPopup, Node, Role, TextDirection, TreeUpdate};
use eframe::egui::{Event, Key, Modifiers, RawInput, Rect, pos2, vec2};
use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};

const WIDE: egui::Vec2 = vec2(1080.0, 780.0);
/// The smallest window the app allows.
const NARROW: egui::Vec2 = vec2(640.0, 480.0);

fn window(size: egui::Vec2, events: Vec<Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
        focused: true,
        events,
        ..Default::default()
    }
}

/// What is on screen once it has settled.
fn settled(app: &mut App, size: egui::Vec2) -> TreeUpdate {
    for _ in 0..4 {
        app.frame(window(size, Vec::new()));
    }
    app.frame(window(size, Vec::new()))
}

fn press(app: &mut App, key: Key) {
    let event = |pressed| Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    app.frame(window(WIDE, vec![event(true)]));
    app.frame(window(WIDE, vec![event(false)]));
}

fn root(update: &TreeUpdate) -> &Node {
    let id = update.tree.as_ref().unwrap().root;
    &update.nodes.iter().find(|(node, _)| *node == id).unwrap().1
}

/// Every node in the order a screen reader walks the tree.
fn nodes(update: &TreeUpdate) -> Vec<&Node> {
    let by_id: HashMap<_, _> = update.nodes.iter().map(|(id, node)| (*id, node)).collect();
    let mut waiting = vec![update.tree.as_ref().unwrap().root];
    let mut order = Vec::new();
    while let Some(id) = waiting.pop() {
        if let Some(node) = by_id.get(&id) {
            order.push(*node);
            waiting.extend(node.children().iter().rev());
        }
    }
    order
}

fn words(node: &Node) -> &str {
    node.label().or(node.value()).unwrap_or_default()
}

fn everything_said(update: &TreeUpdate) -> Vec<(Role, String, Option<String>)> {
    let said = |node: &&Node| {
        let value = node.value().map(str::to_owned);
        (node.role(), words(node).to_owned(), value)
    };
    nodes(update).iter().map(said).collect()
}

fn picker(update: &TreeUpdate) -> &Node {
    nodes(update)
        .into_iter()
        .find(|node| node.role() == Role::ComboBox)
        .expect("Settings has a language picker")
}

fn focused(update: &TreeUpdate) -> Option<&Node> {
    let found = update.nodes.iter().find(|(id, _)| *id == update.focus);
    found.map(|(_, node)| node)
}

fn direction(update: &TreeUpdate) -> (Option<&str>, Option<TextDirection>) {
    (root(update).language(), root(update).text_direction())
}

fn choose(app: &mut App, choice: Option<Language>) {
    let context = app.context.clone();
    app.desktop.choose_language(&context, choice);
}

/// Moves the focus to the language picker the way a keyboard does, and opens it.
fn open_picker(app: &mut App) {
    app.desktop.tab = Tab::Settings;
    settled(app, WIDE);
    for _ in 0..40 {
        press(app, Key::Tab);
        let update = app.frame(window(WIDE, Vec::new()));
        if focused(&update).is_some_and(|node| node.role() == Role::ComboBox) {
            press(app, Key::Enter);
            return;
        }
    }
    panic!("the picker cannot be reached with a keyboard");
}

/// Goes through the open list with an arrow key until this option has the focus, and takes it.
fn take(app: &mut App, arrow: Key, option: &str) {
    for _ in 0..Language::ALL.len() {
        press(app, arrow);
        let update = app.frame(window(WIDE, Vec::new()));
        if focused(&update).is_some_and(|node| words(node) == option) {
            press(app, Key::Enter);
            return;
        }
    }
    panic!("{option} cannot be reached with a keyboard");
}

#[test]
fn a_language_is_chosen_with_a_keyboard_and_saved() {
    let mut app = App::new();
    app.desktop.tab = Tab::Settings;
    let update = settled(&mut app, WIDE);
    let control = picker(&update);
    assert_eq!(control.label(), Some("Language"));
    assert_eq!(control.value(), Some("Automatic"));
    assert_eq!(control.has_popup(), Some(HasPopup::Menu));
    assert_eq!(control.is_expanded(), Some(false));
    let said = everything_said(&update);
    let active = "Follows your system. Active now: English.";
    assert!(said.iter().any(|(_, words, _)| words == active));

    open_picker(&mut app);
    let update = settled(&mut app, WIDE);
    assert_eq!(picker(&update).is_expanded(), Some(true));
    assert_eq!(focused(&update).map(words), Some("Automatic"));
    let offered: Vec<_> = nodes(&update)
        .iter()
        .map(|node| words(node).to_owned())
        .collect();
    for name in ["Automatic"]
        .into_iter()
        .chain(Language::ALL.map(Language::native_name))
    {
        assert!(offered.iter().any(|words| words == name), "{name}");
    }
    take(&mut app, Key::ArrowDown, "العربية");
    let update = settled(&mut app, WIDE);
    assert_eq!(app.desktop.tab, Tab::Settings, "the screen stays");
    assert_eq!(
        direction(&update),
        (Some("ar"), Some(TextDirection::RightToLeft))
    );
    let control = picker(&update);
    assert_eq!(control.label(), Some("اللغة"));
    assert_eq!(control.is_expanded(), Some(false), "the list is closed");
    assert_eq!(control.value(), Some("العربية"));
    let now = focused(&update).expect("the focus is still somewhere");
    assert_eq!(
        now.role(),
        Role::ComboBox,
        "the focus returns to the picker"
    );
    let profile = app.desktop.client.profile.clone();
    assert_eq!(profile.desktop_language().unwrap().as_deref(), Some("ar"));

    open_picker(&mut app);
    take(&mut app, Key::ArrowUp, "تلقائي");
    let update = settled(&mut app, WIDE);
    assert_eq!(
        direction(&update),
        (Some("en"), Some(TextDirection::LeftToRight))
    );
    assert_eq!(profile.desktop_language().unwrap(), None);
}

/// Types into the field that has this name.
fn enter(app: &mut App, name: &str, text: &str) {
    let update = settled(app, WIDE);
    let field = nodes(&update)
        .into_iter()
        .find(|node| {
            matches!(node.role(), Role::TextInput | Role::MultilineTextInput) && words(node) == name
        })
        .unwrap_or_else(|| panic!("no field called {name:?}"));
    let bounds = field.bounds().unwrap();
    let pos = pos2(
        f64::midpoint(bounds.x0, bounds.x1) as f32,
        f64::midpoint(bounds.y0, bounds.y1) as f32,
    );
    let button = |pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    app.frame(window(WIDE, vec![Event::PointerMoved(pos)]));
    app.frame(window(WIDE, vec![button(true)]));
    app.frame(window(WIDE, vec![button(false)]));
    app.frame(window(WIDE, vec![Event::Text(text.to_owned())]));
    app.frame(window(WIDE, vec![Event::PointerGone]));
}

#[test]
fn a_change_of_language_keeps_the_screen_and_everything_entered() {
    let mut app = App::new();
    app.desktop.clients.show_rows(clients());
    app.desktop.tab = Tab::Ask;
    enter(&mut app, "Question", "What does مشروع أ need?");
    app.desktop.tab = Tab::Clients;
    enter(&mut app, "Search clients", "cur");
    app.desktop.draft = "{\"label\": \"مشروع\"}".to_owned();
    app.desktop.operation = "assert_relation".to_owned();
    app.desktop.confirm_mutation = true;
    app.desktop.results.set(Ok(crate::graph::fixture()));
    app.desktop.results.view = results::View::Graph;
    let shown = app.desktop.results.shown();
    let screens = |app: &mut App| {
        Tab::ORDER.map(|tab| {
            app.desktop.tab = tab;
            everything_said(&settled(app, WIDE))
        })
    };
    let before = screens(&mut app);
    for language in [Language::Arabic, Language::German] {
        app.desktop.tab = Tab::Ask;
        choose(&mut app, Some(language));
        let update = settled(&mut app, WIDE);
        assert_eq!(app.desktop.tab, Tab::Ask);
        let values: Vec<_> = nodes(&update)
            .iter()
            .filter_map(|node| node.value())
            .collect();
        assert!(values.contains(&"What does مشروع أ need?"), "{values:?}");
        app.desktop.tab = Tab::Clients;
        let update = settled(&mut app, WIDE);
        let values: Vec<_> = nodes(&update)
            .iter()
            .filter_map(|node| node.value())
            .collect();
        assert!(values.contains(&"cur"), "{values:?}");
        assert_eq!(app.desktop.draft, "{\"label\": \"مشروع\"}");
        assert_eq!(app.desktop.operation, "assert_relation");
        assert!(app.desktop.confirm_mutation);
        assert_eq!(app.desktop.results.view, results::View::Graph);
        assert_eq!(app.desktop.results.shown(), shown);
    }
    choose(&mut app, None);
    assert_eq!(screens(&mut app), before, "everything reads as it did");
}

#[test]
fn a_dialog_that_is_open_changes_with_the_language() {
    let mut app = App::new();
    let rows = clients();
    app.desktop.clients.show_sheet(&rows[3]);
    app.desktop.clients.show_rows(rows);
    app.desktop.tab = Tab::Clients;
    settled(&mut app, WIDE);
    for (language, title, cancel) in [
        (Some(Language::Arabic), "قطع اتصال Codex", "إلغاء"),
        (Some(Language::Turkish), "Bağlantıyı kes: Codex", "Vazgeç"),
        (None, "Disconnect Codex", "Cancel"),
    ] {
        choose(&mut app, language);
        let update = settled(&mut app, WIDE);
        let all = nodes(&update);
        let dialog = all.iter().find(|node| node.role() == Role::Dialog);
        assert_eq!(dialog.map(|node| words(node)), Some(title));
        assert_eq!(focused(&update).map(words), Some(cancel));
    }
}

#[test]
fn a_choice_that_cannot_be_saved_says_so_and_still_applies() {
    let mut app = App::new();
    let folder = app.desktop.client.profile.directory().to_owned();
    std::fs::create_dir(folder.join("desktop.language")).unwrap();
    choose(&mut app, Some(Language::German));
    app.desktop.tab = Tab::Settings;
    let update = settled(&mut app, WIDE);
    assert_eq!(picker(&update).value(), Some("Deutsch"));
    let says_unsaved = |update: &TreeUpdate| {
        nodes(update)
            .iter()
            .any(|node| words(node).contains("konnte nicht gespeichert werden"))
    };
    assert!(says_unsaved(&update));
    std::fs::remove_dir(folder.join("desktop.language")).unwrap();
    choose(&mut app, Some(Language::German));
    assert!(!says_unsaved(&settled(&mut app, WIDE)));
}

/// Every area in every language, in a wide window and in the smallest one.
#[test]
fn every_area_reads_in_every_language_and_fits_its_window() {
    let mut app = App::new();
    app.desktop.clients.show_rows(clients());
    app.desktop.results.set(Ok(crate::graph::fixture()));
    let controls = |app: &mut App, tab: Tab| -> Vec<Role> {
        app.desktop.tab = tab;
        let update = settled(app, WIDE);
        let roles = nodes(&update).into_iter().map(Node::role);
        roles
            .filter(|role| operable(*role) || *role == Role::Heading)
            .collect()
    };
    let in_english: Vec<_> = Tab::ORDER
        .into_iter()
        .map(|tab| controls(&mut app, tab))
        .collect();
    for language in Language::ALL {
        choose(&mut app, Some(language));
        let t = i18n::of(&app.context);
        for (index, tab) in Tab::ORDER.into_iter().enumerate() {
            for size in [WIDE, NARROW] {
                app.desktop.tab = tab;
                let update = settled(&mut app, size);
                let at = format!("{language:?} {tab:?} {size:?}");
                assert_eq!(
                    direction(&update),
                    (
                        Some(language.id()),
                        Some(if language.is_rtl() {
                            TextDirection::RightToLeft
                        } else {
                            TextDirection::LeftToRight
                        })
                    )
                );
                let all = nodes(&update);
                let title = all.iter().find(|node| node.level() == Some(1)).unwrap();
                assert_eq!(words(title), bidi::plain(t.get(tab.title())), "{at}");
                let area = bidi::plain(t.get(tab.title()));
                let navigation = all
                    .iter()
                    .find(|node| node.role() == Role::Button && words(node) == area)
                    .and_then(|node| node.bounds())
                    .unwrap();
                let middle = f64::from(size.x / 2.0);
                assert_eq!(navigation.x0 > middle, language.is_rtl(), "{at}");
                for node in &all {
                    let name = words(node);
                    assert_eq!(name, bidi::plain(name), "{at}: a name is only words");
                    if !operable(node.role()) {
                        continue;
                    }
                    assert!(!name.trim().is_empty(), "{at}: unnamed {node:?}");
                    let bounds = node.bounds().unwrap();
                    assert!(
                        bounds.x0 >= -0.5 && bounds.x1 <= f64::from(size.x) + 0.5,
                        "{at}: {name:?} leaves the window: {bounds:?}"
                    );
                }
            }
            assert_eq!(
                controls(&mut app, tab),
                in_english[index],
                "{language:?} {tab:?}: the same controls in the same order"
            );
        }
    }
}

/// Every area said in English and in another language shares only names, data and the few words
/// that are the same in both.
#[test]
fn no_english_is_left_in_another_language() {
    const NAMES: [&str; 11] = [
        "Huda", "Core", "Bridge", "JSON", "en", "Codex", "Cursor", "Goose", "Kiro", "VS Code", "",
    ];
    // The fixture's entities, values and a relation type that is not one of Huda's own.
    const DATA: [&str; 12] = [
        "Library B",
        "Project A",
        "Supplier C",
        "2026",
        "{}",
        "Supplies",
        "Supplier",
        "Customer",
        "Product",
        "Since",
        "core:DEPENDS_ON@1",
        "core:SUPPLIES@1",
    ];
    let mut app = App::new();
    app.desktop.clients.show_rows(clients());
    app.desktop.results.set(Ok(crate::graph::fixture()));
    let folder = app.desktop.client.profile.directory().display().to_string();
    let mut said = |language| {
        choose(&mut app, Some(language));
        let mut all = BTreeSet::new();
        for view in [results::View::Readable, results::View::Graph] {
            app.desktop.results.view = view;
            for tab in Tab::ORDER {
                app.desktop.tab = tab;
                let update = settled(&mut app, WIDE);
                all.extend(
                    everything_said(&update)
                        .into_iter()
                        .map(|(_, name, _)| name),
                );
            }
        }
        all
    };
    let english = said(Language::English);
    assert!(english.len() > 100, "the whole app was read");
    for (language, same) in [
        (
            Language::German,
            &["Editor", "Graph", "Operation", "System", "Version"][..],
        ),
        (Language::Turkish, &[]),
        (Language::Spanish, &["Editor"]),
        (
            Language::French,
            &[
                "1 assertion",
                "3 relations",
                "Active",
                "Question",
                "Sources",
                "Version",
            ],
        ),
        (Language::Arabic, &[]),
    ] {
        let translated = said(language);
        let left: Vec<_> = english
            .intersection(&translated)
            .map(|name| {
                if name.starts_with("Version ") {
                    "Version"
                } else {
                    name
                }
            })
            .filter(|name| !NAMES.contains(name) && !DATA.contains(name) && *name != folder)
            .collect();
        assert_eq!(left, same, "{language:?}");
    }
}

thread_local! {
    static SYSTEM: Cell<&'static str> = const { Cell::new("en-US") };
}

/// The languages this pretended system prefers.
fn pretended() -> Vec<String> {
    vec![SYSTEM.get().to_owned()]
}

#[test]
fn automatic_follows_the_system_while_huda_runs_and_a_choice_does_not() {
    let mut app = App::new();
    app.desktop.languages = Languages::load(Some(&app.desktop.client.profile), pretended);
    app.desktop.tab = Tab::Ask;
    app.desktop.question = "What needs مشروع أ?".to_owned();
    let look = |app: &mut App| {
        // The app looks once a second.
        app.desktop.language_checked = std::time::Instant::now() - TICK;
        let context = app.context.clone();
        app.desktop.follow_system_language(&context);
        root(&settled(app, WIDE)).language().unwrap().to_owned()
    };
    assert_eq!(look(&mut app), "en");
    SYSTEM.set("ar-EG");
    assert_eq!(look(&mut app), "ar");
    assert_eq!(app.desktop.tab, Tab::Ask);
    assert_eq!(app.desktop.question, "What needs مشروع أ?");
    let profile = app.desktop.client.profile.clone();
    assert_eq!(profile.desktop_language().unwrap(), None, "it is no choice");
    choose(&mut app, Some(Language::French));
    SYSTEM.set("tr-TR");
    assert_eq!(look(&mut app), "fr", "a choice stays");
    choose(&mut app, None);
    assert_eq!(look(&mut app), "tr");
}
