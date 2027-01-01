use super::messages::{self as m, KNOWN, NAMED};
use super::*;
use crate::results::sentence;
use huda::relation::{Modality, PublicationStatus, registry::starter_types};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::Path;

/// The five that are files; English is the code they are checked against.
const FILES: [(Language, &str); 5] = [
    (Language::German, include_str!("de.json")),
    (Language::Turkish, include_str!("tr.json")),
    (Language::Spanish, include_str!("es.json")),
    (Language::French, include_str!("fr.json")),
    (Language::Arabic, include_str!("ar.json")),
];

fn tags(tags: &[&str]) -> Vec<String> {
    tags.iter().map(|tag| (*tag).to_owned()).collect()
}

thread_local! {
    static SYSTEM: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Stands in for the system's language settings, which a test must not change.
fn system() -> Vec<String> {
    SYSTEM.with_borrow(Clone::clone)
}

fn system_prefers(preferred: &[&str]) {
    SYSTEM.set(tags(preferred));
}

fn profile() -> (tempfile::TempDir, Profile) {
    let folder = tempfile::tempdir().unwrap();
    let profile = Profile::new(folder.path().join("profile")).unwrap();
    (folder, profile)
}

fn every_message() -> impl Iterator<Item = &'static Message> {
    NAMED.iter().copied().chain(KNOWN)
}

fn placeholders(text: &str) -> BTreeSet<&str> {
    let mut names = BTreeSet::new();
    let mut rest = text;
    while let Some((_, name, after)) = placeholder(rest) {
        names.insert(name);
        rest = after;
    }
    names
}

fn texts(translation: &Translation) -> Vec<&str> {
    match translation {
        Translation::Text(text) => vec![text],
        Translation::Counted(forms) => forms.values().map(String::as_str).collect(),
    }
}

#[test]
fn automatic_takes_the_first_language_of_the_system_that_huda_has() {
    for (preferred, language) in [
        (&["it-IT", "de-AT", "fr-FR"][..], Language::German),
        (&["es-MX"], Language::Spanish),
        (&["ar-EG"], Language::Arabic),
        (&["tr"], Language::Turkish),
        (&["FR-ca"], Language::French),
        (&["de-Latn-CH"], Language::German),
        (&["en-GB", "de-DE"], Language::English),
        (&["", "!!", "x", "C", "de_", "tr-TR"], Language::Turkish),
        (&["deu-DE", "it-IT", "zh-Hans-CN"], Language::English),
        (&[], Language::English),
    ] {
        assert_eq!(resolve(None, &tags(preferred)), language, "{preferred:?}");
    }
    assert!(Language::Arabic.is_rtl());
    for language in Language::ALL {
        assert_eq!(language.is_rtl(), language == Language::Arabic);
        assert_eq!(Language::from_id(language.id()), Some(language));
        let other = tags(&["it-IT", "de-DE", "ar-EG"]);
        assert_eq!(resolve(Some(language), &other), language, "a choice wins");
    }
}

#[test]
fn a_saved_value_huda_does_not_know_or_cannot_read_is_automatic() {
    system_prefers(&["tr-TR"]);
    let (_folder, profile) = profile();
    for saved in ["klingon", "", "Deutsch", "de-DE", "{\"language\":\"de\"}"] {
        profile.set_desktop_language(Some(saved)).unwrap();
        let languages = Languages::load(Some(&profile), system);
        assert_eq!(languages.choice(), None, "{saved:?}");
        assert_eq!(languages.locale().language(), Language::Turkish);
        assert_eq!(
            profile.desktop_language().unwrap().as_deref(),
            Some(saved),
            "reading a setting never rewrites it"
        );
    }
    profile.set_desktop_language(None).unwrap();
    std::fs::create_dir(profile.directory().join("desktop.language")).unwrap();
    assert!(profile.desktop_language().is_err());
    let languages = Languages::load(Some(&profile), system);
    assert_eq!(languages.choice(), None);
    assert_eq!(languages.locale().language(), Language::Turkish);
}

#[test]
fn a_detected_language_is_never_saved_as_a_choice() {
    system_prefers(&["de-DE"]);
    let (_folder, profile) = profile();
    let mut languages = Languages::load(Some(&profile), system);
    assert_eq!(languages.locale().language(), Language::German);
    system_prefers(&["fr-FR", "de-DE"]);
    assert!(languages.refresh(), "a change of the system is noticed");
    assert!(!languages.refresh(), "and noticed once");
    assert_eq!(languages.locale().language(), Language::French);
    assert_eq!(profile.desktop_language().unwrap(), None);
}

