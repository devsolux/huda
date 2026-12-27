//! The About window in the real app, without a screen. A stand-in for eframe shows it as a window
//! of its own, with a size, a monitor, a keyboard and a pointer, and reads its accessibility tree.
use super::accessibility_tests::App;
use super::release_notes::{Block, Kind, Release, Span};
use super::*;
use eframe::egui::accesskit::{Node, Role, TextDirection, TreeUpdate};
use eframe::egui::{
    Event, Key, Modifiers, RawInput, Rect, Vec2, ViewportCommand, ViewportEvent, ViewportInfo,
    pos2, vec2,
};
use std::cell::RefCell;

/// What the stand-in for the window system knows about the one other window.
#[derive(Default)]
struct Screen {
    monitor: Option<Vec2>,
    /// None until the window opens, and again once it is gone.
    size: Option<Vec2>,
    title: Option<String>,
    events: Vec<Event>,
    close: bool,
    commands: Vec<ViewportCommand>,
    tree: Option<TreeUpdate>,
    shown: usize,
}

thread_local! {
    static SCREEN: RefCell<Screen> = RefCell::default();
}

/// The real app with its windows. Each frame of the main window also draws the other one.
struct Windows {
    app: App,
    time: f64,
}

impl Windows {
    fn new() -> Self {
        let app = App::new();
        app.context.set_embed_viewports(false);
        SCREEN.set(Screen {
            monitor: Some(vec2(1600.0, 1000.0)),
            ..Default::default()
        });
        egui::Context::set_immediate_viewport_renderer(|context, viewport| {
            let egui::ImmediateViewport {
                ids,
                builder,
                mut viewport_ui_cb,
            } = viewport;
            assert_eq!(
                ids.this,
                about::viewport(),
                "there is only one other window"
            );
            let input = SCREEN.with_borrow_mut(|screen| {
                screen.shown += 1;
                screen.title = builder.title;
                assert_eq!(builder.resizable, Some(false));
                let size = *screen.size.get_or_insert(builder.inner_size.unwrap());
                let info = ViewportInfo {
                    parent: Some(ids.parent),
                    monitor_size: screen.monitor,
                    events: std::mem::take(&mut screen.close)
                        .then_some(ViewportEvent::Close)
                        .into_iter()
                        .collect(),
                    ..Default::default()
                };
                RawInput {
                    viewport_id: ids.this,
                    viewports: [(ids.this, info)].into_iter().collect(),
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                    focused: true,
                    events: std::mem::take(&mut screen.events),
                    time: Some(context.input(|input| input.time)),
                    ..Default::default()
                }
            });
            let mut output = context.run_ui(input, |ui| viewport_ui_cb(ui));
            output.textures_delta.clear();
            SCREEN.with_borrow_mut(|screen| screen.tree = output.platform_output.accesskit_update);
        });
        Self { app, time: 0.0 }
    }

    fn open(&mut self, notes: Option<Release>) {
        let context = self.app.context.clone();
        self.app.desktop.about.open_with(&context, notes);
        self.settle();
    }

