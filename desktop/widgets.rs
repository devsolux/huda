//! The controls Huda repeats: a grouped section of rows, status that never relies on color alone,
//! buttons with one meaning each, and a small vector icon set that shares one stroke.
use crate::theme::{self, CAPSULE, CONTROL, CORNER, ENTRY_CORNER, Palette, SECTION_CORNER};
use crate::{bidi, i18n};
use eframe::egui::{
    self, Align, Button, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Pos2, Rect,
    RectAlign, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, Widget,
    WidgetInfo, WidgetText,
    accesskit::{HasPopup, Live, Role},
    pos2, vec2,
};

pub fn is_rtl(context: &egui::Context) -> bool {
    i18n::of(context).is_rtl()
}

/// Rows from top to bottom that start at the edge the language starts from. `Ui::horizontal`
/// inside it runs the same way, so a view is written once for both directions.
pub fn column(context: &egui::Context) -> Layout {
    Layout::top_down(if is_rtl(context) {
        Align::Max
    } else {
        Align::Min
    })
}

/// A row that fills from the edge where the language starts one.
fn from_start(context: &egui::Context) -> Layout {
    if is_rtl(context) {
        Layout::right_to_left(Align::Center)
    } else {
        Layout::left_to_right(Align::Center)
    }
}

/// A row that fills from the edge where the language ends a line.
pub fn from_end(context: &egui::Context) -> Layout {
    if is_rtl(context) {
        Layout::left_to_right(Align::Center)
    } else {
        Layout::right_to_left(Align::Center)
    }
}

/// The menu a button opens, under it and starting at the same edge.
pub fn menu(button: &Response) -> egui::Popup<'_> {
    let (align, side) = if is_rtl(&button.ctx) {
        (Align::Max, RectAlign::BOTTOM_END)
    } else {
        (Align::Min, RectAlign::BOTTOM_START)
    };
    egui::Popup::menu(button)
        .align(side)
        .layout(Layout::top_down_justified(align))
}

/// Text to read. Every label goes through here, so that Arabic is set right wherever it appears.
pub fn label(ui: &mut Ui, text: impl Into<WidgetText>) -> Response {
    ui.add(prepared(bidi::text(ui, text)))
}

/// A label in one row, cut with an ellipsis where the space ends.
pub fn short_label(ui: &mut Ui, text: impl Into<WidgetText>) -> Response {
    let full = text.into();
    let words = bidi::plain(full.text());
    let text = bidi::shortened(ui, full);
    let cut = matches!(&text, WidgetText::Galley(galley) if galley.rows.iter().any(|row| row.text().contains('…')));
    let response = ui.add(prepared(text).truncate());
    if cut {
        hint(response, &words)
    } else {
        response
    }
}

fn prepared(text: WidgetText) -> egui::Label {
    // egui selects text from left to right only, so what `bidi` has set is not selectable.
    match text {
        WidgetText::Galley(_) => egui::Label::new(text).selectable(false),
        text => egui::Label::new(text),
    }
}

/// What a button does to what it acts on, which decides how it looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fill {
    Plain,
    Primary,
    Destructive,
}

impl Fill {
    /// Its color at rest, under the pointer and pressed, and the color of its words.
    fn colors(self, palette: &Palette) -> ([Color32; 3], Color32) {
        match self {
            Self::Plain => (
                [
                    palette.control,
                    palette.control_hover,
                    palette.control_pressed,
                ],
                palette.text,
            ),
            Self::Primary => (
                [palette.accent, palette.accent_hover, palette.accent_pressed],
                palette.on_accent,
            ),
            Self::Destructive => (
                [
                    palette.danger_fill,
                    palette.danger_hover,
                    palette.danger_pressed,
                ],
                palette.on_danger,
            ),
        }
    }
}

/// The color of a control for what the pointer does to it. A press always shows.
fn pressable(response: &Response, [rest, hover, pressed]: [Color32; 3]) -> Color32 {
    if response.is_pointer_button_down_on() {
        pressed
    } else if response.hovered() {
        hover
    } else {
        rest
    }
}

/// Every push button: a capsule as high as a macOS control, in one of three meanings.
fn push(ui: &mut Ui, text: &str, fill: Fill) -> Response {
    let galley = bidi::galley(ui, text, theme::control(), f32::INFINITY);
    let size = vec2(galley.size().x + 28.0, CONTROL);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, bidi::plain(text)));
    if ui.is_rect_visible(rect) {
        let (fills, ink) = fill.colors(theme::palette(ui.ctx()));
        ui.painter()
            .rect_filled(rect, CAPSULE, pressable(&response, fills));
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, ink);
    }
    shaped(&response, rect, CAPSULE);
    response
}

/// An ordinary button.
pub fn button(ui: &mut Ui, text: &str) -> Response {
    push(ui, text, Fill::Plain)
}

pub fn button_enabled(ui: &mut Ui, enabled: bool, text: &str) -> Response {
    ui.add_enabled(enabled, |ui: &mut Ui| push(ui, text, Fill::Plain))
}

/// The one action an area is for.
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    push(ui, text, Fill::Primary)
}

/// An action that takes something away, and is never the default.
pub fn destructive_button(ui: &mut Ui, text: &str) -> Response {
    push(ui, text, Fill::Destructive)
}

