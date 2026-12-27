//! The About window: what Huda is, the version that runs and the notes of exactly that release. The
//! notes were bundled by `build.rs`, so opening it reads no file and asks no service.
use crate::i18n::{self, messages as m};
use crate::release_notes::{Block, Kind, Release, Span};
use crate::{bidi, describe_window, theme, widgets};
use eframe::egui::{
    self, Align, Color32, ColorImage, EventFilter, Frame, Id, Key, Layout, Margin, Modifiers, Rect,
    RichText, ScrollArea, Sense, Stroke, TextFormat, TextStyle, TextureFilter, TextureHandle,
    TextureOptions, Ui, UiBuilder, Vec2, ViewportBuilder, ViewportCommand, ViewportId,
    accesskit::{self, Role},
    pos2,
    text::LayoutJob,
    vec2,
};

/// The notes that `build.rs` took out of CHANGELOG.md, as JSON.
const BUNDLED: &str = include_str!(concat!(env!("OUT_DIR"), "/release-notes.json"));

/// The outer height of the notes, with their padding and edge. Only a screen that is too low for
/// the whole window makes them lower.
const NOTES: f32 = 450.0;
const LOWEST_NOTES: f32 = 60.0;
const WIDTH: f32 = 500.0;
const SIDE: f32 = 20.0;
const GAP: f32 = 12.0;
/// What a screen keeps for itself: the title bar of the window, the menu bar and the task bar. No
/// toolkit call names the exact work area.
const SCREEN_BARS: f32 = 100.0;
/// How far a list's entry stands in for each list it is in.
const INDENT: f32 = 18.0;
/// One press of an arrow key, and what stays in sight when a page is turned.
const STEP: f32 = 40.0;

/// The notes in a payload if they are of the version that runs. A payload that cannot be read, or
/// that belongs to another version, is as good as none.
pub fn notes_of(payload: &str, running: &str) -> Option<Release> {
    serde_json::from_str::<Option<Release>>(payload)
        .ok()
        .flatten()
        .filter(|release| release.version == running && !release.blocks.is_empty())
}

pub fn viewport() -> ViewportId {
    ViewportId::from_hash_of("about")
}

/// Holds the one About window while it is open.
#[derive(Default)]
pub struct About {
    window: Option<Window>,
    /// Counts the times it was opened, so that each starts at the top of the notes.
    opened: u64,
}

impl About {
    /// Opens the window, or brings the open one to the front as it is.
    pub fn open(&mut self, context: &egui::Context) {
        self.open_with(context, notes_of(BUNDLED, huda::VERSION));
    }

    pub fn open_with(&mut self, context: &egui::Context, notes: Option<Release>) {
        if self.window.is_some() {
            context.send_viewport_cmd_to(viewport(), ViewportCommand::Minimized(false));
            context.send_viewport_cmd_to(viewport(), ViewportCommand::Focus);
            return;
        }
        self.opened += 1;
        self.window = Some(Window::new(context, self.opened, notes));
        // The main window may be hidden, and only its next frame can open another one.
        context.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::RequestPaintWhileHidden);
    }

    /// Call in every frame of the main window.
    pub fn show(&mut self, context: &egui::Context) {
        let Some(window) = &mut self.window else {
            return;
        };
        let builder = ViewportBuilder::default()
            .with_app_id(huda::APP_ID)
            .with_title(bidi::plain(i18n::of(context).get(&m::MENU_ABOUT)))
            .with_inner_size([WIDTH, NOTES + 240.0])
            .with_resizable(false)
            .with_maximize_button(false);
        let close =
            context.show_viewport_immediate(viewport(), builder, |ui, _| window.contents(ui));
        if close {
            self.window = None;
            context.request_repaint();
        }
    }
}

struct Window {
    icon: TextureHandle,
    notes: Option<Release>,
    /// The panel of the notes, which holds the keyboard focus.
    panel: Id,
    fresh: bool,
    /// Where the notes are scrolled to, how far they go and how much of them is in sight.
    offset: f32,
    range: f32,
    page: f32,
    /// The size last asked of the system and the scale it was asked at.
    asked: Option<(Vec2, f32)>,
}

impl Window {
    fn new(context: &egui::Context, opened: u64, notes: Option<Release>) -> Self {
        let icon =
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/huda-256.png"))
                .map_or_else(
                    |_| ColorImage::filled([1, 1], Color32::TRANSPARENT),
                    |icon| {
                        let size = [icon.width as usize, icon.height as usize];
                        ColorImage::from_rgba_unmultiplied(size, &icon.rgba)
                    },
                );
        let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
        Self {
            icon: context.load_texture("huda-icon", icon, options),
            notes,
            panel: Id::unique(("about-notes", opened)),
            fresh: true,
            offset: 0.0,
            range: 0.0,
            page: 0.0,
            asked: None,
        }
    }

