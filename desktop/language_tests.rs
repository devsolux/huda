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
    app.desktop.editor.draft = "{\"label\": \"مشروع\"}".to_owned();
    app.desktop.editor.operation = "assert_relation".to_owned();
    app.desktop.editor.confirmed = true;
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
        assert_eq!(app.desktop.editor.draft, "{\"label\": \"مشروع\"}");
        assert_eq!(app.desktop.editor.operation, "assert_relation");
        assert!(app.desktop.editor.confirmed);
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

fn command(key: Key) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        })
        .to_vec()
}

fn bounds_of(update: &TreeUpdate, name: &str) -> egui::accesskit::Rect {
    let found = nodes(update)
        .into_iter()
        .find(|node| operable(node.role()) && words(node) == name);
    found
        .and_then(Node::bounds)
        .unwrap_or_else(|| panic!("no control called {name:?}"))
}

/// The smallest window is too low for Settings, so the area scrolls, and it follows the keyboard.
#[test]
fn a_keyboard_reaches_what_a_low_window_cannot_show_at_once() {
    let mut app = App::new();
    app.desktop.tab = Tab::Settings;
    let update = settled(&mut app, NARROW);
    let last = "Quit Huda and Core";
    let height = f64::from(NARROW.y);
    assert!(bounds_of(&update, last).y0 > height, "it starts below");
    for _ in 0..40 {
        for pressed in [true, false] {
            let event = Event::Key {
                key: Key::Tab,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            app.frame(window(NARROW, vec![event]));
        }
        let update = app.frame(window(NARROW, Vec::new()));
        if focused(&update).is_some_and(|node| words(node) == last) {
            // The area glides there, so give it the time that takes.
            let start = app.context.input(|input| input.time);
            for step in 1..=20 {
                let mut input = window(NARROW, Vec::new());
                input.time = Some(start + f64::from(step) * 0.1);
                app.frame(input);
            }
            let bounds = bounds_of(&app.frame(window(NARROW, Vec::new())), last);
            assert!(
                bounds.y0 >= 0.0 && bounds.y1 <= height,
                "it is in sight: {bounds:?}"
            );
            return;
        }
    }
    panic!("the last control cannot be reached with a keyboard");
}

#[test]
fn the_sidebar_collapses_to_icons_and_keeps_every_name() {
    let mut app = App::new();
    let width = |app: &mut App| {
        let update = settled(app, WIDE);
        let areas = Tab::ORDER.map(|tab| bounds_of(&update, tab.title().english[0]));
        areas[0].x1 - areas[0].x0
    };
    let wide = width(&mut app);
    let context = app.context.clone();
    app.desktop.toggle_sidebar(&context);
    assert!(width(&mut app) < wide / 2.0);
    bounds_of(&settled(&mut app, WIDE), "Expand Sidebar");
    app.desktop.toggle_sidebar(&context);
    assert_eq!(width(&mut app), wide);
    // A narrow window has no room for names, so it does not offer them.
    let update = settled(&mut app, NARROW);
    let offered = |name: &str| nodes(&update).iter().any(|node| words(node) == name);
    assert!(!offered("Collapse Sidebar") && !offered("Expand Sidebar"));
}

#[test]
fn a_question_is_asked_with_command_return_and_never_empty() {
    let mut app = App::new();
    app.desktop.tab = Tab::Ask;
    settled(&mut app, WIDE);
    app.frame(window(WIDE, command(Key::Enter)));
    assert!(app.desktop.results.is_empty(), "there is no question yet");
    app.desktop.question = "What needs Library B?".to_owned();
    app.frame(window(WIDE, command(Key::Enter)));
    // This profile is not set up, so the request stops here, and says why.
    assert!(app.desktop.pending.is_none());
    assert!(app.desktop.results.shown().contains("not set up"));
    assert_eq!(app.desktop.question, "What needs Library B?");
}

#[test]
fn each_area_runs_its_own_operations_and_authorizes_them_alone() {
    for name in SOURCE_OPERATIONS.iter().chain(&INTEGRATION_OPERATIONS) {
        let mut all = huda::api::contracts::OPERATIONS.iter();
        assert!(all.any(|operation| operation.name == *name), "{name}");
    }
    let mut app = App::new();
    for tab in [Tab::Editor, Tab::Sources, Tab::Integrations] {
        app.desktop.tab = tab;
        let (form, offered) = app.desktop.form();
        assert!(
            !form.writes(),
            "{tab:?} starts with an operation that only reads"
        );
        assert!(offered.iter().any(|(name, _)| *name == form.operation));
    }
    app.desktop.sources.operation = "admit_source".to_owned();
    app.desktop.sources.confirmed = true;
    assert!(!app.desktop.editor.confirmed && !app.desktop.integrations.confirmed);
    app.desktop.withdraw_authorizations();
    assert!(!app.desktop.sources.confirmed);
}

/// A Mac button waits for as long as it is held. Someone who presses slowly still presses it.
#[test]
fn a_slow_press_is_still_a_press() {
    let mut app = App::new();
    let update = settled(&mut app, WIDE);
    let scale = f64::from(app.context.pixels_per_point());
    let bounds = bounds_of(&update, "Ask Huda");
    let center = |low: f64, high: f64| ((low + high) / 2.0 / scale) as f32;
    let pos = egui::pos2(center(bounds.x0, bounds.x1), center(bounds.y0, bounds.y1));
    let start = app.context.input(|input| input.time);
    for (after, pressed) in [(0.1, true), (5.0, false)] {
        let button = Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let mut input = window(WIDE, vec![Event::PointerMoved(pos), button]);
        input.time = Some(start + after);
        app.frame(input);
    }
    assert_eq!(app.desktop.tab, Tab::Ask);
}