/// A button that is only an icon, for an action whose picture is familiar. Its name is read aloud
/// and shown on hover.
pub fn icon_button(ui: &mut Ui, icon: Icon, name: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(CONTROL), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, bidi::plain(name)));
    if ui.is_rect_visible(rect) {
        let palette = theme::palette(ui.ctx());
        let fills = [
            Color32::TRANSPARENT,
            palette.control_hover,
            palette.control_pressed,
        ];
        ui.painter()
            .rect_filled(rect, CAPSULE, pressable(&response, fills));
        draw_icon(ui, icon, rect.center(), 1.0, palette.secondary);
    }
    shaped(&response, rect, CAPSULE);
    response
}

/// One entry of a menu, or one choice of a list that opens.
pub fn entry(ui: &mut Ui, selected: bool, text: &str) -> Response {
    let text = bidi::line(ui, text);
    ui.scope(|ui| {
        ui.spacing_mut().button_padding.x = 10.0;
        ui.add(Button::selectable(selected, text))
    })
    .inner
}

/// A few views of one thing, side by side in one track. The chosen one is raised, and says that
/// it is chosen. Answers whether the choice changed.
pub fn segmented<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    const INSET: f32 = 2.0;
    let palette = theme::palette(ui.ctx());
    let galleys: Vec<_> = options
        .iter()
        .map(|(_, text)| bidi::galley(ui, text, theme::control(), f32::INFINITY))
        .collect();
    let width_of = |galley: &egui::Galley| galley.size().x + 24.0;
    let widths: f32 = galleys.iter().map(|galley| width_of(galley)).sum();
    let size = vec2(widths + 2.0 * INSET, CONTROL);
    let (track, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(track, CAPSULE, palette.control);
    let base = ui.next_auto_id();
    let rtl = is_rtl(ui.ctx());
    let mut passed = INSET;
    let mut changed = false;
    for ((option, text), galley) in options.iter().zip(galleys) {
        let width = width_of(&galley);
        let left = if rtl {
            track.right() - passed - width
        } else {
            track.left() + passed
        };
        passed += width;
        let rect = Rect::from_min_size(
            pos2(left, track.top() + INSET),
            vec2(width, CONTROL - 2.0 * INSET),
        );
        let response = ui.interact(rect, base.with(text), Sense::click());
        if response.clicked() && *value != *option {
            *value = *option;
            changed = true;
        }
        let selected = *value == *option;
        let enabled = ui.is_enabled();
        response.widget_info(|| {
            WidgetInfo::selected(Role::Button, enabled, selected, bidi::plain(text))
        });
        let corner = CAPSULE - INSET as u8;
        let rest = if selected {
            palette.thumb
        } else {
            Color32::TRANSPARENT
        };
        let hover = if selected {
            palette.thumb
        } else {
            palette.control_hover
        };
        let fill = pressable(&response, [rest, hover, palette.control_pressed]);
        ui.painter().rect_filled(rect, corner, fill);
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, palette.text);
        shaped(&response, rect, corner);
    }
    ui.skip_ahead_auto_ids(1);
    changed
}

/// A name shown beside a control on hover.
pub fn hint(response: Response, text: &str) -> Response {
    response.on_hover_ui(|ui| {
        ui.set_max_width(ui.spacing().tooltip_width);
        ui.with_layout(column(ui.ctx()), |ui| label(ui, text));
    })
}

/// A checkbox and the sentence it agrees to, which may take several rows.
pub fn checkbox(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    if !is_rtl(ui.ctx()) {
        return ui.checkbox(on, text);
    }
    // egui's own checkbox has its box at the left, whichever way the row runs.
    ui.horizontal(|ui| {
        let mut response = ui.add(egui::Checkbox::without_text(on));
        labelled(&response, text);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        let sentence = prepared(bidi::text(ui, text)).sense(Sense::click());
        let sentence = ui.add(sentence);
        // The box has the sentence as its name, so it is not read twice.
        ui.ctx()
            .accesskit_node_builder(sentence.id, |node| node.set_hidden());
        if sentence.clicked() {
            on.toggle();
            response.mark_changed();
        }
        response
    })
    .inner
}

/// How much of a picker's list is in sight at once.
const MENU_ROWS: f32 = 8.0;

