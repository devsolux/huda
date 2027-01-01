//! The relations of an answer as a graph. Entities, relations and literals are nodes that a person
//! can select, drag and expand, on a canvas that pans and zooms. Every node is a control with a
//! spoken name, so a screen reader reaches the graph as well as the eye does, and the list holds
//! the same relations exactly.
mod layout;
mod model;

use crate::bidi;
use crate::i18n::{self, Language, Locale, messages as m};
use crate::results;
use crate::theme::{self, Palette};
use crate::widgets;
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Galley, Key, LayerId, Pos2, Rect,
    Role, Scene, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, accesskit,
    vec2,
};
use layout::Layout;
use model::{Kind, Model};
use serde_json::Value;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

/// What is selected is shown beside the canvas, like an inspector, when the window is this wide;
/// in a narrower one it goes under the canvas, which then leaves it this much room.
const WIDE: f32 = 760.0;
const INSPECTOR: f32 = 300.0;
const DETAIL_HEIGHT: f32 = 190.0;
const MIN_CANVAS: f32 = 260.0;
/// Room around the graph when it is fitted to the canvas.
const MARGIN: f32 = 36.0;
/// The crossbar inside a relation node.
const BAR: f32 = 16.0;
/// A new graph is mostly arranged before it is first drawn, so it does not swirl into place.
const FIRST_BUDGET: Duration = Duration::from_millis(40);
const FRAME_BUDGET: Duration = Duration::from_millis(6);
/// What steps back when something is selected, and how much a stale relation fades.
const DIM: f32 = 0.3;
const STALE: f32 = 0.6;

/// What the person asked for that the graph cannot do alone.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    /// Add the relations of this entity.
    Expand(String),
    /// Show this relation in the list.
    ShowInList(String),
}

pub struct Graph {
    model: Model,
    layout: Layout,
    selected: Option<String>,
    scene: Rect,
    /// Keep the whole graph in view until the person pans or zooms.
    follow: bool,
    /// The model changed since the layout last saw it.
    changed: bool,
    /// The language the model's names are in.
    language: Language,
}

impl Default for Graph {
    fn default() -> Self {
        Self {
            model: Model::default(),
            layout: Layout::default(),
            selected: None,
            // An empty rect makes the scene fit whatever it is first given.
            scene: Rect::ZERO,
            follow: true,
            changed: false,
            language: Language::English,
        }
    }
}

/// A node's text, measured once a frame. Its color is chosen when it is painted.
struct Look {
    main: Arc<Galley>,
    caption: Option<Arc<Galley>>,
    size: Vec2,
    /// The node starts from its right edge, like the language it is in.
    rtl: bool,
}

impl Look {
    fn measure(ui: &Ui, node: &model::Node) -> Self {
        let t = i18n::of(ui.ctx());
        let rtl = t.is_rtl();
        let set = |text: &str, font: FontId| bidi::galley(ui, text, font, f32::INFINITY);
        match node.kind {
            Kind::Entity => {
                let main = set(&t.content(&node.label), theme::headline());
                let caption = node
                    .caption
                    .as_ref()
                    .map(|caption| set(caption, theme::subheadline()));
                let width = caption
                    .as_ref()
                    .map_or(main.size().x, |c| c.size().x.max(main.size().x));
                let height = main.size().y + caption.as_ref().map_or(0.0, |c| c.size().y);
                Self {
                    main,
                    caption,
                    size: vec2(width + 20.0, height + 12.0),
                    rtl,
                }
            }
            Kind::Relation => {
                let font = FontId::new(12.0, theme::medium());
                let main = set(&node.label, font);
                Self {
                    size: vec2(
                        BAR + 8.0 + main.size().x + 22.0,
                        main.size().y.max(12.0) + 12.0,
                    ),
                    main,
                    caption: None,
                    rtl,
                }
            }
            Kind::Literal => {
                let main = set(&t.content(&node.label), theme::subheadline());
                Self {
                    size: main.size() + vec2(16.0, 8.0),
                    main,
                    caption: None,
                    rtl,
                }
            }
        }
    }
}