    /// One frame of the app. The other window is gone when the app no longer shows it.
    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.1;
        let before = SCREEN.with_borrow_mut(|screen| {
            screen.events = events;
            screen.shown
        });
        let mut output = self.app.output(RawInput {
            time: Some(self.time),
            ..Default::default()
        });
        // The frame of the main window passes on what the other one asked for.
        let about = output.viewport_output.remove(&about::viewport());
        SCREEN.with_borrow_mut(|screen| {
            for command in about.into_iter().flat_map(|about| about.commands) {
                if let ViewportCommand::InnerSize(size) = command {
                    screen.size = Some(size);
                }
                screen.commands.push(command);
            }
            if screen.shown == before {
                screen.size = None;
                screen.tree = None;
            }
        });
    }

    fn settle(&mut self) {
        for _ in 0..6 {
            self.frame(Vec::new());
        }
    }

    fn press(&mut self, key: Key) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.settle();
    }

    fn is_open(&self) -> bool {
        SCREEN.with_borrow(|screen| screen.tree.is_some())
    }

    fn size(&self) -> Vec2 {
        SCREEN.with_borrow(|screen| screen.size.expect("the window is open"))
    }

    fn title(&self) -> String {
        SCREEN.with_borrow(|screen| screen.title.clone().unwrap())
    }

    /// Everything in the window: what it is, its words and where it is in points.
    fn nodes(&self) -> Vec<(Role, String, Rect)> {
        SCREEN.with_borrow(|screen| {
            let tree = screen.tree.as_ref().expect("the window is open");
            let place = |node: &Node| {
                node.bounds().map_or(Rect::NOTHING, |bounds| {
                    let point = |x: f64, y: f64| pos2(x as f32, y as f32);
                    Rect::from_min_max(point(bounds.x0, bounds.y0), point(bounds.x1, bounds.y1))
                })
            };
            let words = |node: &Node| node.label().or(node.value()).unwrap_or("").to_owned();
            tree.nodes
                .iter()
                .filter(|(_, node)| node.role() != Role::TextRun)
                .map(|(_, node)| (node.role(), words(node), place(node)))
                .collect()
        })
    }

    fn place(&self, words: &str) -> Rect {
        let nodes = self.nodes();
        let found = nodes.iter().find(|(_, name, _)| name == words);
        found
            .unwrap_or_else(|| panic!("no {words:?} in {nodes:?}"))
            .2
    }

    fn says(&self, words: &str) -> usize {
        let nodes = self.nodes();
        nodes
            .iter()
            .filter(|(_, name, _)| name.contains(words))
            .count()
    }

    fn panel(&self) -> Rect {
        let nodes = self.nodes();
        nodes
            .iter()
            .find(|(role, ..)| *role == Role::Region)
            .unwrap()
            .2
    }

    fn focused(&self) -> String {
        SCREEN.with_borrow(|screen| {
            let tree = screen.tree.as_ref().unwrap();
            let node = tree.nodes.iter().find(|(id, _)| *id == tree.focus);
            node.and_then(|(_, node)| node.label())
                .unwrap_or("")
                .to_owned()
        })
    }
}

fn block(kind: Kind, text: &str) -> Block {
    Block {
        kind,
        depth: 1,
        marker: (kind == Kind::Text).then(|| "•".to_owned()),
        spans: vec![Span {
            text: text.to_owned(),
            ..Default::default()
        }],
    }
}

fn notes(blocks: Vec<Block>) -> Option<Release> {
    Some(Release {
        version: huda::VERSION.to_owned(),
        date: Some("2026-12-26".to_owned()),
        blocks,
    })
}

fn long() -> Option<Release> {
    let entry = |number| block(Kind::Text, &format!("Entry {number}"));
    let mut blocks: Vec<Block> = (1..=1000).map(entry).collect();
    blocks.push(block(Kind::Text, "The very last entry"));
    notes(blocks)
}

const CLOSE: &str = "Close";
const NOTES: &str = "What's New";

#[test]
fn about_says_what_huda_is_with_its_version_once_and_the_bundled_notes() {
    let mut windows = Windows::new();
    let context = windows.app.context.clone();
    windows.app.desktop.about.open(&context);
    windows.settle();
    assert_eq!(windows.title(), "About Huda");
    windows.place(huda::APP_NAME);
    windows.place(huda::DESCRIPTION);
    windows.place(&format!("MIT License · {}", huda::COPYRIGHT));
    let version = format!("Version {}", huda::VERSION);
    let nodes = windows.nodes();
    let labels = nodes.iter().filter(|(_, name, _)| *name == version);
    assert_eq!(labels.count(), 1);
    windows.place("Added");
    assert_eq!(windows.says("Released on "), 1);
    // The panel has the name of its heading.
    let named: Vec<_> = nodes.iter().filter(|(_, name, _)| name == NOTES).collect();
    let roles: Vec<Role> = named.iter().map(|(role, ..)| *role).collect();
    assert!(
        roles.contains(&Role::Heading) && roles.contains(&Role::Region),
        "{roles:?}"
    );
}