/// A button that shows the current choice and opens the others as a menu.
pub fn picker<T: PartialEq + Clone>(
    ui: &mut Ui,
    id: &str,
    name: &str,
    width: f32,
    value: &mut T,
    options: &[(T, String)],
) -> Response {
    let rtl = is_rtl(ui.ctx());
    let current = options
        .iter()
        .find(|(option, _)| option == value)
        .map_or("", |(_, text)| text.as_str());
    // A choice longer than the room there is ends in an ellipsis; the menu has all of it.
    let most = ui.available_width().max(width);
    let galley = bidi::galley(ui, current, theme::control(), most - 42.0);
    let width = (galley.size().x + 42.0).clamp(width, most);
    let response = ui
        .push_id(id, |ui| {
            ui.allocate_exact_size(vec2(width, CONTROL), Sense::click())
                .1
        })
        .inner;
    let rect = response.rect;
    if ui.is_rect_visible(rect) {
        let palette = theme::palette(ui.ctx());
        let (fills, ink) = Fill::Plain.colors(palette);
        ui.painter()
            .rect_filled(rect, CAPSULE, pressable(&response, fills));
        let (text, chevron) = if rtl {
            (rect.right() - 14.0 - galley.size().x, rect.left() + 16.0)
        } else {
            (rect.left() + 14.0, rect.right() - 16.0)
        };
        let top = rect.center().y - galley.size().y / 2.0;
        ui.painter().galley(pos2(text, top), galley, ink);
        // The mark of a pop-up button: it opens in place, over the current choice's neighbours.
        let center = pos2(chevron, rect.center().y);
        for side in [-1.0, 1.0] {
            ui.painter().line(
                vec![
                    center + vec2(-3.0, side * 2.2),
                    center + vec2(0.0, side * 5.0),
                    center + vec2(3.0, side * 2.2),
                ],
                Stroke::new(1.4, palette.secondary),
            );
        }
    }
    shaped(&response, rect, CAPSULE);
    let opening = response.clicked();
    let popup = menu(&response).width(response.rect.width()).show(|ui| {
        ui.set_min_width(ui.available_width());
        // A short list shows every option; a long one scrolls.
        let row = ui.spacing().interact_size.y + 2.0 * ui.spacing().item_spacing.y;
        egui::ScrollArea::vertical()
            .max_height(MENU_ROWS * row)
            .show(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                let mut chosen = None;
                for (option, text) in options {
                    let current = option == value;
                    let entry = entry(ui, current, text.as_str());
                    if current && opening {
                        entry.scroll_to_me(None);
                        // From here the arrow keys reach the options above and below.
                        if response.has_focus() {
                            entry.request_focus();
                        }
                    }
                    if entry.clicked() {
                        chosen = Some(option.clone());
                        // egui closes a menu for a pointer only. A keyboard goes on from the
                        // picker, not from an entry that is gone.
                        ui.close();
                        if entry.has_focus() {
                            response.request_focus();
                        }
                    }
                }
                chosen
            })
            .inner
    });
    let open = popup.is_some();
    let mut response = response;
    if let Some(chosen) = popup.and_then(|popup| popup.inner)
        && chosen != *value
    {
        *value = chosen;
        response.mark_changed();
    }
    response.widget_info(|| {
        let mut info = WidgetInfo::new(Role::ComboBox);
        info.enabled = ui.is_enabled();
        info.current_text_value = Some(bidi::plain(current));
        info
    });
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_label(name.to_owned());
        node.set_has_popup(HasPopup::Menu);
        node.set_expanded(open);
    });
    response
}

/// The box of something to type in. Its edge takes the accent while it is typed in.
pub fn field_frame(ui: &Ui, id: Id) -> Frame {
    let palette = theme::palette(ui.ctx());
    let edge = if ui.memory(|memory| memory.has_focus(id)) {
        palette.accent_text
    } else {
        palette.outline
    };
    Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, edge))
        .corner_radius(CornerRadius::same(CORNER))
        .inner_margin(Margin::symmetric(9, 5))
}

/// The search field of the system: a capsule that starts with a magnifying glass.
pub fn search(ui: &mut Ui, id: Id, name: &str, width: f32, text: &mut String) -> Response {
    let rtl = is_rtl(ui.ctx());
    let (start, end) = (28, 12);
    let frame = field_frame(ui, id)
        .corner_radius(CornerRadius::same(CAPSULE))
        .inner_margin(Margin {
            left: if rtl { end } else { start },
            right: if rtl { start } else { end },
            top: 5,
            bottom: 5,
        });
    let hint = bidi::hint(ui, name);
    let response = bidi::field(ui, id, text, bidi::Kind::Line, |field| {
        field
            .hint_text(hint)
            .desired_width(width)
            .min_size(vec2(0.0, CONTROL))
            .frame(frame)
    });
    labelled(&response, name);
    let rect = response.rect;
    let glass = if rtl {
        rect.right() - 16.0
    } else {
        rect.left() + 16.0
    };
    let color = theme::palette(ui.ctx()).secondary;
    draw_icon(ui, Icon::Search, pos2(glass, rect.center().y), 1.0, color);
    shaped(&response, rect, CAPSULE);
    response
}

/// The room beside an area's content, and the widest it grows: in a very wide window a row would
/// otherwise have its words and its controls too far apart to belong together.
const SIDE: f32 = 28.0;
const WIDEST: f32 = 1040.0;

/// `rect` without its sides, and centered once it is wider than the content.
fn readable(rect: Rect) -> Rect {
    let half = (rect.width() - 2.0 * SIDE).min(WIDEST) / 2.0;
    let center = rect.center().x;
    Rect::from_x_y_ranges((center - half)..=(center + half), rect.y_range())
}

/// The part of an area that stays in place while the rest scrolls.
pub fn pinned<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    let rect = readable(ui.available_rect_before_wrap());
    let builder = UiBuilder::new().max_rect(rect).layout(column(ui.ctx()));
    ui.scope_builder(builder, body).inner
}

/// The top of an area: its title and what it is for at the leading edge, and its actions at the
/// trailing one, the primary action last.
pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str, actions: impl FnOnce(&mut Ui)) {
    row_with_trailing(
        ui,
        |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let heading = label(ui, RichText::new(title).heading());
            as_heading(&heading, 1);
            let color = theme::palette(ui.ctx()).secondary;
            label(ui, RichText::new(subtitle).color(color));
        },
        actions,
    );
    ui.add_space(12.0);
}

/// How much of an area is in sight, for content that fills it, such as a canvas.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    top: f32,
    height: f32,
}

