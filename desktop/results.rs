//! What the Core answered. A relation reads as what it is, two or more parties joined by the
//! crossbar of the icon. Anything else is an outline, and the exact JSON is always one click
//! away, because this is also a tool for inspecting precisely what was returned.
use crate::bidi;
use crate::graph::{self, Graph};
use crate::i18n::{self, Locale, Text, messages as m};
use crate::theme;
use crate::widgets::{self, Tone};
use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Sense, Stroke, Ui, vec2};
use huda::error::Error;
use serde_json::Value;

/// Rows beyond this are counted, not drawn: a result can be a megabyte.
const MAX_ROWS: usize = 200;
const MAX_DEPTH: usize = 12;
const MAX_TEXT: usize = 400;

/// One side of a relation.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Party {
    pub role: String,
    pub name: String,
    /// The entity this party is; a literal has none.
    pub entity: Option<String>,
}

/// A relation as a person reads it. Its words are English here, as in the registry; the methods
/// give them in the language on screen.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct RelationRow {
    pub id: String,
    pub title: String,
    pub key: String,
    pub parties: Vec<Party>,
    pub negated: bool,
    /// The modality, unless it is plainly asserted.
    pub modality: Option<String>,
    pub status: String,
    pub tone: Tone,
    pub assertions: usize,
    pub stale: bool,
}

impl RelationRow {
    /// A word of Huda's own vocabulary. A type somebody else registered keeps its own words.
    fn word<'a>(&self, t: &'a Locale, word: &'a str) -> &'a str {
        if self.key.starts_with("core:") {
            t.known(word)
        } else {
            word
        }
    }
    pub fn title<'a>(&'a self, t: &'a Locale) -> &'a str {
        self.word(t, &self.title)
    }
    pub fn role<'a>(&'a self, t: &'a Locale, party: &'a Party) -> &'a str {
        self.word(t, &party.role)
    }
}

pub(crate) fn sentence(text: &str) -> String {
    let words = text.replace('_', " ").to_lowercase();
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// `core:DEPENDS_ON@1` reads as "Depends on". The exact type stays beside it.
fn type_title(relation_type: &str) -> String {
    let name = relation_type.rsplit(':').next().unwrap_or(relation_type);
    sentence(name.split('@').next().unwrap_or(name))
}

pub(crate) fn bounded(text: &str) -> String {
    if text.chars().count() <= MAX_TEXT {
        text.to_owned()
    } else {
        let mut short: String = text.chars().take(MAX_TEXT).collect();
        short.push('…');
        short
    }
}

/// An entity reads as its first label, then its key: an identifier means nothing to a person.
pub(crate) fn entity_name(entities: &[Value], id: &str) -> String {
    let entity = entities.iter().find(|entity| entity["entity_id"] == id);
    entity
        .and_then(|entity| entity["labels"].get(0)?.as_str())
        .or_else(|| entity.and_then(|entity| entity["canonical_key"].as_str()))
        .unwrap_or(id)
        .to_owned()
}

fn literal_text(literal: &Value) -> String {
    let inner = literal.get("value").unwrap_or(literal);
    if let (Some(amount), Some(unit)) = (inner["amount"].as_str(), inner["unit"].as_str()) {
        return format!("{amount} {unit}");
    }
    inner
        .as_str()
        .map_or_else(|| inner.to_string(), str::to_owned)
}

fn party(entities: &[Value], role: &str, value: &Value) -> Party {
    let name = match value["entity_id"].as_str() {
        Some(id) => entity_name(entities, id),
        None => literal_text(&value["literal"]),
    };
    Party {
        role: sentence(role),
        name: bounded(&name),
        entity: value["entity_id"].as_str().map(str::to_owned),
    }
}

fn publication(assertions: &[Value]) -> (String, Tone) {
    let has = |status: &str| {
        assertions
            .iter()
            .any(|assertion| assertion["publication_status"] == status)
    };
    if has("active") {
        ("Active".to_owned(), Tone::Good)
    } else if has("proposed") {
        ("Proposed".to_owned(), Tone::Attention)
    } else {
        let status = assertions
            .first()
            .and_then(|assertion| assertion["publication_status"].as_str())
            .unwrap_or("no_assertion");
        (sentence(status), Tone::Quiet)
    }
}

/// The relations of an answer that has any. An answer of another shape has none, and is shown as
/// an outline rather than guessed at.
pub(crate) fn relation_rows(value: &Value) -> Option<Vec<RelationRow>> {
    let relations = value.get("relations")?.as_array()?;
    let empty = Vec::new();
    let entities = value["entities"].as_array().unwrap_or(&empty);
    let rows = relations.iter().map(|view| {
        let relation = &view["relation"];
        let key = relation["relation_type"].as_str().unwrap_or("").to_owned();
        let mut parties = Vec::new();
        if let Some(roles) = relation["roles"].as_object() {
            for (role, values) in roles {
                for value in values.as_array().unwrap_or(&empty) {
                    parties.push(party(entities, role, value));
                }
            }
        }
        let assertions = view["assertions"].as_array().unwrap_or(&empty);
        let (status, tone) = publication(assertions);
        RelationRow {
            id: view["relation_id"].as_str().unwrap_or("").to_owned(),
            title: type_title(&key),
            key,
            parties,
            negated: relation["polarity"] == "negative",
            modality: relation["modality"]
                .as_str()
                .filter(|modality| *modality != "asserted")
                .map(sentence),
            status,
            tone,
            assertions: assertions.len(),
            stale: assertions
                .iter()
                .any(|assertion| assertion["stale"] == true),
        }
    });
    Some(rows.collect())
}

/// The line under a relation. Whatever would change how it may be read comes first: a negated or
/// planned relation must never pass for a plain fact.
fn relation_detail(t: &Locale, row: &RelationRow) -> String {
    let mut parts = Vec::new();
    if row.negated {
        parts.push(t.get(&m::RELATION_NEGATED).to_owned());
    }
    parts.extend(row.modality.iter().map(|word| t.known(word).to_owned()));
    if row.stale {
        parts.push(t.get(&m::RELATION_STALE).to_owned());
    }
    parts.push(t.count(&m::ASSERTIONS, row.assertions, &[]));
    parts.join(" · ")
}

fn party_chip(ui: &mut Ui, role: &str, name: &str) {
    let palette = theme::palette(ui.ctx());
    let name = i18n::of(ui.ctx()).content(name).into_owned();
    Frame::new()
        .fill(palette.control)
        .corner_radius(CornerRadius::same(theme::CORNER))
        .inner_margin(Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_max_width(260.0);
            ui.with_layout(widgets::column(ui.ctx()), |ui| {
                widgets::label(
                    ui,
                    RichText::new(role)
                        .font(theme::subheadline())
                        .color(palette.secondary),
                );
                widgets::short_label(ui, RichText::new(name).font(theme::headline()));
            });
        });
}

