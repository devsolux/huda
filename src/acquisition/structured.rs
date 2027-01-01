//! Structured interpretation lives here, not in the network adapter or expansion controller.
use super::admission::{Capture, ExtractedData, StructuredAssertion};
use super::providers::{PropertyMetadata, wikimedia::external_id};
use crate::error::{Error, Result};
use crate::relation::*;
use serde_json::Value;
use std::collections::BTreeMap;

/// The datatype of a statement whose rank, qualifiers and value kind Huda maps. Preferred and
/// deprecated ranks, qualifiers and unknown or no value must stay attributed proposals until
/// their semantics are qualified.
fn plain_datatype(statement: &Value) -> Option<&str> {
    let unqualified = statement
        .get("qualifiers")
        .is_none_or(|v| v.as_object().is_some_and(|q| q.is_empty()));
    let snak = statement.get("mainsnak")?;
    (statement.get("rank")?.as_str()? == "normal"
        && unqualified
        && snak.get("snaktype")?.as_str()? == "value")
        .then(|| snak.get("datatype")?.as_str())?
}

/// The properties whose metadata is worth a read: those with a statement that can be mapped, in
/// number order, so the general ones (P31, P279, P361) come before the rest.
pub(crate) fn mappable_properties(item: &Value, limit: usize) -> Vec<String> {
    let mut pids: Vec<&String> = item
        .get("claims")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(pid, statements)| {
            external_id(pid, b'P')
                && statements.as_array().is_some_and(|statements| {
                    statements.iter().any(|statement| {
                        matches!(plain_datatype(statement), Some("wikibase-item" | "string"))
                    })
                })
        })
        .map(|(pid, _)| pid)
        .collect();
    pids.sort_by_key(|pid| (pid.len(), *pid));
    pids.into_iter().take(limit).cloned().collect()
}