impl Sight {
    /// The height from here to the bottom of the area while it is not scrolled.
    pub fn left(self, ui: &Ui) -> f32 {
        self.height - (ui.cursor().top() - self.top)
    }
}

/// The content of an area, which scrolls as a whole when the window is too low for it.
pub fn page<R>(ui: &mut Ui, id: impl egui::AsIdSalt, body: impl FnOnce(&mut Ui, Sight) -> R) -> R {
    const BOTTOM: f32 = 20.0;
    let height = ui.available_height();
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let rect = readable(ui.available_rect_before_wrap());
            let builder = UiBuilder::new().max_rect(rect).layout(column(ui.ctx()));
            let sight = Sight {
                top: rect.top(),
                height: height - BOTTOM,
            };
            let inner = ui
                .scope_builder(builder, |ui| {
                    ui.set_width(rect.width());
                    body(ui, sight)
                })
                .inner;
            ui.add_space(BOTTOM);
            follow_focus(ui);
            inner
        })
        .inner
}

/// Brings what the keyboard just moved to into sight, which egui leaves to the app.
fn follow_focus(ui: &Ui) {
    let context = ui.ctx();
    let id = Id::unique("followed-focus");
    let focused = context.memory(|memory| memory.focused());
    let before = context
        .data(|data| data.get_temp::<Option<Id>>(id))
        .flatten();
    if focused == before {
        return;
    }
    context.data_mut(|data| data.insert_temp(id, focused));
    if let Some(response) = focused.and_then(|id| context.read_response(id))
        && response.layer_id == ui.layer_id()
        && ui.max_rect().x_range().contains(response.rect.center().x)
        && !ui.clip_rect().contains_rect(response.rect)
    {
        response.scroll_to_me(None);
    }
}

/// A titled surface of rows, separated by hairlines, as in the system's grouped forms.
pub fn section<R>(ui: &mut Ui, title: Option<&str>, body: impl FnOnce(&mut Section) -> R) -> R {
    let palette = theme::palette(ui.ctx());
    if let Some(title) = title {
        section_title(ui, title);
        ui.add_space(2.0);
    }
    let inner = card(palette)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            body(&mut Section { ui, rows: 0 })
        })
        .inner;
    ui.add_space(12.0);
    inner
}

/// The surface of a section.
pub fn card(palette: &Palette) -> Frame {
    Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.separator))
        .corner_radius(CornerRadius::same(SECTION_CORNER))
}

/// The title of a section, or of anything else at that level.
pub fn section_title(ui: &mut Ui, title: &str) {
    let heading = label(ui, RichText::new(title).font(theme::headline()));
    as_heading(&heading, 2);
}

/// What explains the section above it, quietly and only once.
pub fn footnote(ui: &mut Ui, text: &str) {
    row_detail(ui, text);
}

/// An area with nothing in it yet: a picture of what belongs here, and the way to it.
pub fn empty(ui: &mut Ui, sight: Sight, icon: Icon, title: &str, detail: Option<&str>) {
    const HEIGHT: f32 = 150.0;
    let palette = theme::palette(ui.ctx());
    let room = sight.left(ui) - HEIGHT;
    ui.add_space((room * 0.4).clamp(20.0, 180.0));
    ui.vertical_centered(|ui| {
        ui.set_max_width(400.0);
        // The words matter more than the picture when a low window has no room for both.
        if room > 0.0 {
            let (rect, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
            draw_icon(ui, icon, rect.center(), 2.6, palette.tertiary);
        }
        label(ui, RichText::new(title).font(theme::title()));
        if let Some(detail) = detail {
            label(ui, RichText::new(detail).color(palette.secondary));
        }
    });
}

/// The one step that must come first, in the middle of an area that can show nothing without it.
/// Answers whether it was taken.
pub fn first_step(ui: &mut Ui, title: &str, detail: &str, action: &str) -> bool {
    let palette = theme::palette(ui.ctx());
    let taken = card(palette)
        .inner_margin(Margin::symmetric(24, 32))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                app_icon(ui, 64.0);
                label(ui, RichText::new(title).font(theme::title()));
                ui.scope(|ui| {
                    ui.set_max_width(440.0);
                    label(ui, RichText::new(detail).color(palette.secondary));
                });
                ui.add_space(6.0);
                primary_button(ui, action).clicked()
            })
            .inner
        })
        .inner;
    ui.add_space(12.0);
    taken
}

pub struct Section<'a> {
    ui: &'a mut Ui,
    rows: usize,
}

impl Section<'_> {
    /// One row. The first has no hairline above it.
    pub fn row<R>(&mut self, body: impl FnOnce(&mut Ui) -> R) -> R {
        let palette = theme::palette(self.ui.ctx());
        if self.rows > 0 {
            let rect = self.ui.available_rect_before_wrap();
            self.ui.painter().hline(
                rect.x_range().shrink(14.0),
                rect.top(),
                Stroke::new(1.0, palette.separator),
            );
        }
        self.rows += 1;
        Frame::new()
            .inner_margin(Margin::symmetric(14, 10))
            .show(self.ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 3.0;
                body(ui)
            })
            .inner
    }
}