#[test]
fn a_choice_survives_a_restart_and_a_change_of_the_system() {
    system_prefers(&["de-DE"]);
    let (_folder, profile) = profile();
    let mut languages = Languages::load(Some(&profile), system);
    languages.choose(&profile, Some(Language::English)).unwrap();
    let mut languages = Languages::load(Some(&profile), system);
    assert_eq!(languages.choice(), Some(Language::English));
    assert_eq!(languages.locale().language(), Language::English);

    languages.choose(&profile, Some(Language::French)).unwrap();
    let mut languages = Languages::load(Some(&profile), system);
    system_prefers(&["tr-TR"]);
    assert!(languages.refresh());
    assert_eq!(languages.locale().language(), Language::French);

    languages.choose(&profile, None).unwrap();
    assert_eq!(languages.locale().language(), Language::Turkish);
    let languages = Languages::load(Some(&profile), system);
    assert_eq!(languages.choice(), None, "Automatic stays Automatic");
    assert_eq!(languages.locale().language(), Language::Turkish);
}

#[test]
fn choosing_automatic_reads_the_system_at_that_moment() {
    system_prefers(&["de-DE"]);
    let (_folder, profile) = profile();
    let mut languages = Languages::load(Some(&profile), system);
    languages.choose(&profile, Some(Language::Arabic)).unwrap();
    system_prefers(&["tr-TR"]);
    languages.choose(&profile, None).unwrap();
    assert_eq!(languages.locale().language(), Language::Turkish);
}

#[test]
fn a_choice_that_cannot_be_saved_still_applies_and_says_so() {
    system_prefers(&["en-US"]);
    let (_folder, profile) = profile();
    std::fs::create_dir(profile.directory().join("desktop.language")).unwrap();
    let mut languages = Languages::load(Some(&profile), system);
    assert!(languages.choose(&profile, Some(Language::Arabic)).is_err());
    assert_eq!(languages.locale().language(), Language::Arabic);
    assert!(languages.choose(&profile, None).is_err());
    assert_eq!(languages.locale().language(), Language::English);
}

#[test]
fn every_language_names_itself() {
    let names = Language::ALL.map(Language::native_name);
    assert_eq!(
        names,
        [
            "English",
            "Deutsch",
            "Türkçe",
            "Español (España)",
            "Français",
            "العربية"
        ]
    );
}

#[test]
fn every_catalog_has_every_message_and_no_other() {
    let ids: BTreeSet<&str> = every_message().map(|message| message.id).collect();
    assert_eq!(ids.len(), every_message().count(), "an id is used twice");
    for (language, file) in FILES {
        let catalog: Catalog = serde_json::from_str(file).unwrap();
        let translated: BTreeSet<&str> = catalog.keys().map(String::as_str).collect();
        let missing: Vec<_> = ids.difference(&translated).collect();
        assert!(missing.is_empty(), "{language:?} has no {missing:?}");
        let unknown: Vec<_> = translated.difference(&ids).collect();
        assert!(unknown.is_empty(), "{language:?} has unknown {unknown:?}");
        let keys = file.lines().filter(|line| line.starts_with("  \""));
        assert_eq!(keys.count(), ids.len(), "{language:?} repeats a message");
        for (id, translation) in &catalog {
            for text in texts(translation) {
                assert!(!text.trim().is_empty(), "{language:?} {id} is empty");
                let separates = id == m::LIST_SEPARATOR.id;
                assert_eq!(
                    text.trim() == text,
                    !separates,
                    "{language:?} {id}: {text:?}"
                );
            }
        }
    }
}

#[test]
fn a_translation_has_the_placeholders_of_its_english() {
    for (language, _) in FILES {
        let catalog = language.catalog();
        for message in every_message() {
            let english = placeholders(message.english[message.english.len() - 1]);
            match &catalog[message.id] {
                Translation::Text(text) => {
                    assert_eq!(message.english.len(), 1, "{language:?} {}", message.id);
                    assert_eq!(placeholders(text), english, "{language:?} {}", message.id);
                }
                Translation::Counted(forms) => {
                    assert_eq!(message.english.len(), 2, "{language:?} {}", message.id);
                    for (category, text) in forms {
                        let mut names = placeholders(text);
                        // "One relation" and "two relations" can be words of their own.
                        if matches!(category.as_str(), "zero" | "one" | "two") {
                            names.insert("count");
                        }
                        assert_eq!(names, english, "{language:?} {} {category}", message.id);
                    }
                }
            }
        }
    }
}