/// The signature of this app: the amber bar of the icon, joining what a relation joins. A negated
/// relation has a broken bar, so that shape says it as well as the words.
fn crossbar(ui: &mut Ui, negated: bool) {
    let palette = theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(28.0, 40.0), Sense::hover());
    let y = rect.center().y;
    let stroke = Stroke::new(3.0, palette.crossbar);
    if negated {
        let gap = 4.0;
        ui.painter()
            .hline(rect.left()..=(rect.center().x - gap), y, stroke);
        ui.painter()
            .hline((rect.center().x + gap)..=rect.right(), y, stroke);
    } else {
        ui.painter().hline(rect.left()..=rect.right(), y, stroke);
    }
}

/// What a relation is called aloud. The crossbar shows a negation at a glance, and a screen reader
/// reads a row in order, so the words that change its meaning come before its parties.
pub(crate) fn spoken_title(t: &Locale, row: &RelationRow) -> String {
    let mut words = Vec::new();
    if row.negated {
        words.push(t.get(&m::RELATION_NOT));
    }
    words.extend(row.modality.iter().map(|word| t.known(word)));
    words.push(row.title(t));
    t.list(&words)
}

pub(crate) fn relation_ui(ui: &mut Ui, row: &RelationRow) {
    let palette = theme::palette(ui.ctx());
    let t = i18n::of(ui.ctx());
    widgets::row_with_trailing(
        ui,
        |ui| {
            let title = widgets::label(ui, RichText::new(row.title(&t)).font(theme::headline()));
            let spoken = spoken_title(&t, row);
            title
                .ctx
                .accesskit_node_builder(title.id, |node| node.set_value(spoken));
            widgets::label(
                ui,
                RichText::new(&row.key)
                    .monospace()
                    .size(11.0)
                    .color(palette.secondary),
            );
        },
        |ui| widgets::status(ui, row.tone, t.known(&row.status)),
    );
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 6.0);
        for (index, party) in row.parties.iter().enumerate() {
            if index > 0 {
                crossbar(ui, row.negated);
            }
            party_chip(ui, row.role(&t, party), &party.name);
        }
    });
    ui.add_space(3.0);
    widgets::row_detail(ui, &relation_detail(&t, row));
}