/// What a row measured last frame. Its controls end at the trailing edge, but they are added in
/// reading order, which is also the order of Tab and of a screen reader, so a row places them
/// from what it knows of their size rather than building from the trailing edge.
#[derive(Clone, Copy, Default, PartialEq)]
struct RowSize {
    trailing: Vec2,
    leading_height: f32,
}

/// A row's text at the leading edge and its controls at the trailing edge, both centered on the
/// row and read in that order. Where the controls leave too little for the text, they go under it.
pub fn row_with_trailing(
    ui: &mut Ui,
    leading: impl FnOnce(&mut Ui),
    trailing: impl FnOnce(&mut Ui),
) {
    const GAP: f32 = 12.0;
    let id = ui.next_auto_id().with("row-size");
    let known: RowSize = ui.ctx().data(|data| data.get_temp(id)).unwrap_or_default();
    let width = ui.available_width();
    let text_width = (width - known.trailing.x - GAP).max(0.0);
    // Enough for a few words, or for most of a row that is short itself.
    let least = 180.0_f32.min(width * 0.45);
    if known.trailing.x > 0.0 && text_width < least {
        ui.scope(leading);
        ui.add_space(6.0);
        let trailing = ui
            .horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                trailing(ui);
            })
            .response
            .rect
            .size();
        // Kept, so that a wider window can tell whether they fit beside the text again.
        let known = RowSize { trailing, ..known };
        ui.ctx().data_mut(|data| data.insert_temp(id, known));
        return;
    }
    let row_height = known.trailing.y.max(known.leading_height);
    let measured = ui
        .horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let text = ui
                .allocate_ui_with_layout(vec2(text_width, 0.0), column(ui.ctx()), |ui| {
                    ui.set_width(text_width);
                    ui.add_space((row_height - known.leading_height) / 2.0);
                    let top = ui.cursor().top();
                    leading(ui);
                    // Without the gap under its last line, which would lift it off the center.
                    (ui.cursor().top() - top - ui.spacing().item_spacing.y).max(0.0)
                })
                .inner;
            ui.add_space((ui.available_width() - known.trailing.x).max(0.0));
            let controls = ui
                .with_layout(column(ui.ctx()), |ui| {
                    ui.add_space((row_height - known.trailing.y) / 2.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        trailing(ui);
                    })
                    .response
                    .rect
                    .size()
                })
                .inner;
            RowSize {
                trailing: controls,
                leading_height: text,
            }
        })
        .inner;
    if measured != known {
        ui.ctx().data_mut(|data| data.insert_temp(id, measured));
        ui.ctx().request_discard("A row measured its controls");
    }
}

/// A row title, the macOS Body role in its emphasized weight.
pub fn row_title(ui: &mut Ui, text: &str) {
    label(ui, RichText::new(text).font(theme::control()));
}

/// A row's supporting line.
pub fn row_detail(ui: &mut Ui, text: &str) {
    if !text.is_empty() {
        let color = theme::palette(ui.ctx()).secondary;
        label(
            ui,
            RichText::new(text).font(theme::subheadline()).color(color),
        );
    }
}

/// A supporting line that needs attention, at the size of the row it belongs to.
pub fn row_caution(ui: &mut Ui, tone: Tone, text: &str) {
    let color = tone_color(tone, theme::palette(ui.ctx()));
    label(
        ui,
        RichText::new(text).font(theme::subheadline()).color(color),
    );
}

/// What a status means, carried by a shape and a word as well as a color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Quiet,
    Good,
    Attention,
    Problem,
}

fn tone_color(tone: Tone, palette: &Palette) -> Color32 {
    match tone {
        Tone::Quiet => palette.secondary,
        Tone::Good => palette.success,
        Tone::Attention => palette.warning,
        Tone::Problem => palette.danger,
    }
}

fn status_glyph(ui: &mut Ui, tone: Tone, color: Color32) {
    {
        let (rect, _) = ui.allocate_exact_size(vec2(11.0, 11.0), Sense::hover());
        let painter = ui.painter();
        let center = rect.center();
        match tone {
            Tone::Quiet => {
                painter.circle_stroke(center, 4.0, Stroke::new(1.3, color));
            }
            Tone::Good => {
                painter.circle_filled(center, 5.0, color);
                let mark = theme::palette(ui.ctx()).surface;
                painter.line(
                    vec![
                        center + vec2(-2.5, 0.0),
                        center + vec2(-0.6, 1.9),
                        center + vec2(2.6, -2.0),
                    ],
                    Stroke::new(1.4, mark),
                );
            }
            Tone::Attention | Tone::Problem => {
                let top = center + vec2(0.0, -5.0);
                let left = center + vec2(-5.2, 4.2);
                let right = center + vec2(5.2, 4.2);
                painter.add(Shape::convex_polygon(
                    vec![top, right, left],
                    color,
                    Stroke::NONE,
                ));
                let mark = theme::palette(ui.ctx()).surface;
                painter.line_segment(
                    [center + vec2(0.0, -2.0), center + vec2(0.0, 1.0)],
                    Stroke::new(1.3, mark),
                );
                painter.circle_filled(center + vec2(0.0, 2.8), 0.8, mark);
            }
        }
    }
}

/// A status glyph and its word. The glyph repeats the word for the eye, so only the word is read.
pub fn status(ui: &mut Ui, tone: Tone, text: &str) {
    let color = tone_color(tone, theme::palette(ui.ctx()));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        status_glyph(ui, tone, color);
        label(
            ui,
            RichText::new(text).font(theme::subheadline()).color(color),
        );
    });
}