#[test]
fn a_counted_message_has_the_plural_forms_its_language_needs() {
    for (language, _) in FILES {
        let tag = Tag::try_from_str(language.id()).unwrap();
        let rules = PluralRules::try_new_cardinal((&tag).into()).unwrap();
        let needed: BTreeSet<&str> = rules.categories().map(category_name).collect();
        for (id, translation) in language.catalog() {
            if let Translation::Counted(forms) = translation {
                let forms: BTreeSet<&str> = forms.keys().map(String::as_str).collect();
                assert_eq!(forms, needed, "{language:?} {id}");
            }
        }
    }
}

#[test]
fn a_count_reads_right_in_every_language() {
    let arabic = Locale::new(Language::Arabic, &tags(&["ar-AE"]));
    for (count, text) in [
        (0, "لا علاقات"),
        (1, "علاقة واحدة"),
        (2, "علاقتان"),
        (3, "3 علاقات"),
        (11, "11 علاقةً"),
        (100, "100 علاقة"),
        (103, "103 علاقات"),
    ] {
        assert_eq!(arabic.count(&m::RELATIONS, count, &[]), text);
    }
    for (language, one, many) in [
        (Language::English, "1 relation", "1,234 relations"),
        (Language::German, "1 Beziehung", "1.234 Beziehungen"),
        (Language::Turkish, "1 ilişki", "1.234 ilişki"),
        (Language::Spanish, "1 relación", "1234 relaciones"),
        (Language::French, "1 relation", "1\u{202f}234 relations"),
    ] {
        let locale = Locale::new(language, &[]);
        assert_eq!(locale.count(&m::RELATIONS, 1, &[]), one);
        assert_eq!(locale.count(&m::RELATIONS, 1234, &[]), many);
    }
    let french = Locale::new(Language::French, &[]);
    assert_eq!(french.count(&m::RELATIONS, 0, &[]), "0 relation");
}

#[test]
fn digits_follow_the_persons_region() {
    let number =
        |language, preferred: &[&str]| Locale::new(language, &tags(preferred)).number(12_345);
    assert_eq!(number(Language::Arabic, &["ar-EG"]), "١٢٬٣٤٥");
    assert_eq!(number(Language::Arabic, &["ar-AE"]), "12,345");
    assert_eq!(number(Language::German, &["de-DE"]), "12.345");
    assert_ne!(number(Language::German, &["de-CH"]), "12.345");
    assert_eq!(number(Language::Spanish, &["es-MX"]), "12.345");
    assert_eq!(number(Language::English, &["de-DE", "en-US"]), "12,345");
}

/// Huda speaks to one person: `du` in German, `sen` in Turkish, `tú` in Spanish; French says
/// `vous`.
#[test]
fn every_language_keeps_its_form_of_address() {
    let words = |text: &str| -> Vec<String> {
        text.split(|c: char| !c.is_alphabetic())
            .map(str::to_owned)
            .collect()
    };
    let refuses = |language: Language, refused: &dyn Fn(&str) -> bool| {
        for (id, translation) in language.catalog() {
            for text in texts(&translation) {
                for word in words(text) {
                    assert!(!refused(&word), "{language:?} {id}: {word:?} in {text:?}");
                }
            }
        }
    };
    refuses(Language::German, &|word| {
        word == "Sie"
            || word == "Ihnen"
            || word
                .strip_prefix("Ihr")
                .is_some_and(|end| ["", "e", "em", "en", "er", "es"].contains(&end))
    });
    refuses(Language::Turkish, &|word| {
        let word = word.to_lowercase();
        let formal = ["siz", "size", "sizi", "sizin", "sizden", "sizde"].contains(&word.as_str());
        let plural_order = ["ın", "in", "un", "ün"].iter().any(|end| {
            word.strip_suffix(end)
                .is_some_and(|verb| ["seç", "yap", "aç", "gir", "bul"].contains(&verb))
        });
        formal || plural_order || word.ends_with("ınız") || word.ends_with("iniz")
    });
    refuses(Language::Spanish, &|word| {
        let word = word.to_lowercase();
        ["usted", "ustedes", "vosotros", "vos", "vuestro", "vuestra"].contains(&word.as_str())
    });
    refuses(Language::French, &|word| {
        let word = word.to_lowercase();
        ["tu", "toi", "ton", "ta", "tes", "te"].contains(&word.as_str())
    });
}