fn scalar_text(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), bounded)
}

/// The fields of any other answer, by the names the Core gives them.
fn outline(ui: &mut Ui, key: &str, value: &Value, depth: usize) {
    let palette = theme::palette(ui.ctx());
    let t = i18n::of(ui.ctx());
    let children: Vec<(String, &Value)> = match value {
        Value::Object(map) if !map.is_empty() => map
            .iter()
            .map(|(key, value)| (key.clone(), value))
            .collect(),
        Value::Array(items) if !items.is_empty() => items
            .iter()
            .enumerate()
            .map(|(index, value)| (index.to_string(), value))
            .collect(),
        _ => {
            ui.horizontal_wrapped(|ui| {
                widgets::label(ui, RichText::new(key).color(palette.secondary));
                let text = scalar_text(value);
                widgets::label(ui, RichText::new(t.content(&text)).monospace());
            });
            return;
        }
    };
    if depth >= MAX_DEPTH {
        let deeper = t.with(&m::RESULT_DEEPER, &[("key", key)]);
        widgets::label(ui, RichText::new(deeper).weak());
        return;
    }
    let title = bidi::line(ui, format!("{key}  ({})", children.len()));
    egui::CollapsingHeader::new(title)
        .id_salt(ui.scope_id().with(key).with(depth))
        .default_open(depth < 2)
        .show(ui, |ui| {
            for (key, value) in children.iter().take(MAX_ROWS) {
                outline(ui, key, value, depth + 1);
            }
            if children.len() > MAX_ROWS {
                let more = children.len() - MAX_ROWS;
                widgets::label(ui, t.count(&m::RESULT_MORE, more, &[]));
            }
        });
}

/// How an answer is shown. The choice stays for the answers that follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Readable,
    Graph,
    Json,
}

/// A request the graph makes: the relations of one entity, read at the snapshot already shown,
/// so every part of a grown graph says the same moment.
#[derive(Debug, PartialEq, Eq)]
pub struct Expand {
    pub entity_id: String,
    pub as_of: Option<u64>,
}

impl Expand {
    pub fn request(&self) -> Value {
        let mut input = serde_json::json!({"entity_id": self.entity_id, "limit": 100});
        if let Some(tick) = self.as_of {
            input["tx_as_of"] = tick.into();
        }
        input
    }
}

/// Adds an expansion's entities and relations to an answer, each once, in the order first seen.
fn combine(base: &mut Value, extra: &Value) {
    for (field, id) in [("entities", "entity_id"), ("relations", "relation_id")] {
        let Some(items) = base[field].as_array_mut() else {
            continue;
        };
        for item in extra[field].as_array().into_iter().flatten() {
            if !items.iter().any(|known| known[id] == item[id]) {
                items.push(item.clone());
            }
        }
    }
    if extra["truncated"] == true {
        base["truncated"] = true.into();
    }
}

/// The Core's latest answer, with any expansions combined into it.
pub struct Results {
    value: Option<Value>,
    json: String,
    error: Option<Error>,
    message: Option<Text>,
    caution: bool,
    pub view: View,
    graph: Graph,
    /// How many answers `value` combines.
    answers: usize,
    /// A relation the list scrolls to once, chosen in the graph.
    scroll_to: Option<String>,
}

impl Results {
    pub fn new() -> Self {
        Self {
            value: None,
            json: String::new(),
            error: None,
            message: None,
            caution: false,
            view: View::Readable,
            graph: Graph::default(),
            answers: 0,
            scroll_to: None,
        }
    }

    /// Nothing was asked yet, and there is nothing to say.
    pub fn is_empty(&self) -> bool {
        self.value.is_none() && self.error.is_none() && self.message.is_none()
    }

    /// A short statement from the app itself, which is not an answer from the Core.
    pub fn message(&mut self, message: impl Into<Text>) {
        self.value = None;
        self.json.clear();
        self.error = None;
        self.message = Some(message.into());
        self.caution = false;
    }

    /// What the results area says, in English, for a test.
    #[cfg(test)]
    pub fn shown(&self) -> String {
        let english = Locale::default();
        let error = self.error.iter().map(|error| english.error(error));
        error
            .chain(self.message.iter().map(|message| english.say(message)))
            .collect()
    }