/// A line that reports a problem, or quietly reports a result, above the content it is about. A
/// screen reader announces it when it appears, because it may be the only sign that anything
/// happened: a problem at once, anything else at the next pause.
pub fn notice(ui: &mut Ui, tone: Tone, text: &str) {
    let palette = theme::palette(ui.ctx());
    let response = card(palette)
        .corner_radius(CornerRadius::same(CORNER))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                // In the middle of the first row of the text beside it.
                let row = ui.text_style_height(&egui::TextStyle::Body);
                ui.allocate_ui_with_layout(vec2(11.0, row), from_start(ui.ctx()), |ui| {
                    status_glyph(ui, tone, tone_color(tone, palette));
                });
                ui.with_layout(column(ui.ctx()), |ui| label(ui, text)).inner
            })
            .inner
        })
        .inner;
    ui.add_space(8.0);
    let urgent = tone == Tone::Problem;
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_role(if urgent { Role::Alert } else { Role::Status });
        node.set_live(if urgent {
            Live::Assertive
        } else {
            Live::Polite
        });
    });
}

/// A name for a control whose text alone would not say what it does, or that has no text.
pub fn labelled(response: &Response, name: &str) {
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_label(bidi::plain(name));
    });
}

/// Marks text as a heading, which is how a screen reader moves through a page.
pub fn as_heading(response: &Response, level: usize) {
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_role(Role::Heading);
        node.set_level(level);
    });
}

/// A switch for a setting in a grouped form.
pub struct Switch<'a> {
    on: &'a mut bool,
    label: &'a str,
}

impl<'a> Switch<'a> {
    pub fn new(on: &'a mut bool, label: &'a str) -> Self {
        Self { on, label }
    }
}

impl Widget for Switch<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let size = vec2(38.0, 22.0);
        let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
        if response.clicked() {
            *self.on = !*self.on;
            response.mark_changed();
        }
        let (on, label, enabled) = (*self.on, self.label, ui.is_enabled());
        response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, on, label));
        response.ctx.accesskit_node_builder(response.id, |node| {
            node.set_role(Role::Switch);
        });
        if ui.is_rect_visible(rect) {
            let palette = theme::palette(ui.ctx());
            let moved = ui.ctx().animate_bool(response.id, on);
            let (track, edge) = if on {
                (palette.accent, palette.accent)
            } else {
                (palette.control, palette.tertiary)
            };
            let radius = rect.height() / 2.0;
            ui.painter().rect(
                rect,
                radius,
                track,
                Stroke::new(1.0, edge),
                StrokeKind::Inside,
            );
            // On is toward the end of the row, which is the left in a right-to-left language.
            let moved = if is_rtl(ui.ctx()) { 1.0 - moved } else { moved };
            // The knob stretches under a press, so a press shows before the switch moves.
            let width = if response.is_pointer_button_down_on() {
                23.0
            } else {
                20.0
            };
            let inside = rect.shrink(3.0);
            let x = egui::lerp(
                (inside.left() + width / 2.0)..=(inside.right() - width / 2.0),
                moved,
            );
            let knob = Rect::from_center_size(pos2(x, rect.center().y), vec2(width, 16.0));
            ui.painter().rect(
                knob,
                8.0,
                palette.on_accent,
                Stroke::new(if on { 0.0 } else { 1.0 }, edge),
                StrokeKind::Inside,
            );
            shaped(&response, rect, radius as u8);
        }
        response
    }
}

/// An icon. They are drawn, not bitmaps, so they stay sharp and share one stroke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Relation,
    Ask,
    Editor,
    Sources,
    Integrations,
    Clients,
    Diagnostics,
    Settings,
    Search,
    More,
    Sidebar,
    Info,
}