#[test]
fn notes_of_another_version_or_none_at_all_say_so_and_keep_the_version() {
    let of = |version: &str| {
        let release = notes(vec![block(Kind::Text, "Stale-marker")]).map(|release| Release {
            version: version.to_owned(),
            ..release
        });
        serde_json::to_string(&release).unwrap()
    };
    assert!(about::notes_of(&of("1.9.0"), "1.9.0").is_some());
    for (payload, running) in [
        (of("1.9.0"), "1.10.0"),
        (of("1.9.0"), "1.9.0-rc.1"),
        ("null".to_owned(), "1.9.0"),
        (String::new(), "1.9.0"),
        ("{\"version\":\"1.9.0\"}".to_owned(), "1.9.0"),
    ] {
        assert_eq!(about::notes_of(&payload, running), None, "{payload:?}");
    }
    let mut windows = Windows::new();
    windows.open(None);
    windows.place("No release notes available for this version.");
    windows.place(&format!("Version {}", huda::VERSION));
    assert_eq!(windows.says("Released on"), 0);
}

#[test]
fn the_panel_is_450_points_high_however_long_the_notes_are() {
    let short = notes(vec![block(Kind::Text, "One entry")]);
    let nothing_to_say = notes(vec![block(Kind::Rule, "")]);
    let mut sizes = Vec::new();
    for release in [short, long(), nothing_to_say] {
        let mut windows = Windows::new();
        windows.open(release);
        assert_eq!(windows.panel().height().round(), 450.0);
        let window = Rect::from_min_size(pos2(0.0, 0.0), windows.size());
        for name in [huda::APP_NAME, NOTES, CLOSE] {
            assert!(window.contains_rect(windows.place(name)), "{name}");
        }
        assert!(windows.place(CLOSE).top() > windows.panel().bottom());
        sizes.push(windows.size());
    }
    assert_eq!(sizes[0], sizes[1]);
    assert_eq!(sizes[0], sizes[2]);
    // The empty state has no date above it, and the same panel.
    let mut windows = Windows::new();
    windows.open(None);
    assert_eq!(windows.panel().height().round(), 450.0);
    assert_eq!(windows.size().x, sizes[0].x);
}

#[test]
fn short_notes_do_not_scroll() {
    let mut windows = Windows::new();
    windows.open(notes(vec![block(Kind::Text, "One entry")]));
    let before = windows.place("One entry");
    for key in [Key::ArrowDown, Key::PageDown, Key::End] {
        windows.press(key);
        assert_eq!(windows.place("One entry"), before, "{key:?}");
    }
}

#[test]
fn a_keyboard_reads_long_notes_to_the_end_and_leaves_them_with_tab() {
    let mut windows = Windows::new();
    windows.open(long());
    let still = [NOTES, CLOSE].map(|name| windows.place(name));
    let last = "The very last entry";
    let (panel, first) = (windows.panel(), windows.place("Entry 1"));
    assert_eq!(windows.focused(), NOTES, "the notes have the focus");
    assert!(windows.place(last).top() > panel.bottom());

    windows.press(Key::ArrowDown);
    let row = first.top() - windows.place("Entry 1").top();
    assert!(row > 0.0);
    windows.press(Key::PageDown);
    let page = first.top() - windows.place("Entry 1").top() - row;
    assert!(page > 300.0 && page < 450.0, "{page}");
    windows.press(Key::PageUp);
    windows.press(Key::ArrowUp);
    assert_eq!(windows.place("Entry 1"), first);
    windows.press(Key::End);
    assert!(
        panel.contains_rect(windows.place(last)),
        "the last line is in sight"
    );
    windows.press(Key::PageDown);
    assert!(
        panel.contains_rect(windows.place(last)),
        "and nothing is after it"
    );
    assert_eq!([NOTES, CLOSE].map(|name| windows.place(name)), still);
    windows.press(Key::Home);
    assert_eq!(windows.place("Entry 1"), first);

    windows.press(Key::Tab);
    assert_eq!(windows.focused(), CLOSE);
    windows.press(Key::ArrowDown);
    assert_eq!(windows.place("Entry 1"), first, "only the notes scroll");
}