    /// A statement from the app that asks for something before anything else can happen.
    pub fn attention(&mut self, message: impl Into<Text>) {
        self.message(message);
        self.caution = true;
    }

    pub fn set(&mut self, result: Result<Value, Error>) {
        self.message = None;
        self.caution = false;
        match result {
            Ok(value) => {
                self.graph.show(&value);
                self.answers = 1;
                self.scroll_to = None;
                self.keep(value);
            }
            Err(error) => {
                self.value = None;
                self.json.clear();
                self.error = Some(error);
            }
        }
    }

    /// An expansion's answer, added to the answer on screen. A failed expansion says why and
    /// keeps what was there.
    pub fn merge(&mut self, result: Result<Value, Error>) {
        self.message = None;
        self.caution = false;
        match (self.value.take(), result) {
            (Some(mut base), Ok(extra)) => {
                combine(&mut base, &extra);
                self.graph.update(&base);
                self.answers += 1;
                self.keep(base);
            }
            (None, result) => self.set(result),
            (Some(base), Err(error)) => {
                self.value = Some(base);
                self.error = Some(error);
            }
        }
    }

    fn keep(&mut self, value: Value) {
        // A value the Core sent as JSON always has a JSON text.
        self.json = serde_json::to_string_pretty(&value).unwrap_or_default();
        self.value = Some(value);
        self.error = None;
    }

