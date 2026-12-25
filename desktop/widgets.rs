//! The controls Huda repeats: a grouped section of rows, status that never relies on color alone,
//! buttons with one meaning each, and a small vector icon set that shares one stroke.
use crate::theme::{self, CORNER, Palette, SECTION_CORNER};
use crate::{bidi, i18n};
use eframe::egui::{
    self, Align, Atom, Button, Color32, CornerRadius, Frame, IntoAtoms, Layout, Margin, Pos2, Rect,
    RectAlign, Response, RichText, Sense, Shape, Stroke, Ui, Vec2, Widget, WidgetInfo, WidgetText,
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

/// An ordinary button.
pub fn button(ui: &mut Ui, text: impl Into<WidgetText>) -> Response {
    let text = bidi::line(ui, text);
    ui.add(Button::new(text))
}

pub fn button_enabled(ui: &mut Ui, enabled: bool, text: &str) -> Response {
    let text = bidi::line(ui, text);
    ui.add_enabled(enabled, Button::new(text))
}

/// One of several views or choices.
pub fn choice(ui: &mut Ui, selected: bool, text: impl Into<WidgetText>) -> Response {
    let text = bidi::line(ui, text);
    ui.add(Button::selectable(selected, text))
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
    let color = theme::palette(ui.ctx()).secondary;
    let chevron = Atom::paint(vec2(10.0, 10.0), move |ui, args| {
        let center = args.rect.center();
        ui.painter().line(
            vec![
                center + vec2(-3.5, -1.8),
                center + vec2(0.0, 1.8),
                center + vec2(3.5, -1.8),
            ],
            Stroke::new(1.4, color),
        );
    });
    let text = bidi::line(ui, current);
    let atoms = if rtl {
        (chevron, Atom::grow(), text).into_atoms()
    } else {
        (text, Atom::grow(), chevron).into_atoms()
    };
    let response = ui
        .push_id(id, |ui| {
            ui.add(Button::new(atoms).min_size(vec2(width, ui.spacing().interact_size.y)))
        })
        .inner;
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
                    let entry = choice(ui, current, text.as_str());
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

/// Content that ends short of a scroll area's right edge, where its bar appears over it.
pub fn beside_scrollbar<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    let margin = Margin {
        right: 12,
        ..Margin::ZERO
    };
    Frame::new().inner_margin(margin).show(ui, content).inner
}

/// The title and one line that say what an area is for.
pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    let heading = label(ui, RichText::new(title).heading());
    as_heading(&heading, 1);
    let color = theme::palette(ui.ctx()).secondary;
    label(ui, RichText::new(subtitle).color(color));
    ui.add_space(12.0);
}

/// A titled surface of rows, separated by hairlines, as in the system's grouped forms.
pub fn section<R>(ui: &mut Ui, title: Option<&str>, body: impl FnOnce(&mut Section) -> R) -> R {
    let palette = theme::palette(ui.ctx());
    if let Some(title) = title {
        ui.add_space(6.0);
        let heading = label(
            ui,
            RichText::new(title)
                .font(theme::section_title())
                .color(palette.secondary),
        );
        as_heading(&heading, 2);
        ui.add_space(2.0);
    }
    let inner = Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.separator))
        .corner_radius(CornerRadius::same(SECTION_CORNER))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            body(&mut Section { ui, rows: 0 })
        })
        .inner;
    ui.add_space(8.0);
    inner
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
                rect.x_range().shrink(12.0),
                rect.top(),
                Stroke::new(1.0, palette.separator),
            );
        }
        self.rows += 1;
        Frame::new()
            .inner_margin(Margin::symmetric(12, 8))
            .show(self.ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.0;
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
/// row and read in that order.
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
                    ui.cursor().top() - top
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
    label(
        ui,
        RichText::new(text).font(egui::FontId::new(13.0, theme::medium())),
    );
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
    let color = if tone == Tone::Quiet {
        palette.secondary
    } else {
        tone_color(tone, palette)
    };
    let response = label(ui, RichText::new(text).color(color));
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
fn as_heading(response: &Response, level: usize) {
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_role(Role::Heading);
        node.set_level(level);
    });
}

fn filled_button(ui: &mut Ui, text: &str, fill: Color32, on_fill: Color32) -> Response {
    let text = bidi::line(ui, RichText::new(text).color(on_fill));
    ui.add(
        Button::new(text)
            .fill(fill)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(CORNER)),
    )
}

/// The one action an area is for.
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    let palette = theme::palette(ui.ctx());
    filled_button(ui, text, palette.accent, palette.on_accent)
}

/// An action that takes something away, and is never the default.
pub fn destructive_button(ui: &mut Ui, text: &str) -> Response {
    let palette = theme::palette(ui.ctx());
    filled_button(ui, text, palette.danger_fill, palette.on_danger)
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
        let size = vec2(32.0, 19.0);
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
            let track = if on {
                palette.accent
            } else {
                palette.control_hover
            };
            let radius = rect.height() / 2.0;
            ui.painter().rect(
                rect,
                radius,
                track,
                Stroke::new(1.0, palette.separator),
                egui::StrokeKind::Inside,
            );
            // On is toward the end of the row, which is the left in a right-to-left language.
            let moved = if is_rtl(ui.ctx()) { 1.0 - moved } else { moved };
            let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), moved);
            ui.painter()
                .circle_filled(pos2(x, rect.center().y), radius - 2.0, palette.on_accent);
            if response.has_focus() {
                ui.painter().rect_stroke(
                    rect.expand(2.0),
                    radius + 2.0,
                    Stroke::new(1.5, palette.accent_text),
                    egui::StrokeKind::Outside,
                );
            }
        }
        response
    }
}