#[test]
fn a_wheel_reads_long_notes_to_the_end_and_moves_nothing_else() {
    let mut windows = Windows::new();
    windows.open(long());
    let still = [NOTES, CLOSE].map(|name| windows.place(name));
    let panel = windows.panel();
    let wheel = |windows: &mut Windows, pos| {
        windows.frame(vec![Event::PointerMoved(pos)]);
        windows.frame(vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -100_000.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        }]);
        for _ in 0..30 {
            windows.frame(Vec::new());
        }
    };
    let first = windows.place("Entry 1");
    wheel(&mut windows, pos2(250.0, 20.0));
    assert_eq!(
        windows.place("Entry 1"),
        first,
        "above the notes nothing scrolls"
    );
    wheel(&mut windows, panel.center());
    assert!(panel.contains_rect(windows.place("The very last entry")));
    assert_eq!([NOTES, CLOSE].map(|name| windows.place(name)), still);
}

#[test]
fn a_long_address_and_code_wrap_inside_the_panel() {
    let address = format!("https://example.com/{}", "abcdefghij".repeat(40));
    let code = format!(
        "first line\n    second line {}\nthird line",
        "x".repeat(200)
    );
    let mut windows = Windows::new();
    windows.open(notes(vec![
        block(Kind::Text, &address),
        block(Kind::Code, &code),
        block(Kind::Text, "After"),
    ]));
    let panel = windows.panel();
    for words in [&address, &code] {
        let place = windows.place(words);
        assert!(panel.x_range().contains(place.left()) && panel.x_range().contains(place.right()));
        assert!(place.height() > 70.0, "it takes several rows: {place:?}");
    }
    assert!(windows.place("After").top() > windows.place(&code).bottom());
}

#[test]
fn there_is_one_window_and_it_keeps_its_place_until_it_is_closed() {
    let mut windows = Windows::new();
    windows.open(long());
    let first = windows.place("Entry 1");
    windows.press(Key::PageDown);
    let read = windows.place("Entry 1");
    assert_ne!(read, first);
    // The menu again: the same window comes to the front as it was.
    SCREEN.with_borrow_mut(|screen| screen.commands.clear());
    windows.open(notes(vec![block(Kind::Text, "Another-marker")]));
    let focus = |command: &ViewportCommand| *command == ViewportCommand::Focus;
    assert!(SCREEN.with_borrow(|screen| screen.commands.iter().any(focus)));
    assert_eq!(windows.place("Entry 1"), read);
    assert_eq!(windows.says("Another-marker"), 0);

    // Each way to close it, and a fresh start after each.
    let close: [fn(&mut Windows); 3] = [
        |windows| windows.press(Key::Escape),
        |windows| {
            windows.press(Key::Tab);
            windows.press(Key::Enter);
        },
        |windows| {
            SCREEN.with_borrow_mut(|screen| screen.close = true);
            windows.settle();
        },
    ];
    for close in close {
        close(&mut windows);
        assert!(!windows.is_open());
        windows.open(long());
        assert_eq!(windows.place("Entry 1"), first, "it starts at the top");
        windows.press(Key::PageDown);
    }
}