    fn relations_ui(
        ui: &mut Ui,
        value: &Value,
        rows: &[RelationRow],
        selected: Option<&str>,
        scroll_to: &mut Option<String>,
    ) {
        let t = i18n::of(ui.ctx());
        if rows.is_empty() {
            widgets::section(ui, None, |section| {
                section.row(|ui| {
                    widgets::row_title(ui, t.get(&m::RESULT_EMPTY));
                    widgets::row_detail(ui, t.get(&m::RESULT_EMPTY_DETAIL));
                });
            });
            return;
        }
        // The relation that the graph has selected is shown wherever it is in the answer.
        let chosen = rows
            .iter()
            .skip(MAX_ROWS)
            .find(|row| selected == Some(row.id.as_str()));
        widgets::section(ui, None, |section| {
            for row in rows.iter().take(MAX_ROWS).chain(chosen) {
                section.row(|ui| {
                    relation_ui(ui, row);
                    let rect = ui.min_rect().expand(6.0);
                    if selected == Some(row.id.as_str()) {
                        let palette = theme::palette(ui.ctx());
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(theme::CORNER),
                            Stroke::new(2.0, palette.accent_text),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if scroll_to.as_deref() == Some(row.id.as_str()) {
                        ui.scroll_to_rect(rect, Some(egui::Align::Center));
                        *scroll_to = None;
                    }
                });
            }
        });
        let shown = MAX_ROWS + usize::from(chosen.is_some());
        if rows.len() > shown {
            widgets::label(ui, t.count(&m::RESULT_MORE, rows.len() - shown, &[]));
        }
        if value["truncated"] == true {
            widgets::notice(ui, Tone::Attention, t.get(&m::RESULT_PARTIAL));
        }
    }

    fn answer_ui(ui: &mut Ui, value: &Value) {
        let t = i18n::of(ui.ctx());
        if let Some(mut answer) = value["answer"].as_str() {
            let title = t.get(&m::RESULT_ANSWER);
            widgets::section(ui, None, |section| {
                section.row(|ui| {
                    if !t.is_rtl() && !i18n::has_rtl(answer) {
                        ui.add(egui::Label::new(answer).selectable(true));
                        return;
                    }
                    // An answer has its own direction, whatever the interface has, and it can be
                    // selected and copied. Only a field does both for right-to-left text.
                    let id = ui.make_persistent_id("answer");
                    let field = bidi::field(ui, id, &mut answer, bidi::Kind::Text, |field| {
                        field
                            .frame(Frame::NONE)
                            .desired_rows(1)
                            .desired_width(f32::INFINITY)
                    });
                    widgets::labelled(&field, title);
                });
            });
        }
    }

    /// What the answer is, the ways to look at it, and its exact text to take along.
    fn header_ui(&mut self, ui: &mut Ui, relations: Option<usize>, view: View) {
        let t = i18n::of(ui.ctx());
        let answered = self
            .value
            .as_ref()
            .is_some_and(|value| value["answer"].is_string());
        let title = match relations {
            Some(_) if view == View::Graph => self.graph.summary(&t),
            Some(count) => t.count(&m::RELATIONS, count, &[]),
            None if answered => t.get(&m::RESULT_ANSWER).to_owned(),
            None => t.get(&m::RESULT_OUTLINE).to_owned(),
        };
        let readable = if relations.is_some() {
            &m::RESULT_LIST
        } else {
            &m::RESULT_READABLE
        };
        let views = [
            (View::Readable, t.get(readable)),
            (View::Graph, t.get(&m::RESULT_GRAPH)),
            (View::Json, "JSON"),
        ];
        let offered: Vec<_> = views
            .into_iter()
            .filter(|(option, _)| *option != View::Graph || relations.is_some())
            .collect();
        widgets::row_with_trailing(
            ui,
            |ui| widgets::section_title(ui, &title),
            |ui| {
                let mut chosen = view;
                if widgets::segmented(ui, &mut chosen, &offered) {
                    self.view = chosen;
                }
                if widgets::button(ui, t.get(&m::RESULT_COPY)).clicked() {
                    ui.ctx().copy_text(self.json.clone());
                }
            },
        );
        ui.add_space(2.0);
    }

    /// Draws the answer. Answers an expansion the graph asks for, which only the app can send.
    pub fn ui(&mut self, ui: &mut Ui, sight: widgets::Sight) -> Option<Expand> {
        let t = i18n::of(ui.ctx());
        if let Some(error) = &self.error {
            widgets::notice(ui, Tone::Problem, &t.error(error));
        }
        if let Some(message) = &self.message {
            let tone = if self.caution {
                Tone::Attention
            } else {
                Tone::Quiet
            };
            widgets::notice(ui, tone, &t.say(message));
        }
        let rows = relation_rows(self.value.as_ref()?);
        // The graph is offered for relations only; for other answers a choice of it reads them.
        let view = match self.view {
            View::Graph if rows.is_none() => View::Readable,
            view => view,
        };
        self.header_ui(ui, rows.as_ref().map(Vec::len), view);
        let value = self.value.as_ref()?;
        if view == View::Graph {
            let as_of = value["snapshot_tick"].as_u64();
            return match self.graph.ui(ui, value, sight.left(ui))? {
                graph::Action::Expand(entity_id) => Some(Expand { entity_id, as_of }),
                graph::Action::ShowInList(relation) => {
                    self.view = View::Readable;
                    self.scroll_to = Some(relation);
                    None
                }
            };
        }
        if view == View::Json {
            if self.answers > 1 {
                // A tick is an identifier, so it keeps its digits.
                let combined = match value["snapshot_tick"].as_u64() {
                    Some(tick) => t.count(
                        &m::RESULT_COMBINED_AT,
                        self.answers,
                        &[("tick", &tick.to_string())],
                    ),
                    None => t.count(&m::RESULT_COMBINED, self.answers, &[]),
                };
                widgets::notice(ui, Tone::Quiet, &combined);
            }
            let mut json = self.json.as_str();
            let id = ui.make_persistent_id("json");
            let frame = widgets::field_frame(ui, id).inner_margin(Margin::same(12));
            let text = bidi::field(ui, id, &mut json, bidi::Kind::Code, |field| {
                field.desired_width(f32::INFINITY).frame(frame)
            });
            widgets::labelled(&text, t.get(&m::RESULT_JSON));
            widgets::shaped(&text, text.rect, theme::CORNER);
        } else if let Some(rows) = &rows {
            let selected = self.graph.selected_relation().map(str::to_owned);
            Self::relations_ui(ui, value, rows, selected.as_deref(), &mut self.scroll_to);
        } else {
            Self::answer_ui(ui, value);
            Self::fields_ui(ui, value);
        }
        None
    }

    /// Every field of an answer but the words of the answer itself, which are above it.
    fn fields_ui(ui: &mut Ui, value: &Value) {
        let t = i18n::of(ui.ctx());
        let palette = theme::palette(ui.ctx());
        let card = widgets::card(palette).inner_margin(Margin::symmetric(14, 10));
        card.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 20.0;
            // Field names are code, which reads from the left in every language.
            let from_left = egui::Layout::top_down(egui::Align::Min);
            ui.with_layout(from_left, |ui| match value.as_object() {
                Some(fields) => {
                    let said = value["answer"].is_string();
                    let fields = fields.iter().filter(|(key, _)| !said || *key != "answer");
                    for (key, value) in fields.take(MAX_ROWS) {
                        outline(ui, key, value, 1);
                    }
                }
                None => outline(ui, t.get(&m::RESULT_OUTLINE), value, 0),
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use huda::relation::{RelationView, query::EntityView};
    use serde_json::json;

    /// The real serialized view, so this reads the shape the Core actually sends.
    fn explore(polarity: &str, modality: &str, status: &str, stale: bool) -> Value {
        let assertion = json!({
            "assertion_id": "a1",
            "assertion_version_id": "v1",
            "version": 1,
            "publication_status": status,
            "epistemic_kind": "asserted",
            "origin": {
                "kind": "manual",
                "actor": "owner",
                "operation_id": "o1",
                "source_key": null,
                "source_revision": null,
                "source_generation": null,
                "extraction_scope_key": null,
                "extractor_digest": null,
            },
            "scope": "local",
            "tx_tick": 1,
            "stale": stale,
            "evidence_refs": [],
        });
        let view = json!({
            "relation_id": "relation:1",
            "relation_version_id": "version:1",
            "relation": {
                "relation_type": "core:DEPENDS_ON@1",
                "roles": {
                    "dependent": [{"kind": "entity", "entity_id": "entity:a"}],
                    "dependency": [{"kind": "entity", "entity_id": "entity:b"}],
                },
                "qualifiers": {},
                "polarity": polarity,
                "modality": modality,
            },
            "assertions": [assertion],
        });
        json!({
            "entities": [
                {"entity_id": "entity:a", "namespace": "core", "kind": "project",
                 "canonical_key": "project-a", "labels": ["Project A"]},
                {"entity_id": "entity:b", "namespace": "core", "kind": "project",
                 "canonical_key": "library-b", "labels": []},
            ],
            "relations": [view],
            "truncated": false,
            "snapshot_tick": 1,
        })
    }

    fn one(value: &Value) -> RelationRow {
        relation_rows(value).unwrap().remove(0)
    }

    #[test]
    fn a_relation_reads_with_names_not_identifiers() {
        let row = one(&explore("positive", "asserted", "active", false));
        assert_eq!(row.title, "Depends on");
        assert_eq!(row.key, "core:DEPENDS_ON@1");
        let names: Vec<_> = row
            .parties
            .iter()
            .map(|party| party.name.as_str())
            .collect();
        assert_eq!(names, ["library-b", "Project A"]);
        assert_eq!(row.parties[1].role, "Dependent");
        assert_eq!((row.status.as_str(), row.tone), ("Active", Tone::Good));
    }

    #[test]
    fn a_negated_or_planned_relation_never_passes_for_a_plain_fact() {
        let row = one(&explore("negative", "planned", "active", false));
        assert!(row.negated);
        assert_eq!(
            relation_detail(&Locale::default(), &row),
            "Negated · Planned · 1 assertion"
        );
        let plain = one(&explore("positive", "asserted", "active", false));
        assert_eq!(relation_detail(&Locale::default(), &plain), "1 assertion");
    }

    #[test]
    fn publication_and_staleness_come_from_the_assertions() {
        let proposed = one(&explore("positive", "asserted", "proposed", true));
        assert_eq!(proposed.tone, Tone::Attention);
        assert!(relation_detail(&Locale::default(), &proposed).contains("Stale"));
        let withdrawn = one(&explore("positive", "asserted", "withdrawn", false));
        assert_eq!(
            (withdrawn.status.as_str(), withdrawn.tone),
            ("Withdrawn", Tone::Quiet)
        );
    }

    #[test]
    fn a_literal_party_shows_its_value_and_an_unknown_entity_its_identifier() {
        let mut value = explore("positive", "asserted", "active", false);
        value["relation"] = Value::Null;
        value["relations"][0]["relation"]["roles"] = json!({
            "subject": [{"kind": "entity", "entity_id": "entity:unknown"}],
            "object": [{"kind": "literal", "literal": {"type": "string", "value": "2026"}}],
        });
        let row = one(&value);
        let names: Vec<_> = row
            .parties
            .iter()
            .map(|party| party.name.as_str())
            .collect();
        assert_eq!(names, ["2026", "entity:unknown"]);
    }

    #[test]
    fn every_kind_of_literal_reads_as_its_value() {
        use huda::relation::Literal;
        for (literal, text) in [
            (Literal::String("Berlin".into()), "Berlin"),
            (Literal::Integer(7), "7"),
            (Literal::Boolean(true), "true"),
            (Literal::Decimal("1.50".into()), "1.50"),
            (
                Literal::Quantity {
                    amount: "3".into(),
                    unit: "kg".into(),
                },
                "3 kg",
            ),
        ] {
            assert_eq!(literal_text(&serde_json::to_value(literal).unwrap()), text);
        }
    }

    #[test]
    fn an_answer_of_another_shape_is_not_guessed_at() {
        assert!(relation_rows(&json!({"status": "ok"})).is_none());
        assert!(relation_rows(&json!([1, 2])).is_none());
    }

    #[test]
    fn the_fixture_is_what_the_core_really_sends() {
        // These types refuse unknown fields, so this fails if the fixture drifts from them, and
        // the parser then reads the real serialization rather than the fixture.
        let fixture = explore("negative", "planned", "proposed", true);
        let relation: RelationView =
            serde_json::from_value(fixture["relations"][0].clone()).unwrap();
        let entity: EntityView = serde_json::from_value(fixture["entities"][0].clone()).unwrap();
        let mut real = fixture.clone();
        real["relations"][0] = serde_json::to_value(&relation).unwrap();
        real["entities"][0] = serde_json::to_value(&entity).unwrap();
        assert_eq!(one(&real), one(&fixture));
    }

    #[test]
    fn a_failure_replaces_the_last_answer() {
        let mut results = Results::new();
        results.set(Ok(json!({"a": 1})));
        assert!(results.value.is_some());
        results.set(Err(Error::new("AUTH_REQUIRED", "Unlock it")));
        assert!(results.value.is_none());
        assert_eq!(results.shown(), "AUTH_REQUIRED: Unlock it");
    }

    #[test]
    fn an_expansion_adds_what_is_new_and_keeps_its_snapshot() {
        let mut results = Results::new();
        let base = crate::graph::fixture();
        results.set(Ok(base.clone()));
        let mut extra = json!({
            "entities": [base["entities"][0].clone(),
                         {"entity_id": "entity:d", "kind": "person", "labels": ["D"]}],
            "relations": [base["relations"][0].clone()],
            "truncated": true,
            "snapshot_tick": 7,
        });
        extra["relations"][0]["relation_id"] = "relation:new".into();
        results.merge(Ok(extra));
        let value = results.value.as_ref().unwrap();
        assert_eq!(value["entities"].as_array().unwrap().len(), 5);
        assert_eq!(value["relations"].as_array().unwrap().len(), 4);
        assert_eq!(
            (value["truncated"].clone(), results.answers),
            (json!(true), 2)
        );
        results.merge(Err(Error::new("CORE_UNAVAILABLE", "Stopped")));
        assert!(
            results.value.is_some(),
            "a failed expansion keeps the graph"
        );
        assert!(results.shown().contains("Stopped"));
        let expand = Expand {
            entity_id: "entity:a".into(),
            as_of: Some(7),
        };
        assert_eq!(
            expand.request(),
            json!({"entity_id": "entity:a", "limit": 100, "tx_as_of": 7})
        );
    }

    /// One frame, with these input events; answers what the results asked for and what a screen
    /// reader was told.
    fn frame(
        context: &egui::Context,
        results: &mut Results,
        events: Vec<egui::Event>,
    ) -> (Option<Expand>, Option<egui::accesskit::TreeUpdate>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(1000.0, 800.0),
            )),
            events,
            ..Default::default()
        };
        let mut asked = None;
        let mut output = context.run_ui(input, |ui| {
            asked = widgets::page(ui, "result", |ui, sight| results.ui(ui, sight));
        });
        output.textures_delta.clear();
        (asked, output.platform_output.accesskit_update)
    }
    fn centre_of(update: &egui::accesskit::TreeUpdate, name: &str) -> egui::Pos2 {
        let bounds = update
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some(name))
            .and_then(|(_, node)| node.bounds())
            .unwrap_or_else(|| panic!("nothing called {name:?}"));
        egui::Pos2::new(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        )
    }
    fn click(
        context: &egui::Context,
        results: &mut Results,
        at: egui::Pos2,
    ) -> (Option<Expand>, Option<egui::accesskit::TreeUpdate>) {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(
            context,
            results,
            vec![egui::Event::PointerMoved(at), button(true)],
        );
        frame(context, results, vec![button(false)])
    }