/// Where the line between two boxes leaves the first one.
fn edge(centre: Pos2, half: Vec2, toward: Pos2) -> Pos2 {
    let d = toward - centre;
    if d.x.abs() < f32::EPSILON && d.y.abs() < f32::EPSILON {
        return centre;
    }
    let scale = (half.x / d.x.abs().max(f32::EPSILON)).min(half.y / d.y.abs().max(f32::EPSILON));
    centre + d * scale.min(1.0)
}

impl Graph {
    /// A new answer: a new graph, arranged from nothing.
    pub fn show(&mut self, value: &Value) {
        *self = Self {
            model: Model::of(value, &Locale::default()).unwrap_or_default(),
            follow: true,
            changed: true,
            ..Self::default()
        };
    }

    /// The same graph grown by an expansion: what was there keeps its place and selection.
    pub fn update(&mut self, value: &Value) {
        self.rename(value, &Locale::default());
        if let Some(key) = &self.selected
            && self.model.find(key).is_none()
        {
            self.selected = None;
        }
    }

    /// Names everything in another language. Places and the selection follow the keys, which no
    /// language changes.
    fn rename(&mut self, value: &Value, t: &Locale) {
        self.model = Model::of(value, t).unwrap_or_default();
        self.language = t.language();
        self.changed = true;
    }

    /// The relation selected in the graph, so the list can mark it.
    pub fn selected_relation(&self) -> Option<&str> {
        let key = self.selected.as_deref()?;
        let node = &self.model.nodes[self.model.find(key)?];
        (node.kind == Kind::Relation).then_some(key)
    }

    #[cfg(test)]
    pub fn select(&mut self, key: &str) {
        self.selected = Some(key.to_owned());
    }