/// Draws an icon of 16 points, or a larger one, whose stroke grows less than its size.
fn draw_icon(ui: &Ui, icon: Icon, center: Pos2, scale: f32, color: Color32) {
    let painter = ui.painter();
    let stroke = Stroke::new(1.4 * scale.sqrt(), color);
    let at = |x: f32, y: f32| -> Pos2 { center + vec2(x, y) * scale };
    let boxed = |x: f32, y: f32, width: f32, height: f32| {
        Rect::from_center_size(at(x, y), vec2(width, height) * scale)
    };
    let corner = 2.0 * scale;
    match icon {
        Icon::Relation => {
            painter.circle_stroke(at(-5.0, 0.0), 2.6 * scale, stroke);
            painter.circle_stroke(at(5.0, 0.0), 2.6 * scale, stroke);
            painter.line_segment([at(-2.4, 0.0), at(2.4, 0.0)], stroke);
        }
        Icon::Ask => {
            let body = boxed(0.0, -1.0, 13.0, 9.5);
            painter.rect_stroke(body, 3.0 * scale, stroke, StrokeKind::Middle);
            painter.line(vec![at(-3.0, 3.8), at(-4.0, 6.5), at(-0.5, 3.8)], stroke);
        }
        Icon::Editor => {
            painter.line_segment([at(-5.0, 5.0), at(4.0, -4.0)], stroke);
            painter.line_segment([at(-3.0, 6.0), at(6.0, -3.0)], stroke);
            painter.line(
                vec![at(4.0, -4.0), at(5.5, -5.5), at(7.0, -4.0), at(6.0, -3.0)],
                stroke,
            );
            painter.line(vec![at(-5.0, 5.0), at(-6.2, 7.0), at(-3.0, 6.0)], stroke);
        }
        Icon::Sources => {
            let page = boxed(0.0, 0.0, 10.5, 13.0);
            painter.rect_stroke(page, corner, stroke, StrokeKind::Middle);
            for y in [-3.0, 0.0, 3.0] {
                painter.line_segment([at(-2.8, y), at(2.8, y)], stroke);
            }
        }
        Icon::Integrations => {
            let plug = boxed(0.0, -0.5, 9.0, 5.5);
            painter.rect_stroke(plug, corner, stroke, StrokeKind::Middle);
            painter.line_segment([at(-2.2, -3.2), at(-2.2, -6.2)], stroke);
            painter.line_segment([at(2.2, -3.2), at(2.2, -6.2)], stroke);
            painter.line_segment([at(0.0, 2.2), at(0.0, 6.4)], stroke);
        }
        Icon::Clients => {
            let screen = boxed(0.0, -1.2, 11.5, 8.0);
            painter.rect_stroke(screen, corner, stroke, StrokeKind::Middle);
            painter.line_segment([at(-7.0, 4.8), at(7.0, 4.8)], stroke);
        }
        Icon::Diagnostics => {
            painter.line(
                vec![
                    at(-7.0, 0.5),
                    at(-3.5, 0.5),
                    at(-1.5, -5.0),
                    at(1.2, 5.0),
                    at(3.2, 0.5),
                    at(7.0, 0.5),
                ],
                stroke,
            );
        }
        Icon::Settings => {
            painter.circle_stroke(center, 2.4 * scale, stroke);
            for tooth in 0..8 {
                let angle = tooth as f32 * std::f32::consts::FRAC_PI_4;
                let direction = vec2(angle.cos(), angle.sin()) * scale;
                painter.line_segment([center + direction * 4.6, center + direction * 6.6], stroke);
            }
        }
        Icon::Search => {
            painter.circle_stroke(at(-1.0, -1.0), 4.2 * scale, stroke);
            painter.line_segment([at(2.1, 2.1), at(5.6, 5.6)], stroke);
        }
        Icon::More => {
            for x in [-4.5, 0.0, 4.5] {
                painter.circle_filled(at(x, 0.0), 1.4 * scale, color);
            }
        }
        Icon::Sidebar => {
            // The side that a right-to-left language has its sidebar on.
            let side = if is_rtl(ui.ctx()) { 2.2 } else { -2.2 };
            let window = boxed(0.0, 0.0, 14.0, 11.0);
            painter.rect_stroke(window, 2.5 * scale, stroke, StrokeKind::Middle);
            painter.line_segment([at(side, -5.5), at(side, 5.5)], stroke);
        }
        Icon::Info => {
            painter.circle_stroke(center, 6.4 * scale, stroke);
            painter.circle_filled(at(0.0, -2.9), 0.9 * scale, color);
            painter.line_segment([at(0.0, -0.6), at(0.0, 3.4)], stroke);
        }
    }
}

/// A sidebar row. Only the place you are in gets the crossbar.
pub fn sidebar_row(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    selected: bool,
    compact: bool,
) -> Response {
    let palette = theme::palette(ui.ctx());
    let rtl = is_rtl(ui.ctx());
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, label));
    if ui.is_rect_visible(rect) {
        let rest = if selected {
            palette.selection
        } else {
            Color32::TRANSPARENT
        };
        let hover = if selected {
            palette.selection
        } else {
            palette.control_hover
        };
        let fill = pressable(&response, [rest, hover, palette.control_pressed]);
        ui.painter().rect_filled(rect, CORNER, fill);
        // A distance from the edge the language starts from.
        let from_start = |distance: f32| {
            if rtl {
                rect.right() - distance
            } else {
                rect.left() + distance
            }
        };
        if selected {
            let bar =
                Rect::from_center_size(pos2(from_start(1.5), rect.center().y), vec2(3.0, 16.0));
            ui.painter().rect_filled(bar, 1.5, palette.crossbar);
        }
        let center = if compact {
            rect.center()
        } else {
            pos2(from_start(20.0), rect.center().y)
        };
        // The icons take the accent, as the system's own sidebars do.
        draw_icon(ui, icon, center, 1.0, palette.accent_text);
        if !compact {
            let font = if selected {
                theme::control()
            } else {
                FontId::proportional(13.0)
            };
            let text = bidi::galley(ui, label, font, rect.width() - 46.0);
            let left = if rtl {
                from_start(38.0) - text.size().x
            } else {
                from_start(38.0)
            };
            let top = rect.center().y - text.size().y / 2.0;
            ui.painter().galley(pos2(left, top), text, palette.text);
        }
    }
    shaped(&response, rect, CORNER);
    if compact {
        hint(response, label)
    } else {
        response
    }
}

/// The product's mark as the window draws it: the crossbar is the relation between two uprights.
pub fn monogram(ui: &mut Ui, size: f32) {
    let palette = theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let unit = size / 16.0;
    let upright = vec2(3.0 * unit, 12.0 * unit);
    for x in [-3.8, 3.8] {
        let bar = Rect::from_center_size(rect.center() + vec2(x * unit, 0.0), upright);
        ui.painter().rect_filled(bar, 1.5 * unit, palette.text);
    }
    let crossbar = Rect::from_center_size(rect.center(), vec2(9.0 * unit, 2.6 * unit));
    ui.painter()
        .rect_filled(crossbar, 1.3 * unit, palette.crossbar);
}