    #[test]
    fn the_commands_on_the_canvas_take_their_clicks_themselves() {
        let context = egui::Context::default();
        crate::theme::apply(&context);
        context.enable_accesskit();
        let mut results = Results::new();
        results.set(Ok(crate::graph::fixture()));
        results.view = View::Graph;
        results.graph.select("entity:a");
        let mut latest = None;
        let mut tree = |results: &mut Results, events: Vec<egui::Event>| {
            latest = frame(&context, results, events).1.or(latest.take());
            latest.clone().unwrap()
        };
        for _ in 0..4 {
            tree(&mut results, Vec::new());
        }
        // A click on the canvas itself takes the selection away.
        let fit = centre_of(&tree(&mut results, Vec::new()), "Fit");
        click(&context, &mut results, fit);
        assert_eq!(results.graph.selection(), Some("entity:a"));

        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let entity = "Project A, Project, 2 relations in this graph";
        let from = centre_of(&tree(&mut results, Vec::new()), entity);
        let to = from + vec2(40.0, 30.0);
        tree(
            &mut results,
            vec![egui::Event::PointerMoved(from), button(from, true)],
        );
        tree(&mut results, vec![egui::Event::PointerMoved(to)]);
        tree(&mut results, vec![button(to, false)]);
        assert!(results.graph.is_pinned("entity:a"));
        let rearrange = centre_of(&tree(&mut results, Vec::new()), "Rearrange");
        click(&context, &mut results, rearrange);
        assert!(!results.graph.is_pinned("entity:a"));
    }

