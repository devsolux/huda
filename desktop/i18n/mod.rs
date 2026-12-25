//! The desktop's languages. One rule decides which one is shown, and it never saves what it only
//! detected. English is written in `messages`, so every reference exists in it by construction; each
//! other language is a file beside it, and a message missing there reads in English.
pub mod messages;
#[cfg(test)]
mod tests;

use eframe::egui;
use huda::error::{Error, Result};
use huda::runtime::Profile;
use icu_decimal::{DecimalFormatter, input::Decimal};
use icu_locale_core::Locale as Tag;
use icu_plurals::{PluralCategory, PluralRules};
use messages::Message;
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    German,
    Turkish,
    Spanish,
    French,
    Arabic,
}

impl Language {
    /// In the order Settings lists them.
    pub const ALL: [Self; 6] = [
        Self::English,
        Self::German,
        Self::Turkish,
        Self::Spanish,
        Self::French,
        Self::Arabic,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::German => "de",
            Self::Turkish => "tr",
            Self::Spanish => "es",
            Self::French => "fr",
            Self::Arabic => "ar",
        }
    }

    /// What its speakers call it. It reads the same whatever language is shown.
    pub const fn native_name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::German => "Deutsch",
            Self::Turkish => "Türkçe",
            Self::Spanish => "Español (España)",
            Self::French => "Français",
            Self::Arabic => "العربية",
        }
    }

    pub const fn is_rtl(self) -> bool {
        matches!(self, Self::Arabic)
    }

    fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|language| language.id() == id)
    }

    /// The language of a tag such as `de-AT`, whatever its region or script. None when the tag is
    /// malformed or its language is not one of these.
    fn of_tag(tag: &str) -> Option<Self> {
        Self::from_id(Tag::try_from_str(tag).ok()?.id.language.as_str())
    }

    fn catalog(self) -> Catalog {
        let file = match self {
            Self::English => return Catalog::new(),
            Self::German => include_str!("de.json"),
            Self::Turkish => include_str!("tr.json"),
            Self::Spanish => include_str!("es.json"),
            Self::French => include_str!("fr.json"),
            Self::Arabic => include_str!("ar.json"),
        };
        serde_json::from_str(file).unwrap_or_default()
    }
}

/// The one rule: a choice always wins; otherwise the first of the system's languages that Huda
/// has, in the person's own order; otherwise English.
fn resolve(choice: Option<Language>, preferred: &[String]) -> Language {
    choice
        .or_else(|| preferred.iter().find_map(|tag| Language::of_tag(tag)))
        .unwrap_or(Language::English)
}

/// The system's preferred languages, most preferred first.
pub fn system_languages() -> Vec<String> {
    sys_locale::get_locales().collect()
}

/// What a person chose, kept apart from what is shown because of it.
pub struct Languages {
    /// None is Automatic: follow the system.
    choice: Option<Language>,
    preferred: Vec<String>,
    system: fn() -> Vec<String>,
}

impl Languages {
    /// The saved choice. One that is absent, unknown or unreadable is Automatic.
    pub fn load(profile: Option<&Profile>, system: fn() -> Vec<String>) -> Self {
        let saved = profile.and_then(|profile| profile.desktop_language().ok().flatten());
        Self {
            choice: saved.as_deref().and_then(Language::from_id),
            preferred: system(),
            system,
        }
    }

    pub fn choice(&self) -> Option<Language> {
        self.choice
    }

    pub fn locale(&self) -> Locale {
        Locale::new(resolve(self.choice, &self.preferred), &self.preferred)
    }

    /// Reads the system's languages again. True when they changed.
    pub fn refresh(&mut self) -> bool {
        let preferred = (self.system)();
        let changed = preferred != self.preferred;
        self.preferred = preferred;
        changed
    }

    /// Applies a choice at once, then saves it. Automatic removes the saved choice. The choice
    /// holds for this session even when it cannot be saved, which the caller has to say.
    pub fn choose(&mut self, profile: &Profile, choice: Option<Language>) -> Result<()> {
        self.choice = choice;
        self.refresh();
        profile.set_desktop_language(choice.map(Language::id))
    }
}

/// One message of a language file: a text, or one text for each plural category it needs.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum Translation {
    Text(String),
    Counted(HashMap<String, String>),
}
type Catalog = HashMap<String, Translation>;