#[test]
fn a_message_missing_in_arabic_reads_in_english_and_nothing_else_changes() {
    system_prefers(&["en-US"]);
    let (_folder, profile) = profile();
    let mut languages = Languages::load(Some(&profile), system);
    languages.choose(&profile, Some(Language::Arabic)).unwrap();
    let mut locale = languages.locale();
    for id in [m::SETTINGS_TITLE.id, m::RELATIONS.id, m::CLIENT_USED.id] {
        locale.catalog.remove(id).unwrap();
    }
    assert_eq!(locale.get(&m::SETTINGS_TITLE), "Settings");
    assert_eq!(
        locale.count(&m::RELATIONS, 1, &[]),
        "1 relation".replace('1', &locale.number(1))
    );
    let used = locale.with(&m::CLIENT_USED, &[("when", locale.get(&m::TIME_NOW))]);
    assert_eq!(used, "Last used \u{2068}الآن\u{2069}.");
    assert_eq!(locale.get(&m::ASK_TITLE), "اسأل Huda", "the rest stays");
    assert!(locale.is_rtl());
    assert_eq!(languages.choice(), Some(Language::Arabic));
    assert_eq!(profile.desktop_language().unwrap().as_deref(), Some("ar"));
}

#[test]
fn a_value_keeps_its_own_direction_and_is_never_read_as_a_placeholder() {
    let arabic = Locale::new(Language::Arabic, &[]);
    let path = [("file", "/Users/a b/{client}.json"), ("client", "Cursor")];
    let text = arabic.with(&m::CONNECT_BY_COMMAND, &path);
    assert!(text.contains("\u{2068}/Users/a b/{client}.json\u{2069}"));
    assert!(text.contains("\u{2068}Cursor\u{2069}"));
    let english = Locale::default();
    let text = english.with(&m::CONNECT_BY_COMMAND, &path);
    assert_eq!(
        text,
        "Huda runs this command of Cursor, which changes /Users/a b/{client}.json."
    );
    assert!(
        english
            .with(&m::GRAPH_VALUE_SPOKEN, &[("name", "قيمة")])
            .contains("\u{2068}قيمة\u{2069}")
    );
}

#[test]
fn an_error_keeps_its_code_and_says_why_in_the_language_on_screen() {
    let german = Locale::new(Language::German, &[]);
    let known = Error::new("AUTH_REQUIRED", "Valid credentials are required");
    assert_eq!(
        german.error(&known),
        "AUTH_REQUIRED: Gültige Zugangsdaten sind erforderlich"
    );
    let unknown = Error::new("LIMIT_EXCEEDED", "Too many roles");
    assert_eq!(
        german.error(&unknown),
        "LIMIT_EXCEEDED: Eine Grenze ist erreicht. Meldung von Huda auf Englisch: Too many roles"
    );
    assert_eq!(
        Locale::default().error(&unknown),
        "LIMIT_EXCEEDED: Too many roles"
    );
}

/// The words of Huda's own code, with a sentence that is split over lines joined again.
fn code() -> String {
    fn read(folder: &Path, code: &mut String) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() && !path.ends_with("i18n") {
                read(&path, code);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let mut lines = std::fs::read_to_string(&path).unwrap();
                while let Some(split) = lines.find("\\\n") {
                    let next = lines[split + 2..].trim_start().len();
                    lines.replace_range(split..lines.len() - next, "");
                }
                code.push_str(&lines);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut code = String::new();
    read(&root.join("src"), &mut code);
    read(&root.join("desktop"), &mut code);
    code
}

/// A sentence reworded in the library would otherwise lose its translations without a word.
#[test]
fn every_text_found_by_its_words_is_still_what_huda_says() {
    let mut vocabulary = BTreeSet::from([huda::DESCRIPTION.to_owned(), sentence("no_assertion")]);
    for known in starter_types() {
        vocabulary.insert(sentence(known.name.trim_prefix("core:")));
        vocabulary.extend(known.roles.keys().map(|role| sentence(role)));
    }
    let mut word = |value: serde_json::Value| vocabulary.insert(sentence(value.as_str().unwrap()));
    for modality in [
        Modality::Planned,
        Modality::Possible,
        Modality::Counterfactual,
        Modality::Quoted,
    ] {
        word(serde_json::to_value(modality).unwrap());
    }
    for status in [
        PublicationStatus::Active,
        PublicationStatus::Proposed,
        PublicationStatus::Withdrawn,
        PublicationStatus::Rejected,
        PublicationStatus::Superseded,
    ] {
        word(serde_json::to_value(status).unwrap());
    }
    for setup in [
        crate::Setup::Initialize,
        crate::Setup::Restore,
        crate::Setup::Upgrade,
    ] {
        vocabulary.insert(crate::helper_error(b"", setup).message);
    }
    let known: BTreeSet<String> = KNOWN
        .iter()
        .map(|message| message.english[0].to_owned())
        .collect();
    let untranslated: Vec<_> = vocabulary.difference(&known).collect();
    assert!(untranslated.is_empty(), "no translation: {untranslated:?}");
    let code = code();
    for text in known.difference(&vocabulary) {
        assert!(code.contains(text), "Huda no longer says {text:?}");
    }
}