    #[cfg(test)]
    pub fn selection(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    #[cfg(test)]
    pub fn is_pinned(&self, key: &str) -> bool {
        self.model
            .find(key)
            .is_some_and(|node| self.layout.is_pinned(node))
    }

    /// How much is in the graph, and how much of the answer is not.
    pub fn summary(&self, t: &Locale) -> String {
        let mut summary = vec![
            t.count(&m::ENTITIES, self.model.entities(), &[]),
            t.count(&m::RELATIONS, self.model.relations(), &[]),
        ];
        let hidden = self.model.hidden_relations + self.model.hidden_entities;
        if hidden > 0 {
            summary.push(t.count(&m::GRAPH_HIDDEN, hidden, &[]));
        }
        summary.join(" · ")
    }

    /// Draws the graph of `value`, the answer it was last given, in the height there is.
    pub fn ui(&mut self, ui: &mut Ui, value: &Value, room: f32) -> Option<Action> {
        let mut action = None;
        let t = i18n::of(ui.ctx());
        if self.language != t.language() {
            self.rename(value, &t);
        }
        let looks: Vec<Look> = self
            .model
            .nodes
            .iter()
            .map(|node| Look::measure(ui, node))
            .collect();
        let half: Vec<Vec2> = looks.iter().map(|look| look.size / 2.0).collect();
        if self.changed {
            let keys: Vec<String> = self.model.nodes.iter().map(|n| n.key.clone()).collect();
            let links: Vec<(usize, usize)> = self
                .model
                .links
                .iter()
                .map(|link| (link.relation, link.party))
                .collect();
            self.layout.sync(&keys, &half, &links);
            self.layout.settle(FIRST_BUDGET);
            self.changed = false;
        } else {
            self.layout.resize(&half);
        }
        if !self.layout.settled() {
            self.layout.settle(FRAME_BUDGET);
            ui.ctx().request_repaint();
        }
        if self.selected.is_some() && ui.input(|input| input.key_pressed(Key::Escape)) {
            self.selected = None;
        }
        if ui.available_width() >= WIDE {
            let height = room.max(MIN_CANVAS);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let width = ui.available_width() - INSPECTOR - 12.0;
                self.canvas_ui(ui, vec2(width, height), &looks, &mut action);
                ui.add_space(12.0);
                let column = widgets::column(ui.ctx());
                ui.allocate_ui_with_layout(vec2(INSPECTOR, height), column, |ui| {
                    ui.set_width(INSPECTOR);
                    self.detail_ui(ui, &mut action);
                });
            });
        } else {
            let height = (room - DETAIL_HEIGHT).max(MIN_CANVAS);
            self.canvas_ui(ui, vec2(ui.available_width(), height), &looks, &mut action);
            ui.add_space(8.0);
            self.detail_ui(ui, &mut action);
        }
        action
    }

    /// The commands of the canvas, in its corner, where they take no room from it.
    fn commands_ui(&mut self, ui: &mut Ui, canvas: Rect) {
        let corner =
            Rect::from_min_size(canvas.min, vec2(canvas.width(), 28.0 + 20.0)).shrink(10.0);
        // The canvas is a layer above the page, and its background takes every click. The commands
        // need a layer as well, which comes after the canvas because it is made after it.
        let layer = LayerId::new(ui.layer_id().order, ui.scope_id().with("graph_commands"));
        ui.ctx().set_sublayer(ui.layer_id(), layer);
        let builder = UiBuilder::new()
            .layer_id(layer)
            .max_rect(corner)
            .layout(widgets::from_end(ui.ctx()));
        let mut ui = ui.new_child(builder);
        ui.spacing_mut().item_spacing.x = 8.0;
        let t = i18n::of(ui.ctx());
        if widgets::button(&mut ui, t.get(&m::GRAPH_REARRANGE)).clicked() {
            self.layout.rearrange();
            self.follow = true;
        }
        if widgets::button(&mut ui, t.get(&m::GRAPH_FIT)).clicked() {
            self.follow = true;
        }
    }

    fn canvas_ui(&mut self, ui: &mut Ui, size: Vec2, looks: &[Look], action: &mut Option<Action>) {
        let palette = theme::palette(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter().rect(
            rect,
            CornerRadius::same(theme::SECTION_CORNER),
            palette.window,
            Stroke::new(1.0, palette.separator),
            StrokeKind::Inside,
        );
        if self.follow {
            // The whole graph, but never larger than life: a small graph is not blown up.
            let bounds = self.layout.bounds().expand(MARGIN);
            let fit = (bounds.width() / rect.width()).max(bounds.height() / rect.height());
            self.scene = if fit < 1.0 {
                Rect::from_center_size(bounds.center(), rect.size())
            } else {
                bounds
            };
        }
        let mut canvas = ui.new_child(UiBuilder::new().max_rect(rect.shrink(1.0)));
        let selected = self
            .selected
            .as_deref()
            .and_then(|key| self.model.find(key));
        let mut scene_rect = self.scene;
        let response = Scene::new()
            .zoom_range(0.25..=2.0)
            .show(&mut canvas, &mut scene_rect, |ui| {
                draw(
                    ui,
                    &self.model,
                    &mut self.layout,
                    looks,
                    selected,
                    &mut self.selected,
                    action,
                )
            })
            .response;
        self.scene = scene_rect;
        if response.changed() {
            self.follow = false;
        }
        if response.clicked() {
            self.selected = None;
        }
        if ui.rect_contains_pointer(rect) {
            // The canvas took the scrolling; the page around it stays where it is.
            ui.input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
        }
        self.commands_ui(ui, rect);
    }

    fn detail_ui(&self, ui: &mut Ui, action: &mut Option<Action>) {
        let t = i18n::of(ui.ctx());
        let Some(node) = self
            .selected
            .as_deref()
            .and_then(|key| self.model.find(key))
            .map(|at| (at, &self.model.nodes[at]))
        else {
            widgets::section(ui, None, |section| {
                section.row(|ui| {
                    widgets::row_title(ui, t.get(&m::GRAPH_NOTHING));
                    widgets::row_detail(ui, t.get(&m::GRAPH_NOTHING_DETAIL));
                });
            });
            return;
        };
        let (at, node) = node;
        let row = node.row.map(|row| &self.model.rows[row]);
        match (node.kind, row) {
            (Kind::Relation, Some(row)) => {
                widgets::section(ui, Some(t.get(&m::GRAPH_RELATION)), |section| {
                    section.row(|ui| results::relation_ui(ui, row));
                    section.row(|ui| {
                        if widgets::button(ui, t.get(&m::GRAPH_SHOW_IN_LIST)).clicked() {
                            *action = Some(Action::ShowInList(row.id.clone()));
                        }
                    });
                });
            }
            (Kind::Literal, Some(row)) => {
                widgets::section(ui, Some(t.get(&m::GRAPH_VALUE)), |section| {
                    section.row(|ui| {
                        widgets::row_title(ui, &t.content(&node.full));
                        let relation = [("relation", row.title(&t))];
                        widgets::row_detail(ui, &t.with(&m::GRAPH_VALUE_OF, &relation));
                    });
                });
            }
            _ => {
                widgets::section(ui, Some(t.get(&m::GRAPH_ENTITY)), |section| {
                    section.row(|ui| {
                        widgets::row_with_trailing(
                            ui,
                            |ui| {
                                widgets::row_title(ui, &t.content(&node.full));
                                let degree = self.model.degree(at);
                                let mut detail: Vec<String> =
                                    node.caption.iter().cloned().collect();
                                detail.push(t.count(&m::GRAPH_DEGREE, degree, &[]));
                                widgets::row_detail(ui, &detail.join(" · "));
                            },
                            |ui| {
                                if widgets::primary_button(ui, t.get(&m::GRAPH_EXPAND)).clicked() {
                                    *action = Some(Action::Expand(node.key.clone()));
                                }
                            },
                        );
                    });
                });
            }
        }
    }
}