#[test]
fn only_a_low_screen_makes_the_panel_lower_and_a_high_one_restores_it() {
    let mut windows = Windows::new();
    windows.open(long());
    let whole = windows.size();
    let monitor = |windows: &mut Windows, height| {
        SCREEN.with_borrow_mut(|screen| screen.monitor = Some(vec2(1600.0, height)));
        windows.settle();
    };
    monitor(&mut windows, 600.0);
    let panel = windows.panel().height();
    assert!(
        windows.size().y < 600.0 && panel < 450.0 && panel > 150.0,
        "{panel}"
    );
    let window = Rect::from_min_size(pos2(0.0, 0.0), windows.size());
    assert!(window.contains_rect(windows.place(CLOSE)));
    windows.press(Key::End);
    assert!(
        windows
            .panel()
            .contains_rect(windows.place("The very last entry"))
    );
    monitor(&mut windows, 1000.0);
    assert_eq!(
        (windows.size(), windows.panel().height().round()),
        (whole, 450.0)
    );

    // Enlarged text leaves fewer points of the same screen.
    let context = windows.app.context.clone();
    context.set_zoom_factor(2.0);
    monitor(&mut windows, 500.0);
    assert!(windows.panel().height() < 450.0);
    let window = Rect::from_min_size(pos2(0.0, 0.0), windows.size());
    assert!(window.contains_rect(windows.place(CLOSE)));
    context.set_zoom_factor(1.0);
    monitor(&mut windows, 1000.0);
    assert_eq!(
        (windows.size(), windows.panel().height().round()),
        (whole, 450.0)
    );
}

#[test]
fn about_speaks_every_language_and_changes_with_it() {
    let mut windows = Windows::new();
    windows.open(notes(vec![block(Kind::Text, "One entry")]));
    let context = windows.app.context.clone();
    for language in Language::ALL {
        windows
            .app
            .desktop
            .choose_language(&context, Some(language));
        windows.settle();
        let t = i18n::of(&context);
        let words = |message| bidi::plain(t.get(message));
        assert_eq!(windows.title(), words(&m::MENU_ABOUT));
        assert!(windows.title().contains(huda::APP_NAME), "{language:?}");
        assert_eq!(windows.panel().height().round(), 450.0, "{language:?}");
        let version = t.with(&m::ABOUT_VERSION, &[("version", huda::VERSION)]);
        assert_eq!(windows.says(&bidi::plain(&version)), 1, "{language:?}");
        let window = Rect::from_min_size(pos2(0.0, 0.0), windows.size());
        for message in [&m::ABOUT_NOTES, &m::ABOUT_CLOSE] {
            assert!(
                window.contains_rect(windows.place(&words(message))),
                "{language:?}"
            );
        }
        // The sidebar's side of the window and the notes, which stay English.
        let middle = windows.size().x / 2.0;
        assert_eq!(
            windows.place(&words(&m::ABOUT_CLOSE)).center().x < middle,
            language.is_rtl()
        );
        assert!(windows.place("One entry").left() < middle, "{language:?}");
        let direction = SCREEN.with_borrow(|screen| {
            let tree = screen.tree.as_ref().unwrap();
            let root = tree.tree.as_ref().unwrap().root;
            let root = tree.nodes.iter().find(|(id, _)| *id == root).unwrap();
            root.1.text_direction()
        });
        assert_eq!(
            direction == Some(TextDirection::RightToLeft),
            language.is_rtl()
        );
    }
}

/// Without a menu bar the sidebar opens the window. A Mac has it in its menu bar.
#[test]
fn the_sidebar_opens_about_where_there_is_no_menu_bar() {
    let mut windows = Windows::new();
    windows.settle();
    assert!(!windows.is_open(), "it opens only when asked");
    let update = windows.app.frame(RawInput::default());
    let (_, row) = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Button && node.label() == Some("About Huda"))
        .expect("the sidebar has it");
    let bounds = row.bounds().unwrap();
    let pos = pos2(
        f64::midpoint(bounds.x0, bounds.x1) as f32,
        f64::midpoint(bounds.y0, bounds.y1) as f32,
    );
    for pressed in [true, false] {
        let button = Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        windows.app.frame(RawInput {
            events: vec![Event::PointerMoved(pos), button],
            ..Default::default()
        });
    }
    windows.settle();
    assert!(windows.is_open());
    assert_eq!(windows.app.desktop.tab, Tab::Space, "the area stays");
}