/// One icon of the sidebar. They are drawn, not bitmaps, so they stay sharp and share one stroke.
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
}

fn draw_icon(ui: &Ui, icon: Icon, rect: Rect, color: Color32) {
    let painter = ui.painter();
    let stroke = Stroke::new(1.4, color);
    let center = rect.center();
    let at = |x: f32, y: f32| -> Pos2 { center + vec2(x, y) };
    let corner = CornerRadius::same(2);
    match icon {
        Icon::Relation => {
            painter.circle_stroke(at(-5.0, 0.0), 2.6, stroke);
            painter.circle_stroke(at(5.0, 0.0), 2.6, stroke);
            painter.line_segment([at(-2.4, 0.0), at(2.4, 0.0)], stroke);
        }
        Icon::Ask => {
            let body = Rect::from_center_size(at(0.0, -1.0), vec2(13.0, 9.5));
            painter.rect_stroke(body, 3.0, stroke, egui::StrokeKind::Middle);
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
            let page = Rect::from_center_size(center, vec2(10.5, 13.0));
            painter.rect_stroke(page, corner, stroke, egui::StrokeKind::Middle);
            for y in [-3.0, 0.0, 3.0] {
                painter.line_segment([at(-2.8, y), at(2.8, y)], stroke);
            }
        }
        Icon::Integrations => {
            let plug = Rect::from_center_size(at(0.0, -0.5), vec2(9.0, 5.5));
            painter.rect_stroke(plug, corner, stroke, egui::StrokeKind::Middle);
            painter.line_segment([at(-2.2, -3.2), at(-2.2, -6.2)], stroke);
            painter.line_segment([at(2.2, -3.2), at(2.2, -6.2)], stroke);
            painter.line_segment([at(0.0, 2.2), at(0.0, 6.4)], stroke);
        }
        Icon::Clients => {
            let screen = Rect::from_center_size(at(0.0, -1.2), vec2(11.5, 8.0));
            painter.rect_stroke(screen, corner, stroke, egui::StrokeKind::Middle);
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
            painter.circle_stroke(center, 2.4, stroke);
            for tooth in 0..8 {
                let angle = tooth as f32 * std::f32::consts::FRAC_PI_4;
                let direction = vec2(angle.cos(), angle.sin());
                painter.line_segment([center + direction * 4.6, center + direction * 6.6], stroke);
            }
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
    let height = 28.0;
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, label));
    if ui.is_rect_visible(rect) {
        let fill = if selected {
            palette.selection
        } else if response.hovered() {
            palette.control_hover
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, CORNER, fill);
        // A distance from the edge the language starts from.
        let from_start = |distance: f32| {
            if rtl {
                rect.right() - distance
            } else {
                rect.left() + distance
            }
        };
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                CORNER,
                Stroke::new(1.5, palette.accent_text),
                egui::StrokeKind::Inside,
            );
        }
        if selected {
            let bar =
                Rect::from_center_size(pos2(from_start(1.5), rect.center().y), vec2(3.0, 14.0));
            ui.painter().rect_filled(bar, 1.5, palette.crossbar);
        }
        let icon_box = if compact {
            Rect::from_center_size(rect.center(), vec2(16.0, 16.0))
        } else {
            Rect::from_center_size(pos2(from_start(20.0), rect.center().y), vec2(16.0, 16.0))
        };
        let color = if selected {
            palette.text
        } else {
            palette.secondary
        };
        draw_icon(ui, icon, icon_box, color);
        if !compact {
            let font = egui::FontId::new(13.0, egui::FontFamily::Proportional);
            let text = bidi::galley(ui, label, font, rect.width() - 42.0);
            let left = if rtl {
                from_start(38.0) - text.size().x
            } else {
                from_start(38.0)
            };
            let top = rect.center().y - text.size().y / 2.0;
            ui.painter().galley(pos2(left, top), text, palette.text);
        }
    }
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
    // A control on a panned or zoomed canvas is drawn moved; the ring goes where it is seen.
    let rect = context
        .layer_transform_to_global(response.layer_id)
        .map_or(response.rect, |to_global| to_global * response.rect);
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("focus-ring"));
    context.layer_painter(layer).rect_stroke(
        rect.expand(1.5),
        CORNER + 1,
        Stroke::new(2.0, palette.accent_text),
        egui::StrokeKind::Outside,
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
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(20)),
        )
        .show(context, |ui| {
            ui.set_width(520.0);
            ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                node.set_role(Role::Dialog);
                node.set_modal();
                node.set_label(bidi::plain(title));
            });
            let heading = label(
                ui,
                RichText::new(title).font(egui::FontId::new(17.0, theme::semibold())),
            );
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