    /// Draws the window and answers whether it should close.
    fn contents(&mut self, ui: &mut Ui) -> bool {
        let context = ui.ctx().clone();
        let t = i18n::of(&context);
        describe_window(&context, t.language());
        let palette = theme::palette(&context);
        let mut close = ui.input_mut(|input| {
            input.viewport().close_requested() || input.consume_key(Modifiers::NONE, Key::Escape)
        });
        let window = ui.max_rect();
        ui.painter().rect_filled(window, 0.0, palette.window);
        let inside = window.shrink(SIDE);
        let builder = UiBuilder::new()
            .max_rect(inside)
            .layout(widgets::column(&context));
        ui.scope_builder(builder, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            self.product(ui);
            ui.add_space(GAP);
            let edge = Stroke::new(1.0, palette.separator);
            let line = ui.cursor().top();
            ui.painter().hline(inside.x_range(), line, edge);
            ui.add_space(GAP);
            widgets::section_title(ui, t.get(&m::ABOUT_NOTES));
            ui.add_space(8.0);
            let above = ui.cursor().top() - window.top();
            let below = GAP + theme::CONTROL + SIDE;
            self.fit(&context, above + NOTES + below);
            let height = (window.height() - above - below).clamp(LOWEST_NOTES, NOTES);
            self.panel(ui, vec2(inside.width(), height));
            ui.add_space(GAP);
            ui.with_layout(widgets::from_end(&context), |ui| {
                close |= widgets::button(ui, t.get(&m::ABOUT_CLOSE)).clicked();
            });
        });
        widgets::focus_ring(&context);
        self.fresh = false;
        close
    }

    /// The icon, the name, the version once and whose work it is.
    fn product(&self, ui: &mut Ui) {
        let t = i18n::of(ui.ctx());
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter()
                .image(self.icon.id(), rect, whole, Color32::WHITE);
            ui.with_layout(widgets::column(ui.ctx()), |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                let name = widgets::label(ui, RichText::new(huda::APP_NAME).font(theme::title()));
                widgets::as_heading(&name, 1);
                let version = [("version", huda::VERSION)];
                widgets::label(ui, t.with(&m::ABOUT_VERSION, &version));
                if let Some(date) = self.notes.as_ref().and_then(|notes| notes.date.as_deref()) {
                    widgets::row_detail(ui, &t.with(&m::ABOUT_RELEASED, &[("date", date)]));
                }
                widgets::row_detail(ui, t.known(huda::DESCRIPTION));
                let license = [("copyright", huda::COPYRIGHT)];
                widgets::row_detail(ui, &t.with(&m::ABOUT_LICENSE, &license));
            });
        });
    }

    /// Asks for the height that holds everything with the notes at their full height, or for as
    /// much of it as the screen has. How long the notes are never matters.
    fn fit(&mut self, context: &egui::Context, whole: f32) {
        let screen = context.input(|input| input.viewport().monitor_size);
        let most = screen.map_or(Vec2::INFINITY, |screen| screen - vec2(0.0, SCREEN_BARS));
        let size = vec2(WIDTH, whole.ceil()).min(most);
        let asked = Some((size, context.pixels_per_point()));
        if self.asked != asked {
            self.asked = asked;
            context.send_viewport_cmd(ViewportCommand::InnerSize(size));
        }
    }

    /// The notes in a surface of exactly this size, which alone scrolls.
    fn panel(&mut self, ui: &mut Ui, size: Vec2) {
        let context = ui.ctx().clone();
        let t = i18n::of(&context);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        if self.fresh {
            context.memory_mut(|memory| memory.request_focus(self.panel));
        }
        let mut area = ScrollArea::vertical()
            .auto_shrink([false, false])
            .content_margin(Margin::symmetric(14, 12));
        if let Some(offset) = self.turned(&context) {
            area = area.vertical_scroll_offset(offset);
        }
        // The changelog is English, whatever the interface speaks.
        let layout = match &self.notes {
            Some(_) => Layout::top_down(Align::Min),
            None => widgets::column(&context),
        };
        let builder = UiBuilder::new()
            .scope_id(self.panel)
            .max_rect(rect)
            .layout(layout)
            .sense(Sense::focusable_noninteractive());
        let mut panel = ui.new_child(builder);
        let card = widgets::card(theme::palette(&context));
        let shown = card.show(&mut panel, |ui| {
            area.show(ui, |ui| match &self.notes {
                Some(notes) => {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (index, block) in notes.blocks.iter().enumerate() {
                        block_ui(ui, block, index == 0);
                    }
                }
                None => widgets::row_detail(ui, t.get(&m::ABOUT_NO_NOTES)),
            })
        });
        context.accesskit_node_builder(self.panel, |node| {
            node.set_role(Role::Region);
            // egui names no place for a region that can have the focus.
            let (min, max) = (rect.min.to_vec2(), rect.max.to_vec2());
            node.set_bounds(accesskit::Rect {
                x0: min.x.into(),
                y0: min.y.into(),
                x1: max.x.into(),
                y1: max.y.into(),
            });
            node.set_label(bidi::plain(t.get(&m::ABOUT_NOTES)));
            if self.notes.is_some() {
                node.set_language("en");
            }
        });
        widgets::shaped(&panel.response(), rect, theme::SECTION_CORNER);
        let shown = shown.inner;
        self.offset = shown.state.clamped_offset().y;
        self.page = shown.inner_rect.height();
        self.range = (shown.content_size.y - self.page).max(0.0);
    }

    /// Where the keyboard scrolls the notes to while they have the focus. Tab leaves them.
    fn turned(&self, context: &egui::Context) -> Option<f32> {
        if !context.memory(|memory| memory.has_focus(self.panel)) {
            return None;
        }
        let filter = EventFilter {
            vertical_arrows: true,
            ..Default::default()
        };
        context.memory_mut(|memory| memory.set_focus_lock_filter(self.panel, filter));
        let page = (self.page - STEP).max(STEP);
        let offset = context.input_mut(|input| {
            let mut pressed = |key| input.count_and_consume_key(Modifiers::NONE, key) as f32;
            let rows = pressed(Key::ArrowDown) - pressed(Key::ArrowUp);
            let pages = pressed(Key::PageDown) - pressed(Key::PageUp);
            if pressed(Key::Home) > 0.0 {
                0.0
            } else if pressed(Key::End) > 0.0 {
                self.range
            } else {
                (self.offset + rows * STEP + pages * page).clamp(0.0, self.range)
            }
        });
        (offset != self.offset).then_some(offset)
    }
}

