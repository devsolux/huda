use super::*;
use crate::i18n::Language;
use eframe::egui::{Event, Modifiers, PointerButton, RawInput, pos2};

/// Whether a row shows these parts of a sentence, the first at the right. A font may draw two
/// letters as one, so an Arabic word is known by its first letter and the order of the others.
fn shows(row: &PlacedRow, parts: &[&str]) -> bool {
    let expected: String = parts.iter().rev().map(|part| turned(part)).collect();
    let seen = seen(row);
    let (seen, expected): (Vec<_>, Vec<_>) = (
        seen.split_whitespace().collect(),
        expected.split_whitespace().collect(),
    );
    let matches = seen.len() == expected.len()
        && seen.iter().zip(&expected).all(|(seen, expected)| {
            let mut letters = expected.chars();
            let in_order = seen.chars().all(|c| letters.any(|letter| letter == c));
            let whole = has_rtl(expected) || seen == expected;
            in_order && whole && seen.chars().next_back() == expected.chars().next_back()
        });
    if !matches {
        eprintln!("seen {seen:?}, expected {expected:?}");
    }
    matches
}

/// A part as the eye meets it from the left.
fn turned(part: &str) -> String {
    if has_rtl(part) {
        part.chars().rev().collect()
    } else {
        part.to_owned()
    }
}

/// One field in a window of its own.
struct Page {
    context: egui::Context,
    text: String,
    kind: Kind,
}

impl Page {
    fn new(language: Language) -> Self {
        let context = egui::Context::default();
        crate::theme::apply(&context);
        i18n::show(&context, i18n::Locale::of(language));
        Self {
            context,
            text: String::new(),
            kind: Kind::Text,
        }
    }

    fn draw<R>(&self, draw: impl Fn(&mut Ui) -> R) -> R {
        let mut drawn = None;
        // The first frame loads the fonts.
        for _ in 0..2 {
            let mut output = self.context.run_ui(RawInput::default(), |ui| {
                drawn = Some(draw(ui));
            });
            output.textures_delta.clear();
        }
        drawn.unwrap()
    }

    fn label(&self, words: &str, width: f32) -> Arc<Galley> {
        self.draw(|ui| {
            ui.set_max_width(width);
            match text(ui, words) {
                WidgetText::Galley(galley) => galley,
                other => panic!("{words:?} was left to egui: {other:?}"),
            }
        })
    }

    /// Draws the field once with these events, and tells where its caret and rows are.
    fn field(&mut self, events: Vec<Event>) -> (usize, usize) {
        let input = RawInput {
            focused: true,
            events,
            time: Some(self.context.input(|input| input.time) + 0.05),
            ..Default::default()
        };
        let id = Id::unique("page-field");
        let (text, kind) = (&mut self.text, self.kind);
        let mut output = self.context.run_ui(input, |ui| {
            field(ui, id, text, kind, |edit| edit.desired_width(300.0));
        });
        output.textures_delta.clear();
        let state = TextEditState::load(&self.context, id);
        state
            .and_then(|state| state.cursor.char_range())
            .map_or((0, 0), |range| {
                (range.secondary.index.0, range.primary.index.0)
            })
    }

    fn typed(language: Language, text: &str) -> Self {
        let mut page = Self::new(language);
        page.field(Vec::new());
        page.context
            .memory_mut(|memory| memory.request_focus(Id::unique("page-field")));
        page.field(Vec::new());
        page.field(vec![Event::Text(text.to_owned())]);
        page.field(Vec::new());
        assert_eq!(page.text, text);
        page
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) -> (usize, usize) {
        self.field(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]);
        self.field(Vec::new())
    }

    fn rect(&self) -> Rect {
        let field = self.context.read_response(Id::unique("page-field"));
        field.unwrap().rect
    }

    fn button(&mut self, pos: Pos2, pressed: bool) -> (usize, usize) {
        self.field(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }])
    }

    fn click(&mut self, pos: Pos2) -> (usize, usize) {
        self.field(vec![Event::PointerMoved(pos)]);
        self.button(pos, true);
        self.button(pos, false)
    }
}

/// What the eye meets from left to right. A sign on a letter has no place of its own.
fn seen(row: &PlacedRow) -> String {
    let mut glyphs: Vec<&Glyph> = row
        .glyphs
        .iter()
        .filter(|glyph| glyph.advance_width > 0.0)
        .collect();
    glyphs.sort_by(|a, b| a.pos.x.total_cmp(&b.pos.x));
    glyphs.iter().map(|glyph| glyph.chr).collect()
}

const ARABIC: Language = Language::Arabic;
const ENGLISH: Language = Language::English;

#[test]
fn arabic_reads_from_the_right_and_latin_words_keep_their_order() {
    let page = Page::new(ARABIC);
    for parts in [
        &["نص عربي"][..],
        &["يستخدم ", "Huda", " هذه"],
        &["قبل ", "Project A", " وبعد ", "v2.1", " ثم"],
    ] {
        let galley = page.label(&parts.concat(), 1000.0);
        assert_eq!(galley.rows.len(), 1);
        assert!(shows(&galley.rows[0], parts));
        assert_eq!(galley.text(), parts.concat(), "its words stay as they are");
    }
}