const fn category_name(category: PluralCategory) -> &'static str {
    match category {
        PluralCategory::Zero => "zero",
        PluralCategory::One => "one",
        PluralCategory::Two => "two",
        PluralCategory::Few => "few",
        PluralCategory::Many => "many",
        PluralCategory::Other => "other",
    }
}

/// Right-to-left letters, which decide how a text has to be laid out.
pub fn has_rtl(text: &str) -> bool {
    use unicode_bidi::{BidiClass, bidi_class};
    !text.is_ascii()
        && text
            .chars()
            .any(|c| matches!(bidi_class(c), BidiClass::R | BidiClass::AL))
}

/// The words, plural rules, digits and direction of the language on screen.
pub struct Locale {
    language: Language,
    catalog: Catalog,
    /// The person's own region for this language, which decides digits and separators.
    region: Tag,
}

impl Default for Locale {
    fn default() -> Self {
        Self::new(Language::English, &[])
    }
}

impl Locale {
    fn new(language: Language, preferred: &[String]) -> Self {
        let own_region = preferred
            .iter()
            .filter(|tag| Language::of_tag(tag) == Some(language))
            .find_map(|tag| Tag::try_from_str(tag).ok());
        let region = match language {
            // Huda's Spanish is that of Spain, its numbers too.
            Language::Spanish => Tag::try_from_str("es-ES").ok(),
            _ => own_region.or_else(|| Tag::try_from_str(language.id()).ok()),
        };
        Self {
            language,
            catalog: language.catalog(),
            region: region.unwrap_or(Tag::UNKNOWN),
        }
    }

    /// A language as somebody without a region gets it, for a test.
    #[cfg(test)]
    pub fn of(language: Language) -> Self {
        Self::new(language, &[])
    }

    pub fn language(&self) -> Language {
        self.language
    }

    pub fn is_rtl(&self) -> bool {
        self.language.is_rtl()
    }