/// `found_as` is the label that the search found the item by. It names an item that has no label of
/// its own in `language`, where the search shows the one of another language.
pub(crate) fn wikidata(
    capture: &Capture,
    language: &str,
    found_as: &str,
    properties: &[PropertyMetadata],
) -> Result<(ExtractedData, Vec<(String, Value)>)> {
    let item = &capture.payload;
    let qid = item
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| external_id(id, b'Q'))
        .ok_or_else(|| Error::invalid("Capture is not a Wikidata item"))?;
    let subject = item_entity(qid, label(item, language).unwrap_or(found_as));
    let subject_id = subject.id()?;
    let mut entities = BTreeMap::from([(qid.to_owned(), subject)]);
    let mut assertions = Vec::new();
    let mut proposals = Vec::new();
    let claims = item
        .get("claims")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            Error::new(
                "UNSUPPORTED_SCHEMA",
                "Wikidata claims schema is unsupported",
            )
        })?;
    // Properties with metadata go first, so the bound does not cut what can be mapped.
    let mut claims: Vec<_> = claims.iter().collect();
    claims.sort_by_key(|(pid, _)| !properties.iter().any(|p| p.pid == **pid));
    for (pid, statements) in claims.into_iter().take(128) {
        let Some(statements) = statements.as_array() else {
            continue;
        };
        for statement in statements.iter().take(128) {
            if assertions.len() + proposals.len() >= 1000 {
                return Err(Error::new(
                    "LIMIT_EXCEEDED",
                    "Wikidata statement bound exceeded; no partial enumeration is attested",
                ));
            }
            let mapped = (|| -> Option<StructuredAssertion> {
                let property = properties.iter().find(|p| p.pid == *pid)?;
                if plain_datatype(statement)? != property.datatype {
                    return None;
                }
                let snak = statement.get("mainsnak")?;
                if snak.get("property")?.as_str()? != pid {
                    return None;
                }
                let raw = snak.get("datavalue")?.get("value")?;
                let value = match property.datatype.as_str() {
                    "wikibase-item" => {
                        let id = raw.get("id")?.as_str()?;
                        if !external_id(id, b'Q') || raw.get("entity-type")?.as_str()? != "item" {
                            return None;
                        }
                        let entity = item_entity(id, id);
                        let entity_id = entity.id().ok()?;
                        entities.entry(id.into()).or_insert(entity);
                        RoleValue::Entity { entity_id }
                    }
                    "string" => {
                        let value = raw.as_str()?;
                        // The literal bound itself: a longer value is skipped, not a whole-item
                        // failure at publication.
                        if value.len() > 4096 {
                            return None;
                        }
                        RoleValue::Literal {
                            literal: Literal::String(value.into()),
                        }
                    }
                    _ => return None,
                };
                let guid = statement.get("id")?.as_str()?;
                // Older statements spell the item in lowercase: `q42$…`.
                if !guid
                    .split_once('$')
                    .is_some_and(|(item, _)| item.eq_ignore_ascii_case(qid))
                    || guid.len() > 256
                {
                    return None;
                }
                Some(StructuredAssertion {
                    anchor: format!("{qid}/{pid}/{guid}"),
                    relation: RelationInput {
                        relation_type: format!("wikidata:{pid}@1"),
                        roles: BTreeMap::from([
                            (
                                "subject".into(),
                                vec![RoleValue::Entity {
                                    entity_id: subject_id.clone(),
                                }],
                            ),
                            ("value".into(), vec![value]),
                        ]),
                        qualifiers: BTreeMap::new(),
                        polarity: Polarity::Positive,
                        modality: Modality::Asserted,
                        condition: crate::relation::condition::Condition::True,
                        valid_time: None,
                    },
                    evidence: Vec::new(),
                    epistemic_kind: EpistemicKind::Extracted,
                })
            })();
            match mapped {
                Some(assertion) => assertions.push(assertion),
                None => proposals.push((
                    "unsupported_or_unqualified_wikidata_statement".into(),
                    statement.clone(),
                )),
            }
        }
    }
    let data = ExtractedData {
        entities: entities.into_values().collect(),
        assertions,
    };
    data.validate_bounds()?;
    Ok((data, proposals))
}
fn label<'a>(item: &'a Value, language: &str) -> Option<&'a str> {
    item.get("labels")?.get(language)?.get("value")?.as_str()
}
fn item_entity(qid: &str, name: &str) -> EntityInput {
    EntityInput {
        namespace: "wikidata".into(),
        kind: "wikidata_item".into(),
        canonical_key: qid.into(),
        name: name.into(),
        aliases: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn statement(pid: &str, datatype: &str, value: Value, guid: &str) -> Value {
        json!({
            "id": guid, "rank": "normal",
            "mainsnak": {
                "snaktype": "value", "property": pid, "datatype": datatype,
                "datavalue": {"value": value}
            }
        })
    }

    /// An item with many identifiers, which sort before `P31` as text.
    fn item() -> Value {
        let mut claims = serde_json::Map::new();
        for number in 1000..1200 {
            let pid = format!("P{number}");
            let value = statement(&pid, "external-id", json!("x"), "Q60$1");
            claims.insert(pid, json!([value]));
        }
        let city = json!({"entity-type": "item", "id": "Q515"});
        claims.insert(
            "P31".into(),
            json!([statement("P31", "wikibase-item", city, "q60$5083E43C")]),
        );
        let mut qualified = statement("P17", "string", json!("x"), "Q60$2");
        qualified["qualifiers"] = json!({"P580": []});
        claims.insert("P17".into(), json!([qualified]));
        json!({"id": "Q60", "labels": {"en": {"value": "New York City"}}, "claims": claims})
    }

    #[test]
    fn only_properties_that_can_be_mapped_are_read() {
        assert_eq!(mappable_properties(&item(), 16), ["P31"]);
        let mut item = item();
        for pid in ["P279", "P1", "P1999"] {
            item["claims"][pid] = json!([statement(pid, "string", json!("x"), "Q60$3")]);
        }
        assert_eq!(
            mappable_properties(&item, 4),
            ["P1", "P31", "P279", "P1999"]
        );
        assert_eq!(mappable_properties(&item, 2), ["P1", "P31"]);
        assert!(mappable_properties(&json!({}), 16).is_empty());
    }

    #[test]
    fn a_lowercase_statement_id_past_the_property_bound_is_mapped() {
        let capture = Capture::local("1".into(), item()).unwrap();
        let property = PropertyMetadata {
            pid: "P31".into(),
            datatype: "wikibase-item".into(),
            revision: 1,
            label: "instance of".into(),
            sha256: "0".repeat(64),
        };
        let (data, proposals) = wikidata(&capture, "en", "New York City", &[property]).unwrap();
        assert_eq!(data.assertions.len(), 1);
        assert_eq!(data.assertions[0].anchor, "Q60/P31/q60$5083E43C");
        assert_eq!(proposals.len(), 127);
    }

    #[test]
    fn an_item_without_a_label_in_the_language_has_the_name_it_was_found_by() {
        let capture = Capture::local("1".into(), item()).unwrap();
        for (language, name) in [("en", "New York City"), ("tr", "New York")] {
            let (data, _) = wikidata(&capture, language, "New York", &[]).unwrap();
            assert_eq!(data.entities[0].canonical_key, "Q60");
            assert_eq!(data.entities[0].name, name);
        }
    }

    #[test]
    fn a_statement_id_of_another_item_is_refused() {
        let mut item = item();
        item["claims"]["P31"][0]["id"] = json!("Q6$1");
        let capture = Capture::local("1".into(), item).unwrap();
        let property = PropertyMetadata {
            pid: "P31".into(),
            datatype: "wikibase-item".into(),
            revision: 1,
            label: "instance of".into(),
            sha256: "0".repeat(64),
        };
        assert!(
            wikidata(&capture, "en", "New York City", &[property])
                .unwrap()
                .0
                .assertions
                .is_empty()
        );
    }
}