#[test]
fn a_value_set_into_a_sentence_keeps_its_place() {
    let page = Page::new(ARABIC);
    let t = i18n::Locale::of(ARABIC);
    for (language, value) in [("arabic", "ملفه"), ("latin", "/a b/c.json")] {
        let values = [("kind", value), ("detail", "Too many roles")];
        let sentence = t.with(&i18n::messages::ERROR_DETAIL, &values);
        let galley = page.label(&sentence, 2000.0);
        assert_eq!(galley.text(), plain(&sentence));
        let after = [" رسالة ", "Huda", " بالإنجليزية: "];
        let parts = [value, after[0], after[1], after[2], "Too many roles"];
        assert!(shows(&galley.rows[0], &parts), "{language}");
    }
}

#[test]
fn brackets_enclose_what_they_enclosed() {
    let page = Page::new(ENGLISH);
    let galley = page.label("Done: مشروع (v2)", 1000.0);
    assert!(shows(&galley.rows[0], &["(v2)", " مشروع ", "Done:"]));
    // Where the font does not turn a bracket itself, it is turned before it is drawn.
    let piece = Piece {
        range: 0..3,
        kind: Flow::Reversed,
    };
    assert_eq!(Setter::drawn("(!]", &piece), "[!)");
}

#[test]
fn rows_wrap_at_words_and_share_their_right_edge() {
    let page = Page::new(ARABIC);
    let words = "يستخدم Huda هذه الصفحة ثم تعرف ما الذي يعتمد عليه Project A في هذه البيئة";
    let galley = page.label(words, 160.0);
    assert!(galley.rows.len() > 2);
    let mut waiting = words.split(' ').peekable();
    for row in &galley.rows {
        assert!(row.size.x <= 160.5);
        assert!((row.pos.x + row.size.x - galley.rect.right()).abs() < 0.5);
        let count = seen(row).split_whitespace().count();
        let mut parts: Vec<String> = Vec::new();
        for word in waiting.by_ref().take(count) {
            match parts.last_mut() {
                // Latin words beside each other are one part, which reads from the left.
                Some(last) if !has_rtl(last) && !has_rtl(word) => *last += &format!(" {word}"),
                _ => parts.push(word.to_owned()),
            }
        }
        let parts: Vec<String> = parts.iter().map(|part| format!(" {part} ")).collect();
        let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
        assert!(shows(row, &parts));
    }
    assert_eq!(waiting.peek(), None, "every word is there");
    let tops = galley.rows.iter().map(|row| row.pos.y);
    assert!(tops.is_sorted_by(|a, b| a < b));
}

#[test]
fn a_shortened_row_ends_in_an_ellipsis_at_its_left() {
    let page = Page::new(ARABIC);
    let galley = page.draw(|ui| {
        galley(
            ui,
            "اسم طويل جدا لكيان في الرسم",
            FontId::proportional(13.0),
            90.0,
        )
    });
    assert_eq!(galley.rows.len(), 1);
    assert!(galley.size().x <= 90.5);
    let row = seen(&galley.rows[0]);
    assert!(row.starts_with('…') && row.ends_with('ا'), "{row:?}");
}

#[test]
fn text_without_arabic_is_left_to_egui() {
    for language in [ENGLISH, ARABIC] {
        let page = Page::new(language);
        page.draw(|ui| {
            for words in ["", "Huda", "Ünï → 12", "/a/b (c)"] {
                assert!(
                    !matches!(text(ui, words), WidgetText::Galley(_)),
                    "{words:?}"
                );
            }
        });
    }
}

#[test]
fn a_galley_is_made_once_and_again_when_the_fonts_change() {
    let page = Page::new(ARABIC);
    let first = page.label("نص عربي", 500.0);
    let second = page.label("نص عربي", 500.0);
    assert!(Arc::ptr_eq(&first, &second));
    page.context.set_pixels_per_point(2.0);
    let third = page.label("نص عربي", 500.0);
    assert!(!Arc::ptr_eq(&first, &third), "its texture is another one");
}

#[test]
fn the_caret_follows_the_letters_of_a_right_to_left_field() {
    let none = Modifiers::NONE;
    let mut page = Page::typed(ARABIC, "سلام مُهيّأ");
    let count = page.text.chars().count();
    assert_eq!(
        page.field(Vec::new()),
        (count, count),
        "after what was typed"
    );
    assert_eq!(page.key(Key::Home, none), (0, 0));
    assert_eq!(page.key(Key::ArrowLeft, none), (1, 1), "left is onwards");
    assert_eq!(page.key(Key::ArrowLeft, none), (2, 2));
    assert_eq!(page.key(Key::ArrowRight, none), (1, 1), "right is back");
    assert_eq!(page.key(Key::ArrowLeft, Modifiers::SHIFT), (1, 2));
    page.field(vec![Event::Text("ك".to_owned())]);
    assert_eq!(page.text, "سكام مُهيّأ", "a selection is replaced");
    page.key(Key::Backspace, none);
    assert_eq!(page.text, "سام مُهيّأ");
}