    fn category(&self, count: u64) -> &'static str {
        PluralRules::try_new_cardinal((&self.region).into())
            .map_or("other", |rules| category_name(rules.category_for(count)))
    }

    /// The text of a message for this count, in English when this language has none.
    fn template(&self, message: &'static Message, count: Option<u64>) -> &str {
        match (self.catalog.get(message.id), count) {
            (Some(Translation::Text(text)), _) => text,
            (Some(Translation::Counted(forms)), count) => forms
                .get(count.map_or("other", |count| self.category(count)))
                .or_else(|| forms.get("other"))
                .map_or(message.english[0], String::as_str),
            (None, Some(1)) => message.english[0],
            (None, _) => message.english[message.english.len() - 1],
        }
    }

    /// A message without placeholders.
    pub fn get(&self, message: &'static Message) -> &str {
        self.template(message, None)
    }

    /// A message with its named values. Each value keeps its own direction, so a path or an
    /// identifier cannot reorder the sentence around it.
    pub fn with(&self, message: &'static Message, values: &[(&str, &str)]) -> String {
        self.fill(self.template(message, None), None, values)
    }

    /// A message about `count` things, in the plural form this language needs.
    pub fn count(
        &self,
        message: &'static Message,
        count: usize,
        values: &[(&str, &str)],
    ) -> String {
        let count = count as u64;
        self.fill(self.template(message, Some(count)), Some(count), values)
    }

    fn fill(&self, template: &str, count: Option<u64>, values: &[(&str, &str)]) -> String {
        let mut filled = String::with_capacity(template.len());
        let mut rest = template;
        while let Some((before, name, after)) = placeholder(rest) {
            filled.push_str(before);
            match (values.iter().find(|(key, _)| *key == name), count) {
                (Some((_, value)), _) => self.push_isolated(&mut filled, value),
                (None, Some(count)) if name == "count" => filled.push_str(&self.number(count)),
                _ => debug_assert!(false, "{name:?} has no value in {template:?}"),
            }
            rest = after;
        }
        filled.push_str(rest);
        filled
    }

    fn push_isolated(&self, filled: &mut String, value: &str) {
        let isolate = self.is_rtl() || has_rtl(value);
        if isolate {
            filled.push('\u{2068}'); // FIRST STRONG ISOLATE
        }
        filled.push_str(value);
        if isolate {
            filled.push('\u{2069}'); // POP DIRECTIONAL ISOLATE
        }
    }

    /// Somebody's own words on their own, in a right-to-left interface: they still start from
    /// the side their first letter starts from.
    pub fn content<'a>(&self, text: &'a str) -> Cow<'a, str> {
        if !self.is_rtl() || !has_rtl(text) {
            return text.into();
        }
        let mut isolated = String::with_capacity(text.len() + 6);
        self.push_isolated(&mut isolated, text);
        isolated.into()
    }

    pub fn number(&self, number: u64) -> String {
        DecimalFormatter::try_new((&self.region).into(), Default::default()).map_or_else(
            |_| number.to_string(),
            |formatter| formatter.format(&Decimal::from(number)).to_string(),
        )
    }

    /// Several names one after another.
    pub fn list<S: AsRef<str>>(&self, items: &[S]) -> String {
        let items: Vec<&str> = items.iter().map(AsRef::as_ref).collect();
        items.join(self.get(&messages::LIST_SEPARATOR))
    }

    /// A text the Core's library or registry holds in English, in this language when Huda wrote
    /// it. A text it does not know is a person's or a provider's own, and stays as it is.
    pub fn known<'a>(&'a self, english: &'a str) -> &'a str {
        messages::KNOWN
            .iter()
            .find(|message| message.english[0] == english)
            .map_or(english, |message| self.get(message))
    }

    /// A word as it reads inside a sentence rather than at its start.
    pub fn inline(&self, word: &str) -> String {
        match self.language {
            Language::English | Language::Spanish | Language::French => word.to_lowercase(),
            // German nouns keep their capital, and the sentences of the others allow for one.
            Language::German | Language::Turkish | Language::Arabic => word.to_owned(),
        }
    }

    /// Why something failed. The reasons a person meets in the app are translated; any other
    /// gets a translated sentence for its kind and keeps the Core's own words.
    pub fn reason(&self, error: &Error) -> String {
        let known = self.known(&error.message);
        if self.language == Language::English || known != error.message {
            return known.to_owned();
        }
        let kind = self.get(messages::error_kind(&error.code));
        let values = [("kind", kind), ("detail", error.message.as_str())];
        self.with(&messages::ERROR_DETAIL, &values)
    }

    /// An error with its code, which is the same in every language.
    pub fn error(&self, error: &Error) -> String {
        let message = self.reason(error);
        let values = [("code", error.code.as_str()), ("message", &message)];
        self.with(&messages::ERROR, &values)
    }

    pub fn say(&self, text: &Text) -> String {
        match text {
            Text::Message(message) => self.get(message).to_owned(),
            Text::With(message, values) => {
                let values: Vec<(&str, String)> = values
                    .iter()
                    .map(|(name, value)| (*name, self.say(value)))
                    .collect();
                let values: Vec<(&str, &str)> = values
                    .iter()
                    .map(|(name, value)| (*name, value.as_str()))
                    .collect();
                self.with(message, &values)
            }
            Text::Error(error) => self.error(error),
            Text::Verbatim(text) => text.clone(),
        }
    }
}

/// The next `{name}` of a template, with what is before and after it.
fn placeholder(template: &str) -> Option<(&str, &str, &str)> {
    let (before, rest) = template.split_once('{')?;
    let (name, after) = rest.split_once('}')?;
    Some((before, name, after))
}

/// Something the app says and keeps on screen. It is kept as what it says, not as words, so that
/// a change of language also changes what is already shown.
#[derive(Clone, Debug)]
pub enum Text {
    Message(&'static Message),
    With(&'static Message, Vec<(&'static str, Text)>),
    Error(Error),
    Verbatim(String),
}

impl From<&'static Message> for Text {
    fn from(message: &'static Message) -> Self {
        Self::Message(message)
    }
}
impl From<Error> for Text {
    fn from(error: Error) -> Self {
        Self::Error(error)
    }
}

/// The language on screen, which every view reads the same way it reads its palette.
pub fn of(context: &egui::Context) -> Arc<Locale> {
    context
        .data(|data| data.get_temp(egui::Id::unique("huda-locale")))
        .unwrap_or_default()
}

pub fn show(context: &egui::Context, locale: Locale) {
    context.data_mut(|data| data.insert_temp(egui::Id::unique("huda-locale"), Arc::new(locale)));
    context.request_repaint();
}