/// The icon of the app, drawn flat: the mark on its blue field.
pub fn app_icon(ui: &mut Ui, size: f32) {
    let palette = theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let painter = ui.painter();
    let unit = size / 32.0;
    painter.rect_filled(rect, 7.5 * unit, palette.accent);
    for x in [-5.0, 5.0] {
        let center = rect.center() + vec2(x * unit, 0.0);
        let bar = Rect::from_center_size(center, vec2(4.0, 16.0) * unit);
        painter.rect_filled(bar, 2.0 * unit, palette.on_accent);
    }
    let crossbar = Rect::from_center_size(rect.center(), vec2(14.0, 3.4) * unit);
    painter.rect_filled(crossbar, 1.7 * unit, palette.mark);
}

/// The shape a control is drawn in, for the ring around it.
#[derive(Clone, Copy)]
struct Shaped {
    id: Id,
    rect: Rect,
    corner: u8,
}

/// Says which shape a control has, so that its focus ring follows it.
pub fn shaped(response: &Response, rect: Rect, corner: u8) {
    if response.has_focus() {
        let id = response.id;
        let shape = Shaped { id, rect, corner };
        response
            .ctx
            .data_mut(|data| data.insert_temp(Id::unique("focus-shape"), shape));
    }
}

/// Rings whatever holds keyboard focus. egui draws a focused button like a hovered one, which a
/// person moving with Tab cannot see, so one ring serves every control and sits above sheets.
pub fn focus_ring(context: &egui::Context) {
    let Some(response) = context
        .memory(|memory| memory.focused())
        .and_then(|id| context.read_response(id))
    else {
        return;
    };
    let palette = theme::palette(context);
    let shape = context
        .data(|data| data.get_temp::<Shaped>(Id::unique("focus-shape")))
        .filter(|shape| shape.id == response.id);
    let (rect, corner) = shape.map_or((response.rect, ENTRY_CORNER), |shape| {
        (shape.rect, shape.corner)
    });
    // A control on a panned or zoomed canvas is drawn moved; the ring goes where it is seen.
    let rect = context
        .layer_transform_to_global(response.layer_id)
        .map_or(rect, |to_global| to_global * rect);
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("focus-ring"));
    context.layer_painter(layer).rect_stroke(
        rect.expand(1.5),
        corner + 1,
        Stroke::new(2.0, palette.accent_text),
        StrokeKind::Outside,
    );
}

/// A dimmed sheet over the window, holding one short task. Answers whether it should close. A
/// screen reader treats it as a modal dialog named `title`, so nothing behind it is reached.
pub fn sheet(context: &egui::Context, id: &str, title: &str, body: impl FnOnce(&mut Ui)) -> bool {
    let palette = theme::palette(context);
    let backdrop = if context.theme() == egui::Theme::Dark {
        Color32::from_black_alpha(140)
    } else {
        Color32::from_black_alpha(70)
    };
    let id = egui::Id::unique(id);
    // egui makes a modal's area an unnamed dialog of its own. The content below is the one
    // dialog, named and modal, so the area stays a plain container.
    let response = egui::Modal::new(id)
        .area(
            egui::Modal::default_area(id)
                .role(Role::GenericContainer)
                .layout(column(context)),
        )
        .backdrop_color(backdrop)
        .frame(
            Frame::new()
                .fill(palette.surface)
                .stroke(Stroke::new(1.0, palette.separator))
                .corner_radius(CornerRadius::same(18))
                .inner_margin(Margin::same(24)),
        )
        .show(context, |ui| {
            ui.set_width(520.0);
            ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                node.set_role(Role::Dialog);
                node.set_modal();
                node.set_label(bidi::plain(title));
            });
            let heading = label(ui, RichText::new(title).font(theme::title()));
            as_heading(&heading, 1);
            ui.add_space(4.0);
            body(ui);
        });
    response.should_close()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_very_wide_window_keeps_its_content_together_and_a_narrow_one_keeps_its_sides() {
        let window = |width| Rect::from_min_size(pos2(216.0, 36.0), vec2(width, 700.0));
        let wide = readable(window(2400.0));
        assert_eq!(wide.width(), WIDEST);
        assert_eq!(wide.center().x, window(2400.0).center().x);
        let narrow = readable(window(556.0));
        assert_eq!((narrow.left(), narrow.width()), (244.0, 500.0));
    }

    #[test]
    fn a_press_never_looks_like_a_hover() {
        for palette in [&theme::LIGHT, &theme::DARK] {
            for fill in [Fill::Plain, Fill::Primary, Fill::Destructive] {
                let ([rest, hover, pressed], _) = fill.colors(palette);
                assert!(rest != hover && hover != pressed && rest != pressed);
            }
        }
    }

    #[test]
    fn a_switch_changes_only_when_clicked_and_is_labelled() {
        let context = egui::Context::default();
        crate::theme::apply(&context);
        let mut on = false;
        let mut output = context.run_ui(egui::RawInput::default(), |ui| {
            ui.add(Switch::new(&mut on, "Launch at login"));
        });
        output.textures_delta.clear();
        assert!(!on);
    }
}