#[test]
fn a_click_lands_on_the_letter_under_it() {
    let mut page = Page::typed(ARABIC, "كلمة أولى وكلمة أخيرة");
    let count = page.text.chars().count();
    let rect = page.rect();
    let row = rect.top() + 10.0;
    let at = |x: f32| pos2(x, row);
    assert_eq!(page.click(at(rect.right() - 2.0)), (0, 0), "the start");
    page.context.input_mut(|input| input.time += 1.0);
    assert_eq!(page.click(at(rect.left() + 2.0)), (count, count), "the end");
    let mut last = 0;
    for step in 1..12 {
        page.field(vec![Event::PointerMoved(at(rect.right()))]);
        let caret = page.click(at(rect.right() - 12.0 * step as f32)).1;
        assert!(caret >= last, "further left is further on");
        last = caret;
        for _ in 0..12 {
            page.field(Vec::new());
        }
    }
    assert!(last > 3 && last <= count);
}

#[test]
fn a_drag_selects_from_where_it_started_and_a_double_click_takes_a_word() {
    let mut page = Page::typed(ARABIC, "كلمة أولى");
    let rect = page.rect();
    let row = rect.top() + 10.0;
    let count = page.text.chars().count();
    page.field(vec![Event::PointerMoved(pos2(rect.right() - 2.0, row))]);
    page.button(pos2(rect.right() - 2.0, row), true);
    page.field(vec![Event::PointerMoved(pos2(rect.left() + 40.0, row))]);
    page.field(vec![Event::PointerMoved(pos2(rect.left() + 2.0, row))]);
    assert_eq!(page.field(Vec::new()), (0, count));
    page.button(pos2(rect.left() + 2.0, row), false);
    for _ in 0..20 {
        page.field(Vec::new());
    }
    let first_word = pos2(rect.right() - 14.0, row);
    page.click(first_word);
    assert_eq!(page.click(first_word), (0, 4), "the first word");
}

#[test]
fn the_vertical_arrows_keep_to_their_column() {
    let none = Modifiers::NONE;
    let mut page = Page::typed(ARABIC, "سطر أول\nسطر ثان");
    let (start, second) = (0, 8);
    page.key(Key::ArrowUp, none);
    page.key(Key::Home, none);
    assert_eq!(page.field(Vec::new()), (start, start));
    assert_eq!(page.key(Key::ArrowDown, none), (second, second));
    assert_eq!(page.key(Key::ArrowLeft, none), (second + 1, second + 1));
    assert_eq!(page.key(Key::ArrowUp, none), (1, 1));
    assert_eq!(page.key(Key::ArrowDown, Modifiers::SHIFT), (1, second + 1));
}

#[test]
fn a_field_of_code_starts_at_the_left_in_every_language() {
    for language in [ENGLISH, ARABIC] {
        let mut page = Page::new(language);
        page.kind = Kind::Code;
        page.text = "{\"label\": \"مشروع أ\"}".to_owned();
        page.field(Vec::new());
        let rect = page.rect();
        let row = rect.top() + 10.0;
        assert_eq!(page.click(pos2(rect.left() + 2.0, row)), (0, 0));
        for _ in 0..20 {
            page.field(Vec::new());
        }
        let count = page.text.chars().count();
        assert_eq!(page.click(pos2(rect.right() - 2.0, row)), (count, count));
        let none = Modifiers::NONE;
        assert_eq!(page.key(Key::Home, none), (0, 0));
        assert_eq!(page.key(Key::ArrowRight, none), (1, 1));
    }
}

/// A long answer holds many rows of Arabic; a frame that changes nothing must stay quick.
#[test]
fn a_long_text_is_laid_out_once() {
    let mut page = Page::new(ARABIC);
    page.kind = Kind::Code;
    page.text = "  \"label\": \"مشروع أ\",\n".repeat(2_000);
    page.field(Vec::new());
    page.field(Vec::new());
    let start = std::time::Instant::now();
    for _ in 0..10 {
        page.field(Vec::new());
    }
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
}

/// Captured text is not Huda's own: one endless word must not stop the window.
#[test]
fn an_endless_word_is_broken_into_rows_without_delay() {
    let page = Page::new(ARABIC);
    let word = format!("ش{}", "a1/".repeat(10_000));
    let start = std::time::Instant::now();
    let galley = page.label(&word, 300.0);
    let took = start.elapsed();
    assert!(galley.rows.len() > 300);
    assert!(galley.rows.iter().all(|row| row.size.x <= 300.5));
    // Half a second of work, and minutes if each row laid out all that follows it. Between the two
    // is room for a slow or busy computer.
    assert!(took.as_secs() < 30, "{took:?}");
}