/// The canvas contents, in scene coordinates.
fn draw(
    ui: &mut Ui,
    model: &Model,
    layout: &mut Layout,
    looks: &[Look],
    selected: Option<usize>,
    selection: &mut Option<String>,
    action: &mut Option<Action>,
) {
    let palette = theme::palette(ui.ctx());
    let to_global = ui.ctx().layer_transform_to_global(ui.layer_id());
    // Every node is a control first, so lines can be drawn under the nodes yet know what is
    // hovered, and a screen reader meets the nodes in the order of the model.
    let mut hovered = None;
    for (i, node) in model.nodes.iter().enumerate() {
        let rect = Rect::from_center_size(layout.position(i), looks[i].size);
        let id = ui.scope_id().with(("graph-node", &node.key));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let is_selected = selected == Some(i);
        response
            .widget_info(|| WidgetInfo::selected(Role::Button, true, is_selected, &node.spoken));
        // AccessKit takes the scene's own coordinates; VoiceOver needs the box on screen.
        if let Some(to_global) = to_global {
            let shown = to_global * rect;
            ui.ctx().accesskit_node_builder(id, |builder| {
                builder.set_bounds(accesskit::Rect {
                    x0: shown.min.x.into(),
                    y0: shown.min.y.into(),
                    x1: shown.max.x.into(),
                    y1: shown.max.y.into(),
                });
            });
        }
        if response.clicked() || response.drag_started() {
            *selection = Some(node.key.clone());
        }
        if response.double_clicked() && node.kind == Kind::Entity {
            *action = Some(Action::Expand(node.key.clone()));
        }
        // A press already counts as a drag; only a move pins a node, so a click never does.
        let moved = response.drag_delta();
        if response.dragged() && moved != Vec2::ZERO {
            layout.drag(i, moved);
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            ui.ctx().request_repaint();
        } else if response.hovered() {
            hovered = Some(i);
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
    }
    let near = selected.map(|node| model.context(node));
    let dimmed = |node: usize| near.as_ref().is_some_and(|near| !near.contains(&node));
    // The lines whose roles are named: those of what is hovered, or else of what is selected.
    let focus = hovered.or(selected);
    let named: BTreeSet<usize> = model
        .links
        .iter()
        .enumerate()
        .filter(|(_, link)| focus.is_some_and(|f| link.relation == f || link.party == f))
        .map(|(at, _)| at)
        .collect();
    let painter = ui.painter();
    for (at, link) in model.links.iter().enumerate() {
        let (a, b) = (link.relation, link.party);
        let row = model.nodes[a].row.map(|row| &model.rows[row]);
        let negated = row.is_some_and(|row| row.negated);
        let start = edge(layout.position(a), looks[a].size / 2.0, layout.position(b));
        let end = edge(layout.position(b), looks[b].size / 2.0, layout.position(a));
        let mut color = if named.contains(&at) || (near.is_some() && !dimmed(a) && !dimmed(b)) {
            palette.crossbar
        } else {
            palette.tertiary
        };
        if dimmed(a) || dimmed(b) {
            color = color.gamma_multiply(DIM);
        }
        let stroke = Stroke::new(if named.contains(&at) { 1.8 } else { 1.2 }, color);
        if negated {
            // A negation is broken wherever it is drawn: its crossbar and its lines.
            painter.extend(Shape::dashed_line(&[start, end], stroke, 6.0, 4.0));
        } else {
            painter.line_segment([start, end], stroke);
        }
    }
    for (i, node) in model.nodes.iter().enumerate() {
        let rect = Rect::from_center_size(layout.position(i), looks[i].size);
        let row = node.row.map(|row| &model.rows[row]);
        let state = State {
            selected: selected == Some(i),
            hovered: hovered == Some(i),
            fade: if dimmed(i) {
                DIM
            } else if node.kind == Kind::Relation && row.is_some_and(|row| row.stale) {
                STALE
            } else {
                1.0
            },
        };
        paint(painter, palette, node, row, &looks[i], rect, state);
    }
    // Role names go over the nodes, in the part of the line that shows between them.
    let mut taken: Vec<Rect> = (0..model.nodes.len())
        .map(|node| Rect::from_center_size(layout.position(node), looks[node].size))
        .collect();
    for &at in &named {
        let link = &model.links[at];
        let (a, b) = (link.relation, link.party);
        let start = edge(layout.position(a), looks[a].size / 2.0, layout.position(b));
        let end = edge(layout.position(b), looks[b].size / 2.0, layout.position(a));
        let font = FontId::new(10.5, FontFamily::Proportional);
        let text = bidi::galley(ui, &link.role, font, f32::INFINITY);
        // A name that would cover a node is left to the inspector and the spoken name.
        if (end - start).length() < text.size().x + 12.0 {
            continue;
        }
        let Some(back) = free_place(start, end, text.size() + vec2(8.0, 2.0), &taken) else {
            continue;
        };
        taken.push(back);
        painter.rect(
            back,
            CornerRadius::same(4),
            palette.window,
            Stroke::new(1.0, palette.separator),
            StrokeKind::Inside,
        );
        painter.galley(back.min + vec2(4.0, 1.0), text, palette.secondary);
    }
}

/// Where a name fits on a line without covering anything: in the middle, or else near it.
fn free_place(start: Pos2, end: Pos2, size: Vec2, taken: &[Rect]) -> Option<Rect> {
    [0.5, 0.4, 0.6, 0.3, 0.7]
        .map(|along| Rect::from_center_size(start.lerp(end, along), size))
        .into_iter()
        .find(|place| !taken.iter().any(|other| other.intersects(*place)))
}

#[derive(Clone, Copy)]
struct State {
    selected: bool,
    hovered: bool,
    fade: f32,
}

fn paint(
    painter: &egui::Painter,
    palette: &Palette,
    node: &model::Node,
    row: Option<&results::RelationRow>,
    look: &Look,
    rect: Rect,
    state: State,
) {
    let fade = |color: Color32| color.gamma_multiply(state.fade);
    let ring = |default: Stroke| {
        if state.selected {
            Stroke::new(2.0, fade(palette.accent_text))
        } else if state.hovered {
            Stroke::new(default.width + 0.5, default.color)
        } else {
            default
        }
    };
    match node.kind {
        Kind::Entity => {
            let fill = if state.selected {
                palette.selection
            } else {
                palette.surface
            };
            painter.rect(
                rect,
                CornerRadius::same(theme::CORNER),
                fade(fill),
                ring(Stroke::new(1.0, fade(palette.separator))),
                StrokeKind::Outside,
            );
            let start = |galley: &Galley| {
                if look.rtl {
                    rect.right() - 10.0 - galley.size().x
                } else {
                    rect.left() + 10.0
                }
            };
            let top = rect.top() + 6.0;
            let at = Pos2::new(start(&look.main), top);
            painter.galley(at, look.main.clone(), fade(palette.text));
            if let Some(caption) = &look.caption {
                let at = Pos2::new(start(caption), top + look.main.size().y);
                painter.galley(at, caption.clone(), fade(palette.secondary));
            }
        }
        Kind::Relation => {
            let negated = row.is_some_and(|row| row.negated);
            let hollow = row.is_some_and(|row| row.modality.is_some());
            let proposed = row.is_some_and(|row| row.tone == widgets::Tone::Attention);
            let edge = if proposed {
                palette.warning
            } else {
                palette.crossbar
            };
            let stroke = ring(Stroke::new(1.25, fade(edge)));
            if hollow {
                // Planned or otherwise not plainly asserted: an outline that is not closed.
                let corner = CornerRadius::same(theme::CORNER);
                painter.rect_filled(rect, corner, fade(palette.window));
                let points = [
                    rect.left_top(),
                    rect.right_top(),
                    rect.right_bottom(),
                    rect.left_bottom(),
                    rect.left_top(),
                ];
                painter.extend(Shape::dashed_line(&points, stroke, 4.0, 3.0));
            } else {
                let pill = CornerRadius::same((rect.height() / 2.0).round().min(255.0) as u8);
                painter.rect(
                    rect,
                    pill,
                    fade(palette.surface),
                    stroke,
                    StrokeKind::Outside,
                );
            }
            let y = rect.center().y;
            let (left, text) = if look.rtl {
                (rect.right() - 11.0 - BAR, rect.left() + 11.0)
            } else {
                (rect.left() + 11.0, rect.left() + 11.0 + BAR + 8.0)
            };
            let bar = Stroke::new(3.0, fade(palette.crossbar));
            if negated {
                painter.hline(left..=(left + BAR / 2.0 - 2.5), y, bar);
                painter.hline((left + BAR / 2.0 + 2.5)..=(left + BAR), y, bar);
            } else {
                painter.hline(left..=(left + BAR), y, bar);
            }
            let text = Pos2::new(text, y - look.main.size().y / 2.0);
            painter.galley(text, look.main.clone(), fade(palette.text));
        }
        Kind::Literal => {
            painter.rect(
                rect,
                CornerRadius::same(3),
                fade(palette.control_hover),
                ring(Stroke::new(1.0, fade(palette.separator))),
                StrokeKind::Outside,
            );
            painter.galley(
                rect.min + vec2(8.0, 4.0),
                look.main.clone(),
                fade(palette.secondary),
            );
        }
    }
}

/// The answer the graph tests draw.
#[cfg(test)]
pub(crate) use model::tests::answer as fixture;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_role_name_moves_along_its_line_and_never_covers_a_node() {
        let (start, end) = (Pos2::new(0.0, 0.0), Pos2::new(200.0, 0.0));
        let size = vec2(30.0, 12.0);
        let node = |x: f32| Rect::from_center_size(Pos2::new(x, 0.0), vec2(20.0, 20.0));
        let place =
            |taken: &[Rect]| free_place(start, end, size, taken).map(|rect| rect.center().x);
        assert_eq!(place(&[]), Some(100.0));
        assert_eq!(place(&[node(110.0)]), Some(80.0));
        assert_eq!(place(&[node(60.0), node(100.0), node(140.0)]), None);
    }

    #[test]
    fn a_line_leaves_a_box_at_its_edge() {
        let centre = Pos2::new(0.0, 0.0);
        let half = vec2(40.0, 10.0);
        assert_eq!(
            edge(centre, half, Pos2::new(100.0, 0.0)),
            Pos2::new(40.0, 0.0)
        );
        assert_eq!(
            edge(centre, half, Pos2::new(0.0, -50.0)),
            Pos2::new(0.0, -10.0)
        );
        assert_eq!(edge(centre, half, centre), centre);
    }

    #[test]
    fn a_new_answer_starts_a_new_graph_and_an_expansion_keeps_the_selection() {
        let mut graph = Graph::default();
        graph.show(&model::tests::answer());
        graph.select("relation:3");
        assert_eq!(graph.selected_relation(), Some("relation:3"));
        graph.update(&model::tests::answer());
        assert_eq!(graph.selected_relation(), Some("relation:3"));
        graph.select("entity:a");
        assert_eq!(
            graph.selected_relation(),
            None,
            "an entity is not a relation"
        );
        graph.show(&model::tests::answer());
        assert!(graph.selected.is_none());
    }
}