/// One block of the notes. Its text wraps wherever it must, also inside a long address.
fn block_ui(ui: &mut Ui, block: &Block, first: bool) {
    let palette = theme::palette(ui.ctx());
    ui.add_space(match block.kind {
        _ if first => 0.0,
        Kind::Heading(_) => 16.0,
        _ if block.depth > 0 => 6.0,
        _ => 10.0,
    });
    let mut rect = ui.available_rect_before_wrap();
    rect.min.x += (INDENT * block.depth as f32).min(rect.width() / 2.0);
    if let Some(marker) = &block.marker {
        let mut job = LayoutJob::default();
        let format = format(ui, Kind::Text, &Span::default());
        job.append(marker, 0.0, format);
        let marker = ui.fonts_mut(|fonts| fonts.layout_job(job));
        let start = rect.min - vec2(marker.size().x + 6.0, 0.0);
        ui.painter().galley(start, marker, palette.text);
    }
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        let words = |ui: &mut Ui| {
            let mut job = LayoutJob::default();
            for span in &block.spans {
                job.append(&span.text, 0.0, format(ui, block.kind, span));
            }
            widgets::label(ui, job)
        };
        match block.kind {
            Kind::Heading(level) => widgets::as_heading(&words(ui), level),
            Kind::Text => {
                let text = words(ui);
                // A bullet says nothing, but a number does.
                if let Some(marker) = block.marker.as_ref().filter(|marker| *marker != "•") {
                    let words: String = block.spans.iter().map(|span| &*span.text).collect();
                    widgets::labelled(&text, &format!("{marker} {words}"));
                }
            }
            Kind::Code => {
                let frame = Frame::new()
                    .fill(palette.control)
                    .corner_radius(theme::CORNER)
                    .inner_margin(Margin::symmetric(10, 8));
                frame.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    words(ui);
                });
            }
            Kind::Rule => {
                let edge = Stroke::new(1.0, palette.separator);
                ui.painter().hline(rect.x_range(), rect.top(), edge);
                ui.add_space(1.0);
            }
        }
    });
}

fn format(ui: &Ui, kind: Kind, span: &Span) -> TextFormat {
    let palette = theme::palette(ui.ctx());
    let code = span.code || kind == Kind::Code;
    let font_id = match kind {
        _ if code => TextStyle::Monospace.resolve(ui.style()),
        Kind::Heading(..=3) => theme::headline(),
        Kind::Heading(_) => theme::control(),
        _ if span.strong => theme::headline(),
        _ => TextStyle::Body.resolve(ui.style()),
    };
    TextFormat {
        font_id,
        color: palette.text,
        italics: span.emphasis,
        line_height: Some(18.0),
        background: if span.code && kind != Kind::Code {
            palette.control
        } else {
            Color32::TRANSPARENT
        },
        ..Default::default()
    }
}