    #[test]
    fn a_relation_chosen_in_the_graph_is_in_the_list_wherever_the_answer_has_it() {
        let context = egui::Context::default();
        crate::theme::apply(&context);
        context.enable_accesskit();
        let mut value = explore("positive", "asserted", "active", false);
        let relation = value["relations"][0].clone();
        value["relations"] = (0..MAX_ROWS + 10)
            .map(|i| {
                let mut relation = relation.clone();
                relation["relation_id"] = format!("relation:{i}").into();
                relation
            })
            .collect();
        let chosen = format!("relation:{}", MAX_ROWS + 5);
        let mut results = Results::new();
        results.set(Ok(value));
        results.graph.select(&chosen);
        results.scroll_to = Some(chosen);
        let tree = frame(&context, &mut results, Vec::new()).1.unwrap();
        assert_eq!(results.scroll_to, None, "the list went to the relation");
        let more = "9 more; the JSON view holds them";
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.value() == Some(more))
        );
    }

    #[test]
    fn a_node_is_found_where_it_is_drawn_and_its_entity_can_be_expanded() {
        let context = egui::Context::default();
        crate::theme::apply(&context);
        context.enable_accesskit();
        let mut results = Results::new();
        results.set(Ok(crate::graph::fixture()));
        results.view = View::Graph;
        let mut tree = None;
        for _ in 0..4 {
            tree = frame(&context, &mut results, Vec::new()).1.or(tree);
        }
        let entity = "Project A, Project, 2 relations in this graph";
        let at = centre_of(&tree.unwrap(), entity);
        // A click selects the node it lands on, so the box a screen reader is given is the one
        // on screen, and it does not pin the node.
        let (asked, tree) = click(&context, &mut results, at);
        assert_eq!(asked, None);
        assert_eq!(results.graph.selection(), Some("entity:a"));
        assert!(
            !results.graph.is_pinned("entity:a"),
            "a click is not a drag"
        );
        let tree = tree
            .or_else(|| frame(&context, &mut results, Vec::new()).1)
            .unwrap();
        let expand = centre_of(&tree, "Expand");
        let (asked, _) = click(&context, &mut results, expand);
        assert_eq!(
            asked,
            Some(Expand {
                entity_id: "entity:a".into(),
                as_of: Some(7)
            })
        );
        frame(
            &context,
            &mut results,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert_eq!(results.graph.selection(), None);
    }

    #[test]
    fn every_view_draws_without_a_window() {
        let context = egui::Context::default();
        crate::theme::apply(&context);
        for value in [
            explore("negative", "planned", "proposed", true),
            json!({"relations": [], "entities": [], "truncated": true}),
            json!({"answer": "Text", "status": "answered", "nested": {"a": [1, 2]}}),
            json!([1, {"deep": true}]),
        ] {
            for view in [View::Readable, View::Graph, View::Json] {
                let mut results = Results::new();
                results.set(Ok(value.clone()));
                results.view = view;
                let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                    widgets::page(ui, "result", |ui, sight| results.ui(ui, sight));
                });
                output.textures_delta.clear();
                assert!(!output.shapes.is_empty());
            }
        }
    }
}
