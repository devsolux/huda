//! Native Rust qualification tests for the relation authority.
use super::condition::{Condition, Fact, Truth};
use super::query::{GoalSpec, RelationRequest};
use super::*;
use crate::acquisition::admission::*;
use crate::answer::{
    self, AnswerStatus, AskRequest,
    llm::{LocalLlm, ModelUse, UnavailableModel},
};
use crate::error::Result;
use crate::runtime::Profile;
use crate::storage::Store;
use serde_json::{Value, json};
use std::collections::BTreeMap;

struct Fixture {
    _directory: tempfile::TempDir,
    store: Store,
    caller: Caller,
    relation: RelationInput,
}
impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let profile = Profile::new(directory.path().join("profile")).unwrap();
        let mut store = Store::open(profile).unwrap();
        store
            .bootstrap_credentials(&"a".repeat(64), &"b".repeat(64))
            .unwrap();
        let caller = store.authenticate(&"a".repeat(64)).unwrap();
        let epoch = store.epochs().unwrap().policy;
        let mut ids = Vec::new();
        for (key, name) in [("project-a", "Project A"), ("service-b", "Service B")] {
            let entity = EntityInput {
                namespace: "demo".into(),
                kind: "concept".into(),
                canonical_key: key.into(),
                name: name.into(),
                aliases: vec![],
            };
            ids.push(
                store
                    .upsert_entity(
                        &caller,
                        EntityRequest {
                            entity,
                            scope: "local".into(),
                            expected_policy_epoch: epoch,
                        },
                    )
                    .unwrap(),
            );
        }
        let relation = RelationInput {
            relation_type: "core:DEPENDS_ON@1".into(),
            roles: BTreeMap::from([
                (
                    "dependent".into(),
                    vec![RoleValue::Entity {
                        entity_id: ids[0].clone(),
                    }],
                ),
                (
                    "dependency".into(),
                    vec![RoleValue::Entity {
                        entity_id: ids[1].clone(),
                    }],
                ),
            ]),
            qualifiers: BTreeMap::from([(
                "environment".into(),
                Literal::String("production".into()),
            )]),
            polarity: Polarity::Positive,
            modality: Modality::Asserted,
            condition: Condition::True,
            valid_time: None,
        };
        Self {
            _directory: directory,
            store,
            caller,
            relation,
        }
    }
    fn request(&self, key: &str) -> AssertRequest {
        AssertRequest {
            relation: self.relation.clone(),
            scope: "local".into(),
            idempotency_key: key.into(),
            evidence: vec![],
            epistemic_kind: EpistemicKind::Asserted,
            expected_policy_epoch: self.store.epochs().unwrap().policy,
        }
    }
    fn admit(&mut self, active: bool) {
        let policy = SourcePolicy {
            source_key: "source-json".into(),
            scope: "local".into(),
            allowed_actors: ["owner".into()].into(),
            allowed_types: ["core:DEPENDS_ON@1".into()].into(),
            entity_namespaces: ["demo".into()].into(),
            auto_admit_structured: active,
            auto_admit_semantic: false,
        };
        let epoch = self.store.epochs().unwrap().policy;
        self.store
            .admit_source(
                &self.caller,
                AdmitSourceRequest {
                    policy,
                    expected_policy_epoch: epoch,
                },
            )
            .unwrap();
    }
    fn batch(
        &self,
        revision: &str,
        generation: u64,
        complete: bool,
        data: ExtractedData,
    ) -> SourceBatch {
        SourceBatch {
            source_key: "source-json".into(),
            expected_generation: generation,
            scope_key: "facet".into(),
            complete,
            extractor_digest: "json-test-v1".into(),
            origin_kind: "structured_import".into(),
            semantic: false,
            capture: Capture::local(revision.into(), serde_json::to_value(&data).unwrap()).unwrap(),
            data,
            request_key: format!("test-{revision}"),
            policy_epoch: self.store.epochs().unwrap().policy,
            job_id: None,
            provider_properties: vec![],
            raw_proposals: vec![],
        }
    }
    fn data(&self) -> ExtractedData {
        ExtractedData {
            entities: vec![],
            assertions: vec![StructuredAssertion {
                anchor: "statement".into(),
                relation: self.relation.clone(),
                evidence: vec![],
                epistemic_kind: EpistemicKind::Asserted,
            }],
        }
    }
    fn goal(&mut self) -> GoalSpec {
        let request: AskRequest = serde_json::from_value(
            json!({"question":"What does Project A depend on in production?"}),
        )
        .unwrap();
        let entities = self.store.visible_entities(&self.caller).unwrap();
        let types = self.store.list_types(&self.caller).unwrap();
        answer::understand(&request, &entities, &types, &UnavailableModel)
            .unwrap()
            .goal
    }
}

#[test]
fn no_evidence_manual_json_withdrawal_gold() {
    let mut f = Fixture::new();
    let request = f.request("manual");
    let manual = f.store.assert_relation(&f.caller, request).unwrap();
    f.admit(true);
    let batch = f.batch("1", 0, true, f.data());
    let imported = f.store.publish_source(&f.caller, batch).unwrap();
    assert_eq!(manual.relation_id, imported.published[0].relation_id);
    let view = f
        .store
        .get_relation(
            &f.caller,
            RelationRequest {
                relation_id: manual.relation_id.clone(),
                tx_as_of: None,
            },
        )
        .unwrap();
    assert_eq!(view.assertions.len(), 2);
    assert!(view.assertions.iter().all(|a| a.evidence_refs.is_empty()));
    let epoch = f.store.epochs().unwrap().policy;
    f.store
        .withdraw_source(
            &f.caller,
            WithdrawSourceRequest {
                source_key: "source-json".into(),
                expected_generation: 1,
                expected_policy_epoch: epoch,
            },
        )
        .unwrap();
    let view = f
        .store
        .get_relation(
            &f.caller,
            RelationRequest {
                relation_id: manual.relation_id.clone(),
                tx_as_of: None,
            },
        )
        .unwrap();
    assert_eq!(view.assertions.len(), 1);
    assert_eq!(view.assertions[0].assertion_id, manual.assertion_id);
    assert!(view.assertions[0].origin.source_key.is_none());
    assert!(
        f.store
            .history(&f.caller, &manual.relation_id)
            .unwrap()
            .len()
            >= 3
    );
}
#[test]
fn partial_refresh_does_not_withdraw_but_complete_scope_can() {
    let mut f = Fixture::new();
    f.admit(true);
    let first = f.batch("1", 0, true, f.data());
    let imported = f.store.publish_source(&f.caller, first).unwrap();
    let id = imported.published[0].relation_id.clone();
    let partial = f.batch("2", 1, false, ExtractedData::default());
    assert!(
        f.store
            .publish_source(&f.caller, partial)
            .unwrap()
            .withdrawn_assertion_ids
            .is_empty()
    );
    let view = f
        .store
        .get_relation(
            &f.caller,
            RelationRequest {
                relation_id: id.clone(),
                tx_as_of: None,
            },
        )
        .unwrap();
    assert_eq!(view.assertions.len(), 1);
    assert!(view.assertions[0].stale);
    let complete = f.batch("3", 2, true, ExtractedData::default());
    assert_eq!(
        f.store
            .publish_source(&f.caller, complete)
            .unwrap()
            .withdrawn_assertion_ids
            .len(),
        1
    );
    assert_eq!(
        f.store
            .get_relation(
                &f.caller,
                RelationRequest {
                    relation_id: id,
                    tx_as_of: None
                }
            )
            .unwrap_err()
            .code,
        "NOT_FOUND"
    );
}
#[test]
fn disabling_auto_admission_does_not_downgrade_accepted_head() {
    let mut f = Fixture::new();
    f.admit(true);
    let batch = f.batch("1", 0, true, f.data());
    let first = f.store.publish_source(&f.caller, batch).unwrap();
    f.admit(false);
    let batch = f.batch("2", 1, true, f.data());
    let result = f.store.publish_source(&f.caller, batch).unwrap();
    assert_eq!(result.proposal_ids.len(), 1);
    assert!(result.withdrawn_assertion_ids.is_empty());
    let view = f
        .store
        .get_relation(
            &f.caller,
            RelationRequest {
                relation_id: first.published[0].relation_id.clone(),
                tx_as_of: None,
            },
        )
        .unwrap();
    assert_eq!(
        view.assertions[0].publication_status,
        PublicationStatus::Active
    );
}
#[test]
fn idempotency_does_not_create_history_versions() {
    let mut f = Fixture::new();
    let request = f.request("once");
    let first = f.store.assert_relation(&f.caller, request.clone()).unwrap();
    let history = f.store.history(&f.caller, &first.relation_id).unwrap();
    let second = f.store.assert_relation(&f.caller, request).unwrap();
    assert_eq!(first.assertion_id, second.assertion_id);
    assert_eq!(
        history,
        f.store.history(&f.caller, &first.relation_id).unwrap()
    );
}
#[test]
fn persistent_inference_is_rejected_before_write() {
    let mut f = Fixture::new();
    let mut request = f.request("inferred");
    request.epistemic_kind = EpistemicKind::Inferred;
    assert_eq!(
        f.store
            .assert_relation(&f.caller, request)
            .unwrap_err()
            .code,
        "INFERENCE_DISABLED"
    );
    assert_eq!(
        f.store
            .conn
            .query_row("SELECT count(*) FROM relation_assertions", [], |r| r
                .get::<_, u64>(0))
            .unwrap(),
        0
    );
}
#[test]
fn stale_policy_and_source_generation_are_rejected() {
    let mut f = Fixture::new();
    let request = f.request("stale");
    f.admit(true);
    assert_eq!(
        f.store
            .assert_relation(&f.caller, request)
            .unwrap_err()
            .code,
        "POLICY_CHANGED"
    );
    let batch = f.batch("1", 99, true, f.data());
    assert_eq!(
        f.store.publish_source(&f.caller, batch).unwrap_err().code,
        "VERSION_CONFLICT"
    );
    assert_eq!(
        f.store
            .conn
            .query_row("SELECT count(*) FROM source_revisions", [], |r| r
                .get::<_, u64>(0))
            .unwrap(),
        0
    );
}
#[test]
fn empty_graph_produces_valid_unresolved_goal_without_model_or_network() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(Profile::new(directory.path().join("profile")).unwrap()).unwrap();
    store
        .bootstrap_credentials(&"a".repeat(64), &"b".repeat(64))
        .unwrap();
    let caller = store.authenticate(&"a".repeat(64)).unwrap();
    let request:AskRequest=serde_json::from_value(json!({"question":"Explain the relationships between photosynthesis, light and chlorophyll."})).unwrap();
    let goal = answer::understand(
        &request,
        &[],
        &store.list_types(&caller).unwrap(),
        &UnavailableModel,
    )
    .unwrap()
    .goal;
    assert_eq!(goal.seeds.len(), 3);
    assert!(goal.seeds.iter().all(|seed| seed.entity_id.is_none()));
    let context = store.query_goal(&caller, goal).unwrap();
    assert!(!context.goal_coverage.goal_met);
    assert!(context.relations.is_empty());
    assert!(matches!(
        answer::formulate(&context, &UnavailableModel)
            .unwrap()
            .status,
        AnswerStatus::NoRelationContext
    ));
    assert_eq!(
        store
            .conn
            .query_row("SELECT count(*) FROM jobs", [], |r| r.get::<_, u64>(0))
            .unwrap(),
        0
    );
}
struct AnswerFixture;
impl LocalLlm for AnswerFixture {
    fn available(&self) -> bool {
        true
    }
    fn generate(&self, purpose: ModelUse, _input: &Value) -> Result<Value> {
        assert!(matches!(purpose, ModelUse::Answer));
        Ok(
            json!({"answer":"Project A depends on Service B in production. [R1]","used_markers":["R1"]}),
        )
    }
}
#[test]
fn answer_contract_allows_evidence_free_context_but_does_not_fake_a_model() {
    let mut f = Fixture::new();
    let request = f.request("manual");
    f.store.assert_relation(&f.caller, request).unwrap();
    let goal = f.goal();
    let context = f.store.query_goal(&f.caller, goal).unwrap();
    assert!(context.goal_coverage.goal_met);
    assert!(matches!(
        answer::formulate(&context, &UnavailableModel)
            .unwrap()
            .status,
        AnswerStatus::ModelUnavailable
    ));
    let response = answer::formulate(&context, &AnswerFixture).unwrap();
    assert!(matches!(response.status, AnswerStatus::Answered));
    assert_eq!(response.relation_refs.len(), 1);
}
#[test]
fn conditions_are_three_valued_and_do_not_invent_absence() {
    let condition = Condition::Exists {
        key: "approved".into(),
    };
    assert_eq!(condition.evaluate(&BTreeMap::new()), Truth::Unknown);
    assert_eq!(
        condition.evaluate(&BTreeMap::from([(
            "approved".into(),
            Fact::AuthoritativelyAbsent
        )])),
        Truth::False
    );
    assert_eq!(
        condition.evaluate(&BTreeMap::from([(
            "approved".into(),
            Fact::Present(Literal::Boolean(false))
        )])),
        Truth::True
    );
}
#[test]
fn unknown_condition_cannot_meet_goal() {
    let mut f = Fixture::new();
    let mut request = f.request("conditional");
    request.relation.condition = Condition::Exists {
        key: "approval".into(),
    };
    f.store.assert_relation(&f.caller, request).unwrap();
    let goal = f.goal();
    let context = f.store.query_goal(&f.caller, goal).unwrap();
    assert!(!context.goal_coverage.goal_met);
    assert!(!context.unknowns.is_empty());
}
#[test]
fn one_profile_cannot_have_two_core_writers() {
    let f = Fixture::new();
    let second = Store::open(Profile::new(f._directory.path().join("profile")).unwrap());
    assert!(matches!(second,Err(error) if error.code=="CORE_UNAVAILABLE"));
}
#[test]
fn deterministic_question_without_seed_is_rejected_without_panicking() {
    let mut f = Fixture::new();
    let entities = f.store.visible_entities(&f.caller).unwrap();
    let types = f.store.list_types(&f.caller).unwrap();
    for question in ["How are related?", "how are related"] {
        let request: AskRequest = serde_json::from_value(json!({ "question": question })).unwrap();
        let error = answer::understand(&request, &entities, &types, &UnavailableModel).unwrap_err();
        assert_eq!(error.code, "INVALID_INPUT", "{question}");
    }
}
#[test]
fn deterministic_dependency_questions_keep_their_direction() {
    let mut f = Fixture::new();
    let entities = f.store.visible_entities(&f.caller).unwrap();
    let types = f.store.list_types(&f.caller).unwrap();
    for (question, seed_role, target_role) in [
        ("What does Project A depend on?", "dependent", "dependency"),
        (
            "What does Project A depend on in production?",
            "dependent",
            "dependency",
        ),
        ("What depends on Service B?", "dependency", "dependent"),
        (
            "Which services depend on Service B in production?",
            "dependency",
            "dependent",
        ),
    ] {
        let request: AskRequest = serde_json::from_value(json!({ "question": question })).unwrap();
        let goal = answer::understand(&request, &entities, &types, &UnavailableModel)
            .unwrap()
            .goal;
        assert_eq!(goal.seeds.len(), 1, "{question}");
        assert_eq!(
            goal.target_slots[0].predicate,
            super::query::SuccessPredicate::FilledRole {
                seed_role: seed_role.into(),
                target_role: target_role.into(),
            },
            "{question}"
        );
    }
}
#[test]
fn a_label_inside_another_is_a_seed_only_when_it_is_named_itself() {
    let mut f = Fixture::new();
    let epoch = f.store.epochs().unwrap().policy;
    for (key, name, aliases) in [
        ("django", "Django", vec![]),
        ("go", "Go", vec![]),
        ("python", "Python", vec![]),
        ("postgres", "PostgreSQL", vec!["Postgres".to_owned()]),
    ] {
        let entity = EntityInput {
            namespace: "demo".into(),
            kind: "concept".into(),
            canonical_key: key.into(),
            name: name.into(),
            aliases,
        };
        let request = EntityRequest {
            entity,
            scope: "local".into(),
            expected_policy_epoch: epoch,
        };
        f.store.upsert_entity(&f.caller, request).unwrap();
    }
    let entities = f.store.visible_entities(&f.caller).unwrap();
    let types = f.store.list_types(&f.caller).unwrap();
    for (question, labels) in [
        ("Does Django depend on Go?", vec!["Django", "Go"]),
        ("What does Django depend on?", vec!["Django"]),
        (
            "Does PostgreSQL (Postgres) use Python?",
            vec!["PostgreSQL", "Python"],
        ),
    ] {
        let request: AskRequest = serde_json::from_value(json!({ "question": question })).unwrap();
        let goal = answer::understand(&request, &entities, &types, &UnavailableModel)
            .unwrap()
            .goal;
        let seeds: Vec<_> = goal.seeds.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(seeds, labels, "{question}");
    }
}
#[test]
fn explore_discloses_entities_dropped_by_the_limit() {
    let mut f = Fixture::new();
    let request: super::query::ExploreRequest =
        serde_json::from_value(json!({ "limit": 1 })).unwrap();
    let response = f.store.explore(&f.caller, request).unwrap();
    assert_eq!(response.entities.len(), 1);
    assert!(response.truncated);
}
#[test]
fn explore_names_every_party_of_the_relations_it_returns() {
    let mut f = Fixture::new();
    f.store
        .assert_relation(&f.caller, f.request("manual"))
        .unwrap();
    for i in 0..20 {
        f.entity(&format!("other-{i}"), &format!("Other {i}"));
    }
    let request = serde_json::from_value(json!({ "limit": 1 })).unwrap();
    let response = f.store.explore(&f.caller, request).unwrap();
    assert!(response.truncated);
    for value in response.relations[0].relation.roles.values().flatten() {
        let RoleValue::Entity { entity_id } = value else {
            unreachable!()
        };
        assert!(response.entities.iter().any(|e| &e.entity_id == entity_id));
    }
}
#[test]
fn a_snapshot_tick_reads_the_same_snapshot_again() {
    let mut f = Fixture::new();
    let gone = f
        .store
        .assert_relation(&f.caller, f.request("gone"))
        .unwrap();
    let mut kept = f.request("kept");
    kept.relation.qualifiers =
        BTreeMap::from([("environment".into(), Literal::String("staging".into()))]);
    f.store.assert_relation(&f.caller, kept).unwrap();
    let epoch = f.store.epochs().unwrap().policy;
    let withdrawal = WithdrawRequest {
        assertion_id: gone.assertion_id,
        expected_version: 1,
        expected_policy_epoch: epoch,
    };
    f.store.withdraw_assertion(&f.caller, withdrawal).unwrap();
    let read_twice = |f: &mut Fixture| {
        let mut read = |input| {
            let request = serde_json::from_value(input).unwrap();
            f.store.explore(&f.caller, request).unwrap()
        };
        let now = read(json!({}));
        let again = read(json!({"tx_as_of": now.snapshot_tick}));
        let json = |response: &super::query::ExploreResponse| {
            serde_json::to_value(&response.relations).unwrap()
        };
        assert_eq!(json(&again), json(&now));
        now
    };
    // What was withdrawn does not come back when the graph is read at its own tick.
    assert_eq!(read_twice(&mut f).relations.len(), 1);

    // Nor does a capture that made an assertion stale get lost.
    f.admit(true);
    let batch = f.batch("1", 0, true, f.data());
    f.store.publish_source(&f.caller, batch).unwrap();
    let batch = f.batch("2", 1, false, ExtractedData::default());
    f.store.publish_source(&f.caller, batch).unwrap();
    let now = read_twice(&mut f);
    let mut assertions = now.relations.iter().flat_map(|r| &r.assertions);
    assert!(assertions.any(|a| a.stale));
}
#[test]
fn an_entity_reads_as_its_name_and_not_as_an_alias() {
    let mut f = Fixture::new();
    let epoch = f.store.epochs().unwrap().policy;
    let mut labels = |namespace: &str, key: &str, names: &[(&str, &[&str])]| {
        let mut id = String::new();
        for (name, aliases) in names {
            let request = EntityRequest {
                entity: EntityInput {
                    namespace: namespace.into(),
                    kind: "concept".into(),
                    canonical_key: key.into(),
                    name: (*name).into(),
                    aliases: aliases.iter().map(ToString::to_string).collect(),
                },
                scope: "local".into(),
                expected_policy_epoch: epoch,
            };
            id = f.store.upsert_entity(&f.caller, request).unwrap();
        }
        let entities = f.store.visible_entities(&f.caller).unwrap();
        let entity = entities.into_iter().find(|e| e.entity_id == id);
        entity.unwrap().labels
    };
    let states = labels("demo", "us", &[("United States", &["America", "USA"])]);
    assert_eq!(states, ["United States", "America", "USA"]);
    let rust = labels("demo", "Rust", &[("Rust", &["Ferris"])]);
    assert_eq!(rust, ["Rust", "Ferris"]);
    // An item that was only a reference is known by its ID until its label is read.
    let item = labels(
        "wikidata",
        "Q11982",
        &[("Q11982", &[]), ("photosynthesis", &[])],
    );
    assert_eq!(item, ["photosynthesis", "Q11982"]);
}
#[test]
fn a_seed_matches_in_any_case_in_every_language() {
    let mut f = Fixture::new();
    f.entity("austria", "Österreich");
    let request = f.request("manual");
    f.store.assert_relation(&f.caller, request).unwrap();
    let mut state = |question: &str| {
        let goal = f.goal_for(question);
        let context = f.store.query_goal(&f.caller, goal).unwrap();
        context.goal_coverage.slots[0].state.clone()
    };
    let related = "Explain the relationships between österreich and Project A";
    assert_eq!(state(related), super::query::CoverageState::Partial);
    f.entity("overview-1", "Übersicht");
    f.entity("overview-2", "übersicht");
    let goal = f.goal_for("What does Übersicht depend on?");
    let context = f.store.query_goal(&f.caller, goal).unwrap();
    assert_eq!(
        context.goal_coverage.slots[0].state,
        super::query::CoverageState::Ambiguous
    );
}
#[test]
fn cancelling_a_job_keeps_its_committed_source_report() {
    let mut f = Fixture::new();
    let epoch = f.store.epochs().unwrap().policy;
    let job = f
        .store
        .create_job(&f.caller, "ingest_source", "local", &json!({}), epoch)
        .unwrap();
    // The running job already published one source atomically before the user cancels it.
    f.store
        .conn
        .execute(
            "UPDATE jobs SET report_json=?2 WHERE job_id=?1",
            rusqlite::params![job.job_id, r#"{"committed_sources":["src:a"]}"#],
        )
        .unwrap();
    let cancelled = f
        .store
        .cancel_job(
            &f.caller,
            crate::acquisition::expand::CancelJobRequest {
                job_id: job.job_id.clone(),
                expected_version: job.version,
            },
        )
        .unwrap();
    assert_eq!(cancelled.state, "cancelled");
    assert_eq!(cancelled.report["stop_reason"], "cancelled");
    assert_eq!(cancelled.report["committed_sources"], json!(["src:a"]));
}
#[test]
fn interrupted_first_initialization_does_not_brick_the_profile() {
    let directory = tempfile::tempdir().unwrap();
    let profile = Profile::new(directory.path().join("profile")).unwrap();
    // A crash or full disk between reserving the file and committing the schema leaves it empty.
    assert!(profile.reserve_database().unwrap());
    assert_eq!(std::fs::metadata(profile.database()).unwrap().len(), 0);
    let store = Store::open(profile.clone()).unwrap();
    store.epochs().unwrap();
    drop(store);
    // A committed database is never mistaken for an unused reservation.
    assert!(!profile.reserve_database().unwrap());
    Store::open(profile).unwrap().epochs().unwrap();
}
#[test]
fn read_connection_is_not_a_mutation_seam() {
    let f = Fixture::new();
    let reader = f.store.open_reader().unwrap();
    assert!(
        reader
            .execute("UPDATE system_meta SET tx_tick=999", [])
            .is_err()
    );
}
#[test]
fn private_assertion_set_is_not_in_public_relation_version_or_history() {
    let mut f = Fixture::new();
    let request = f.request("public");
    let first = f.store.assert_relation(&f.caller, request).unwrap();
    let before = f
        .store
        .get_relation(
            &f.caller,
            RelationRequest {
                relation_id: first.relation_id.clone(),
                tx_as_of: None,
            },
        )
        .unwrap();
    let epoch = f.store.epochs().unwrap().policy;
    let principal = crate::runtime::auth::PrincipalRequest {
        actor: "private".into(),
        read_scopes: ["private".into()].into(),
        write_scopes: ["private".into()].into(),
        permissions: ["read".into(), "write".into()].into(),
        expected_policy_epoch: epoch,
    };
    f.store
        .add_principal(&f.caller, principal, &"c".repeat(64))
        .unwrap();
    let private = f.store.authenticate(&"c".repeat(64)).unwrap();
    let epoch = f.store.epochs().unwrap().policy;
    for (key, name) in [("project-a", "Project A"), ("service-b", "Service B")] {
        f.store
            .upsert_entity(
                &private,
                EntityRequest {
                    entity: EntityInput {
                        namespace: "demo".into(),
                        kind: "concept".into(),
                        canonical_key: key.into(),
                        name: name.into(),
                        aliases: vec![],
                    },
                    scope: "private".into(),
                    expected_policy_epoch: epoch,
                },
            )
            .unwrap();
    }
    let mut request = f.request("private");
    request.scope = "private".into();
    f.store.assert_relation(&private, request).unwrap();
    let after = f
        .store
        .get_relation(
            &f.caller,
            RelationRequest {
                relation_id: first.relation_id.clone(),
                tx_as_of: None,
            },
        )
        .unwrap();
    assert_eq!(before, after);
    assert_eq!(
        f.store
            .history(&f.caller, &first.relation_id)
            .unwrap()
            .len(),
        1
    );
}
#[test]
fn cancelled_operation_cannot_publish() {
    let mut f = Fixture::new();
    let request = f.request("cancelled");
    f.caller
        .cancelled
        .store(true, std::sync::atomic::Ordering::Release);
    assert_eq!(
        f.store
            .assert_relation(&f.caller, request)
            .unwrap_err()
            .code,
        "CANCELLED"
    );
}

#[test]
fn opposite_polarity_is_disclosed_as_a_conflict_and_blocks_goal_coverage() {
    let mut f = Fixture::new();
    f.store
        .assert_relation(&f.caller, f.request("positive"))
        .unwrap();
    let mut request = f.request("negative");
    request.relation.polarity = Polarity::Negative;
    f.store.assert_relation(&f.caller, request).unwrap();
    let goal = f.goal();
    let context = f.store.query_goal(&f.caller, goal).unwrap();
    assert_eq!(context.conflicts.len(), 1);
    assert_eq!(context.conflicts[0].state, "potential_conflict");
    assert!(!context.goal_coverage.goal_met);
    assert!(
        context
            .unknowns
            .iter()
            .any(|reason| reason.contains("negative"))
    );
}

#[test]
fn periods_that_cannot_overlap_are_no_conflict() {
    for (positive, negative, conflicts) in [
        // "True until 2000, false since 3000": the unknown end does not matter.
        ((Some(1_000), Some(2_000)), (Some(3_000), None), 0),
        ((None, Some(2_000)), (Some(2_000), None), 0),
        ((Some(1_000), None), (Some(3_000), None), 1),
        ((Some(1_000), Some(4_000)), (Some(3_000), Some(5_000)), 1),
    ] {
        let mut f = Fixture::new();
        let valid = |(start, end)| Some(ValidTime { start, end });
        let mut request = f.request("positive");
        request.relation.valid_time = valid(positive);
        f.store.assert_relation(&f.caller, request).unwrap();
        let mut request = f.request("negative");
        request.relation.polarity = Polarity::Negative;
        request.relation.valid_time = valid(negative);
        f.store.assert_relation(&f.caller, request).unwrap();
        let goal = f.goal();
        let context = f.store.query_goal(&f.caller, goal).unwrap();
        assert_eq!(
            context.conflicts.len(),
            conflicts,
            "{positive:?} {negative:?}"
        );
    }
}

#[test]
fn valid_time_outside_the_requested_instant_is_not_coverage() {
    let mut f = Fixture::new();
    let mut request = f.request("timed");
    request.relation.valid_time = Some(ValidTime {
        start: Some(1_000),
        end: Some(2_000),
    });
    f.store.assert_relation(&f.caller, request).unwrap();
    let mut goal = f.goal();
    assert!(
        f.store
            .query_goal(&f.caller, goal.clone())
            .unwrap()
            .goal_coverage
            .goal_met
    );
    goal.valid_at = Some(5_000);
    let context = f.store.query_goal(&f.caller, goal.clone()).unwrap();
    assert!(!context.goal_coverage.goal_met);
    assert!(
        context
            .unknowns
            .iter()
            .any(|reason| reason.contains("domain time"))
    );
    goal.valid_at = Some(1_500);
    assert!(
        f.store
            .query_goal(&f.caller, goal)
            .unwrap()
            .goal_coverage
            .goal_met
    );
}

#[test]
fn nary_literal_roles_are_published_and_read_back_as_typed_bindings() {
    let mut f = Fixture::new();
    let subject = f.relation.roles["dependent"][0].clone();
    let mut request = f.request("property");
    request.relation = RelationInput {
        relation_type: "core:HAS_PROPERTY@1".into(),
        roles: BTreeMap::from([
            ("subject".into(), vec![subject]),
            (
                "property".into(),
                vec![RoleValue::Literal {
                    literal: Literal::String("headcount".into()),
                }],
            ),
            (
                "value".into(),
                vec![RoleValue::Literal {
                    literal: Literal::Integer(12),
                }],
            ),
        ]),
        qualifiers: BTreeMap::new(),
        polarity: Polarity::Positive,
        modality: Modality::Asserted,
        condition: Condition::True,
        valid_time: None,
    };
    let published = f.store.assert_relation(&f.caller, request).unwrap();
    let view = f
        .store
        .get_relation(
            &f.caller,
            RelationRequest {
                relation_id: published.relation_id.clone(),
                tx_as_of: None,
            },
        )
        .unwrap();
    assert_eq!(view.relation.roles.len(), 3);
    assert_eq!(
        view.relation.roles["value"],
        vec![RoleValue::Literal {
            literal: Literal::Integer(12)
        }]
    );
    let bindings: u64 = f
        .store
        .conn
        .query_row(
            "SELECT count(*) FROM relation_role_bindings WHERE relation_id=?1",
            [&published.relation_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(bindings, 3);
    let mut wrong = f.request("wrong-type");
    wrong.relation = view.relation.clone();
    wrong.relation.roles.insert(
        "value".into(),
        vec![RoleValue::Literal {
            literal: Literal::Decimal("1.50".into()),
        }],
    );
    assert_eq!(
        f.store.assert_relation(&f.caller, wrong).unwrap_err().code,
        "INVALID_INPUT"
    );
}

#[test]
fn auto_expansion_without_independent_consent_creates_no_job_and_no_egress() {
    use crate::acquisition::providers::{OfflineRequest, ProviderPolicy, ProviderPolicyRequest};
    let Fixture {
        _directory,
        mut store,
        caller,
        ..
    } = Fixture::new();
    let epoch = store.epochs().unwrap().policy;
    store
        .set_offline(
            &caller,
            OfflineRequest {
                offline: false,
                expected_policy_epoch: epoch,
            },
        )
        .unwrap();
    // Consent exists for the term, but fetching stays independently disabled.
    let epoch = store.epochs().unwrap().policy;
    store
        .set_provider_policy(
            &caller,
            ProviderPolicyRequest {
                policy: ProviderPolicy {
                    provider_id: "wikidata".into(),
                    scope: "local".into(),
                    allowed_actors: ["owner".into()].into(),
                    languages: ["en".into()].into(),
                    approved_public_terms: ["Photosynthesis".into()].into(),
                    may_fetch: false,
                    auto_register_provider_types: false,
                    auto_admit_structured: false,
                    auto_admit_semantic: false,
                    semantic_types: Default::default(),
                    user_agent: format!("Huda/{} (test@example.invalid)", crate::VERSION),
                    ttl_seconds: 3600,
                },
                expected_policy_epoch: epoch,
            },
        )
        .unwrap();
    let app = crate::api::App::new(store, std::sync::Arc::new(UnavailableModel));
    let request: AskRequest = serde_json::from_value(
        json!({"question":"What does Photosynthesis depend on?","expansion_mode":"auto"}),
    )
    .unwrap();
    let response = app.ask(&caller, request.clone()).unwrap();
    assert!(response.expansion.is_none());
    assert!(!response.goal_coverage.goal_met);
    assert!(!response.knowledge_needs.is_empty());
    assert!(
        response
            .degraded_components
            .iter()
            .any(|d| d.starts_with("knowledge_expansion_blocked"))
    );
    // An explicit expansion request is refused before any HTTP request as well.
    let error = app
        .dispatch(
            &caller,
            "expand_knowledge",
            serde_json::to_value(&request).unwrap(),
        )
        .unwrap_err();
    assert_eq!(error.code, "POLICY_DENIED");
    let jobs: u64 = app
        .store()
        .unwrap()
        .conn
        .query_row("SELECT count(*) FROM jobs", [], |r| r.get(0))
        .unwrap();
    assert_eq!(jobs, 0);
    assert_eq!(app.running_jobs(), 0);
}

#[test]
fn a_local_entity_starts_no_item_read() {
    use crate::acquisition::{
        expand,
        providers::{OfflineRequest, ProviderPolicy, ProviderPolicyRequest},
    };
    let Fixture {
        _directory,
        mut store,
        caller,
        ..
    } = Fixture::new();
    let request = OfflineRequest {
        offline: false,
        expected_policy_epoch: store.epochs().unwrap().policy,
    };
    store.set_offline(&caller, request).unwrap();
    let policy = ProviderPolicy {
        provider_id: "wikidata".into(),
        scope: "local".into(),
        allowed_actors: ["owner".into()].into(),
        languages: ["en".into()].into(),
        approved_public_terms: ["Project A".into(), "Photosynthesis".into()].into(),
        may_fetch: true,
        auto_register_provider_types: false,
        auto_admit_structured: false,
        auto_admit_semantic: false,
        semantic_types: Default::default(),
        user_agent: format!("Huda/{} (test@example.invalid)", crate::VERSION),
        ttl_seconds: 3600,
    };
    let request = ProviderPolicyRequest {
        policy,
        expected_policy_epoch: store.epochs().unwrap().policy,
    };
    store.set_provider_policy(&caller, request).unwrap();
    let epoch = store.epochs().unwrap().policy;
    let entities = store.visible_entities(&caller).unwrap();
    let types = store.list_types(&caller).unwrap();
    let app = crate::api::App::new(store, std::sync::Arc::new(UnavailableModel));
    // Only lists the reads an expansion would make; nothing is fetched here.
    for (question, reads) in [("What does Project A depend on?", 0), ("Photosynthesis", 1)] {
        let request: AskRequest = serde_json::from_value(json!({ "question": question })).unwrap();
        let goal = answer::understand(&request, &entities, &types, &UnavailableModel)
            .unwrap()
            .goal;
        let context = app.store().unwrap().query_goal(&caller, goal).unwrap();
        assert!(!context.goal_coverage.goal_met, "{question}");
        let eligible = expand::eligible(&app, &caller, &context, epoch).unwrap();
        assert_eq!(eligible.len(), reads, "{question}");
    }
}

#[test]
fn provider_consent_stored_by_another_version_survives_an_upgrade() {
    use crate::acquisition::providers::{ProviderPolicy, ProviderPolicyRequest};
    let Fixture {
        _directory,
        mut store,
        caller,
        ..
    } = Fixture::new();
    let epoch = store.epochs().unwrap().policy;
    store
        .set_provider_policy(
            &caller,
            ProviderPolicyRequest {
                policy: ProviderPolicy {
                    provider_id: "wikidata".into(),
                    scope: "local".into(),
                    allowed_actors: ["owner".into()].into(),
                    languages: ["en".into()].into(),
                    approved_public_terms: ["Photosynthesis".into()].into(),
                    may_fetch: true,
                    auto_register_provider_types: false,
                    auto_admit_structured: false,
                    auto_admit_semantic: false,
                    semantic_types: Default::default(),
                    user_agent: format!("Huda/{} (ops@example.invalid)", crate::VERSION),
                    ttl_seconds: 3600,
                },
                expected_policy_epoch: epoch,
            },
        )
        .unwrap();
    // The row another release wrote names that release's version, which can also be a higher one.
    let mut stored = crate::VERSION;
    for other in ["0.9.0", "9.8.7"] {
        let changed = store
            .conn
            .execute(
                "UPDATE knowledge_provider_policies SET policy_json=replace(policy_json,?1,?2) WHERE provider_id='wikidata'",
                [format!("Huda/{stored} "), format!("Huda/{other} ")],
            )
            .unwrap();
        assert_eq!(changed, 1);
        stored = other;
        let status = store.provider_status(&caller).unwrap();
        let wikidata = &status["providers"][0];
        assert_eq!(wikidata["provider_id"], "wikidata");
        assert_eq!(wikidata["configured"], true);
        assert_eq!(wikidata["may_fetch"], true);
        assert_eq!(
            wikidata["policy"]["user_agent"],
            format!("Huda/{} (ops@example.invalid)", crate::VERSION)
        );
    }
}

#[test]
fn relation_type_version_spelling_does_not_split_identity() {
    let mut f = Fixture::new();
    let canonical = f
        .store
        .assert_relation(&f.caller, f.request("canonical"))
        .unwrap();
    let mut padded = f.request("padded");
    padded.relation.relation_type = "core:DEPENDS_ON@01".into();
    let padded = f.store.assert_relation(&f.caller, padded).unwrap();
    assert_eq!(padded.relation_id, canonical.relation_id);
}
#[test]
fn explore_query_keeps_matching_entities_without_relations() {
    let mut f = Fixture::new();
    let request: super::query::ExploreRequest =
        serde_json::from_value(json!({ "query": "project" })).unwrap();
    let response = f.store.explore(&f.caller, request).unwrap();
    assert!(response.relations.is_empty());
    assert_eq!(response.entities.len(), 1);
    assert!(response.entities[0].labels.iter().any(|l| l == "Project A"));
}
#[test]
fn membership_of_another_literal_type_is_unknown() {
    let condition = Condition::In {
        key: "replicas".into(),
        values: vec![Literal::Integer(5)],
    };
    let facts = |literal| BTreeMap::from([("replicas".into(), Fact::Present(literal))]);
    assert_eq!(
        condition.evaluate(&facts(Literal::Decimal("5".into()))),
        Truth::Unknown
    );
    assert_eq!(condition.evaluate(&facts(Literal::Integer(5))), Truth::True);
    assert_eq!(
        condition.evaluate(&facts(Literal::Integer(6))),
        Truth::False
    );
}
#[test]
fn amounts_in_different_units_are_not_told_apart() {
    let distance = |amount: &str, unit: &str| Literal::Quantity {
        amount: amount.into(),
        unit: unit.into(),
    };
    let facts = BTreeMap::from([("distance".into(), Fact::Present(distance("5000", "m")))]);
    let key = || "distance".to_owned();
    let (eq, neq) = (
        |value| Condition::Eq { key: key(), value }.evaluate(&facts),
        |value| Condition::Neq { key: key(), value }.evaluate(&facts),
    );
    let within = |values| {
        let key = key();
        Condition::In { key, values }.evaluate(&facts)
    };
    assert_eq!(eq(distance("5", "km")), Truth::Unknown);
    assert_eq!(neq(distance("5", "km")), Truth::Unknown);
    assert_eq!(eq(distance("5000", "m")), Truth::True);
    assert_eq!(neq(distance("5", "m")), Truth::True);
    let (near, far) = (distance("5", "km"), distance("9", "m"));
    assert_eq!(within(vec![near.clone()]), Truth::Unknown);
    assert_eq!(within(vec![far.clone(), near.clone()]), Truth::Unknown);
    assert_eq!(within(vec![near, distance("5000", "m")]), Truth::True);
    assert_eq!(within(vec![far]), Truth::False);
}
struct CompoundCitationFixture;
impl LocalLlm for CompoundCitationFixture {
    fn available(&self) -> bool {
        true
    }
    fn generate(&self, _purpose: ModelUse, _input: &Value) -> Result<Value> {
        Ok(json!({"answer":"Project A depends on Service B [R1, R99]. [R1]","used_markers":["R1"]}))
    }
}
#[test]
fn answer_validation_checks_every_marker_of_a_compound_citation() {
    let mut f = Fixture::new();
    f.store
        .assert_relation(&f.caller, f.request("manual"))
        .unwrap();
    let goal = f.goal();
    let context = f.store.query_goal(&f.caller, goal).unwrap();
    let error = answer::formulate(&context, &CompoundCitationFixture).unwrap_err();
    assert_eq!(error.code, "MODEL_OUTPUT_INVALID");
}
struct EvidenceFixture(Value);
impl LocalLlm for EvidenceFixture {
    fn available(&self) -> bool {
        true
    }
    fn generate(&self, purpose: ModelUse, _input: &Value) -> Result<Value> {
        assert!(matches!(purpose, ModelUse::Extract));
        Ok(self.0.clone())
    }
}
#[test]
fn model_extraction_cannot_attach_evidence() {
    let mut f = Fixture::new();
    let types = f.store.list_types(&f.caller).unwrap();
    let entities = f.store.visible_entities(&f.caller).unwrap();
    let assertion = StructuredAssertion {
        anchor: "a".into(),
        relation: f.relation.clone(),
        evidence: vec![Evidence {
            source_revision: "other@1".into(),
            locator: "x".into(),
            sha256: "0".repeat(64),
            approximate: false,
        }],
        epistemic_kind: EpistemicKind::Asserted,
    };
    let mut output = json!({ "assertions": [assertion] });
    let model = EvidenceFixture(output.clone());
    let error =
        crate::acquisition::text::extract(&model, "doc", "A.", &entities, &types).unwrap_err();
    assert_eq!(error.message, "Model may not attach evidence");
    // The same proposition without model-chosen evidence is accepted.
    output["assertions"][0]["evidence"] = json!([]);
    let model = EvidenceFixture(output);
    let data = crate::acquisition::text::extract(&model, "doc", "A.", &entities, &types).unwrap();
    assert_eq!(data.assertions.len(), 1);
}

impl Fixture {
    fn entity(&mut self, key: &str, name: &str) -> String {
        let epoch = self.store.epochs().unwrap().policy;
        self.store
            .upsert_entity(
                &self.caller,
                EntityRequest {
                    entity: EntityInput {
                        namespace: "demo".into(),
                        kind: "concept".into(),
                        canonical_key: key.into(),
                        name: name.into(),
                        aliases: vec![],
                    },
                    scope: "local".into(),
                    expected_policy_epoch: epoch,
                },
            )
            .unwrap()
    }
    fn dependency(&self, dependent: &str, dependency: &str, polarity: Polarity) -> RelationInput {
        let mut relation = self.relation.clone();
        relation.roles = BTreeMap::from([
            (
                "dependent".into(),
                vec![RoleValue::Entity {
                    entity_id: dependent.into(),
                }],
            ),
            (
                "dependency".into(),
                vec![RoleValue::Entity {
                    entity_id: dependency.into(),
                }],
            ),
        ]);
        relation.polarity = polarity;
        relation
    }
    fn assert_dependency(&mut self, key: &str, relation: RelationInput) {
        let mut request = self.request(key);
        request.relation = relation;
        self.store.assert_relation(&self.caller, request).unwrap();
    }
    fn goal_for(&mut self, question: &str) -> GoalSpec {
        let request: AskRequest = serde_json::from_value(json!({ "question": question })).unwrap();
        let entities = self.store.visible_entities(&self.caller).unwrap();
        let types = self.store.list_types(&self.caller).unwrap();
        answer::understand(&request, &entities, &types, &UnavailableModel)
            .unwrap()
            .goal
    }
}
#[test]
fn seeds_naming_one_entity_do_not_cover_a_typed_connection() {
    let mut f = Fixture::new();
    let request = f.request("manual");
    f.store.assert_relation(&f.caller, request).unwrap();
    let goal = f.goal_for("Explain the relationships between Project A and project-a");
    let context = f.store.query_goal(&f.caller, goal).unwrap();
    assert!(!context.goal_coverage.goal_met);
    assert_eq!(
        context.goal_coverage.slots[0].state,
        super::query::CoverageState::Partial
    );
    assert!(context.derived_paths.is_empty());
}
#[test]
fn negated_twin_of_a_mid_path_step_is_a_conflict() {
    let mut f = Fixture::new();
    let a = f.relation.roles["dependent"][0].clone();
    let b = f.relation.roles["dependency"][0].clone();
    let (RoleValue::Entity { entity_id: a }, RoleValue::Entity { entity_id: b }) = (a, b) else {
        unreachable!()
    };
    let d = f.entity("database-d", "Database D");
    let c = f.entity("cache-c", "Cache C");
    for (key, from, to, polarity) in [
        ("ab", &a, &b, Polarity::Positive),
        ("bd", &b, &d, Polarity::Positive),
        ("dc", &d, &c, Polarity::Positive),
        ("not-bd", &b, &d, Polarity::Negative),
    ] {
        let relation = f.dependency(from, to, polarity);
        f.assert_dependency(key, relation);
    }
    let goal = f.goal_for("Explain the relationships between Project A and Cache C");
    let context = f.store.query_goal(&f.caller, goal).unwrap();
    assert_eq!(context.derived_paths[0].steps.len(), 3);
    assert_eq!(context.conflicts.len(), 1);
    assert!(!context.goal_coverage.goal_met);
}
#[test]
fn hub_seed_context_is_trimmed_and_disclosed() {
    let mut f = Fixture::new();
    f.admit(true);
    let RoleValue::Entity { entity_id: hub } = f.relation.roles["dependent"][0].clone() else {
        unreachable!()
    };
    let mut data = ExtractedData::default();
    for i in 0..400 {
        let entity = EntityInput {
            namespace: "demo".into(),
            kind: "concept".into(),
            canonical_key: format!("dependency-{i}"),
            name: format!("Dependency {i} {}", "x".repeat(480)),
            aliases: vec![],
        };
        let relation = f.dependency(&hub, &entity.id().unwrap(), Polarity::Positive);
        data.assertions.push(StructuredAssertion {
            anchor: format!("hub-{i}"),
            relation,
            evidence: vec![],
            epistemic_kind: EpistemicKind::Asserted,
        });
        data.entities.push(entity);
    }
    let batch = f.batch("1", 0, true, data);
    f.store.publish_source(&f.caller, batch).unwrap();
    let goal = f.goal();
    let context = f.store.query_goal(&f.caller, goal).unwrap();
    assert!(context.truncated);
    assert!(!context.goal_coverage.goal_met);
    assert_eq!(
        context.goal_coverage.state,
        super::query::CoverageState::Partial
    );
    assert!(!context.relations.is_empty() && context.relations.len() < 400);
    // The trimmed context still fits the model input together with its relation markers.
    let response = answer::formulate(&context, &BudgetedAnswerModel).unwrap();
    assert!(response.answer.is_some());
    assert!(crate::relation::canonical_bytes(&context).unwrap().len() <= 524_288);
    let slot = &context.goal_coverage.slots[0];
    assert!(!slot.coverage_basis.is_empty());
    assert!(
        slot.coverage_basis
            .iter()
            .all(|id| context.relations.iter().any(|r| &r.relation_id == id))
    );
}
#[test]
fn many_conflicts_are_listed_up_to_a_bound_and_the_rest_is_disclosed() {
    let mut f = Fixture::new();
    f.admit(true);
    let mut data = ExtractedData::default();
    for i in 0..90 {
        let mut relation = f.relation.clone();
        if i % 2 == 1 {
            relation.polarity = Polarity::Negative;
        }
        relation.valid_time = Some(ValidTime {
            start: Some(i),
            end: None,
        });
        data.assertions.push(StructuredAssertion {
            anchor: format!("period-{i}"),
            relation,
            evidence: vec![],
            epistemic_kind: EpistemicKind::Asserted,
        });
    }
    let batch = f.batch("1", 0, true, data);
    f.store.publish_source(&f.caller, batch).unwrap();
    let goal = f.goal();
    let context = f.store.query_goal(&f.caller, goal).unwrap();
    assert_eq!(context.conflicts.len(), 64);
    assert!(context.truncated);
    assert!(!context.goal_coverage.goal_met);
}
#[test]
fn what_is_unknown_about_a_trimmed_relation_goes_with_it() {
    let mut f = Fixture::new();
    f.admit(true);
    let mut data = ExtractedData::default();
    for i in 0..600 {
        let mut relation = f.relation.clone();
        // No end, so whether it holds at the time of the goal is undetermined.
        relation.valid_time = Some(ValidTime {
            start: Some(i),
            end: None,
        });
        data.assertions.push(StructuredAssertion {
            anchor: format!("period-{i}"),
            relation,
            evidence: vec![],
            epistemic_kind: EpistemicKind::Asserted,
        });
    }
    let batch = f.batch("1", 0, true, data);
    f.store.publish_source(&f.caller, batch).unwrap();
    let mut goal = f.goal();
    goal.valid_at = Some(1_000);
    let context = f.store.query_goal(&f.caller, goal).unwrap();
    assert!(context.truncated);
    assert!(!context.relations.is_empty() && context.relations.len() < 600);
    assert_eq!(context.unknowns.len(), context.relations.len());
    for (relation, unknown) in context.relations.iter().zip(&context.unknowns) {
        assert!(unknown.starts_with(&relation.relation_id), "{unknown}");
    }
}
struct BudgetedAnswerModel;
impl LocalLlm for BudgetedAnswerModel {
    fn available(&self) -> bool {
        true
    }
    fn generate(&self, _purpose: ModelUse, input: &Value) -> Result<Value> {
        assert!(serde_json::to_vec(input).unwrap().len() <= 524_288);
        Ok(json!({"answer":"Project A depends on it. [R1]","used_markers":["R1"]}))
    }
}
#[test]
fn a_revoked_caller_gets_no_replay() {
    use crate::runtime::auth::{PrincipalRequest, RevokeRequest};
    let mut f = Fixture::new();
    let epoch = f.store.epochs().unwrap().policy;
    f.store
        .add_principal(
            &f.caller,
            PrincipalRequest {
                actor: "writer".into(),
                read_scopes: ["local".into()].into(),
                write_scopes: ["local".into()].into(),
                permissions: ["read".into(), "write".into()].into(),
                expected_policy_epoch: epoch,
            },
            &"c".repeat(64),
        )
        .unwrap();
    let writer = f.store.authenticate(&"c".repeat(64)).unwrap();
    let mut request = f.request("writer-key");
    request.expected_policy_epoch = f.store.epochs().unwrap().policy;
    f.store.assert_relation(&writer, request.clone()).unwrap();
    let epoch = f.store.epochs().unwrap().policy;
    f.store
        .revoke_principal(
            &f.caller,
            RevokeRequest {
                actor: "writer".into(),
                expected_version: 1,
                expected_policy_epoch: epoch,
            },
        )
        .unwrap();
    assert_eq!(
        f.store.assert_relation(&writer, request).unwrap_err().code,
        "PERMISSION_DENIED"
    );
}
#[test]
fn committed_assertion_replays_after_the_policy_epoch_moves() {
    use crate::acquisition::providers::OfflineRequest;
    let mut f = Fixture::new();
    let request = f.request("replayed");
    let first = f.store.assert_relation(&f.caller, request.clone()).unwrap();
    let epoch = f.store.epochs().unwrap().policy;
    f.store
        .set_offline(
            &f.caller,
            OfflineRequest {
                offline: true,
                expected_policy_epoch: epoch,
            },
        )
        .unwrap();
    // The lost response is recovered with the original epoch and with the current one.
    let stale = f.store.assert_relation(&f.caller, request.clone()).unwrap();
    let mut current = request.clone();
    current.expected_policy_epoch = f.store.epochs().unwrap().policy;
    let fresh = f.store.assert_relation(&f.caller, current).unwrap();
    assert_eq!(stale.assertion_id, first.assertion_id);
    assert_eq!(fresh.assertion_version, first.assertion_version);
    // A new request with the stale epoch is still refused.
    let mut other = f.request("other");
    other.expected_policy_epoch = epoch;
    assert_eq!(
        f.store.assert_relation(&f.caller, other).unwrap_err().code,
        "POLICY_CHANGED"
    );
}
#[test]
fn source_retry_replays_although_the_extraction_differs() {
    let mut f = Fixture::new();
    f.admit(true);
    let first = f.batch("1", 0, false, f.data());
    let request_key = first.request_key.clone();
    let capture = first.capture.clone();
    let committed = f.store.publish_source(&f.caller, first).unwrap();
    // A retried semantic job may extract differently from the same capture, and it reads the
    // source generation afresh, as a repeated expansion of a cached capture does.
    let mut retry = f.batch("1", 1, false, ExtractedData::default());
    retry.request_key = request_key;
    retry.capture = capture;
    let replayed = f.store.publish_source(&f.caller, retry).unwrap();
    assert_eq!(replayed.generation, committed.generation);
    assert_eq!(replayed.published.len(), committed.published.len());
}
#[test]
fn principal_preflight_refuses_before_any_secret_is_issued() {
    use crate::runtime::auth::PrincipalRequest;
    let f = Fixture::new();
    let epoch = f.store.epochs().unwrap().policy;
    let request = |actor: &str, permission: &str, epoch: u64| PrincipalRequest {
        actor: actor.into(),
        read_scopes: ["local".into()].into(),
        write_scopes: Default::default(),
        permissions: [permission.into()].into(),
        expected_policy_epoch: epoch,
    };
    let code = |r: PrincipalRequest| f.store.check_new_principal(&f.caller, &r).unwrap_err().code;
    assert_eq!(code(request("reader", "root", epoch)), "INVALID_INPUT");
    assert_eq!(code(request("owner", "read", epoch)), "VERSION_CONFLICT");
    assert_eq!(code(request("reader", "read", epoch + 1)), "POLICY_CHANGED");
    f.store
        .check_new_principal(&f.caller, &request("reader", "read", epoch))
        .unwrap();
}
/// Remembers the types it was offered and states nothing.
struct RecordingModel(std::sync::Mutex<Vec<RelationType>>);
impl LocalLlm for RecordingModel {
    fn available(&self) -> bool {
        true
    }
    fn generate(&self, _purpose: ModelUse, input: &Value) -> Result<Value> {
        // The bound of the real adapter.
        assert!(serde_json::to_vec(input).unwrap().len() <= 524_288);
        *self.0.lock().unwrap() = serde_json::from_value(input["registered_types"].clone())?;
        Ok(json!({}))
    }
}
#[test]
fn a_model_is_offered_what_the_source_may_publish_however_large_the_registry_is() {
    let mut f = Fixture::new();
    let mut ty = f.store.list_types(&f.caller).unwrap().remove(0);
    for number in 0..1200 {
        ty.name = format!("wikidata:P{number}");
        let body = serde_json::to_string(&ty).unwrap();
        f.store
            .conn
            .execute(
                "INSERT INTO relation_types VALUES(?1,1,?2,1)",
                [&ty.name, &body],
            )
            .unwrap();
    }
    let admit = |f: &mut Fixture, types: &[&str]| {
        let policy = SourcePolicy {
            source_key: "source-json".into(),
            scope: "local".into(),
            allowed_actors: ["owner".into()].into(),
            allowed_types: types.iter().copied().map(Into::into).collect(),
            entity_namespaces: ["demo".into()].into(),
            auto_admit_structured: false,
            auto_admit_semantic: false,
        };
        let request = AdmitSourceRequest {
            policy,
            expected_policy_epoch: f.store.epochs().unwrap().policy,
        };
        f.store.admit_source(&f.caller, request).unwrap();
    };
    // Every admitted type is offered, also when there are more than room for core types.
    let many: Vec<_> = (0..128).map(|n| format!("wikidata:P{n}@1")).collect();
    let many: Vec<_> = many.iter().map(String::as_str).collect();
    admit(&mut f, &many);
    let admitted = many.iter().copied().map(Into::into).collect();
    let offered = f.store.extraction_types(&f.caller, &admitted).unwrap();
    assert_eq!(offered.len(), 128);

    admit(&mut f, &["wikidata:P7@1"]);
    let epoch = f.store.epochs().unwrap().policy;
    let model = std::sync::Arc::new(RecordingModel(Default::default()));
    let app = crate::api::App::new(f.store, model.clone());
    let input = json!({
        "source_key": "source-json", "revision": "1", "expected_generation": 0,
        "extraction_scope_key": "text", "idempotency_key": "text", "expected_policy_epoch": epoch,
        "payload": {"format": "text", "text": "Nothing."},
    });
    let job = app.dispatch(&f.caller, "ingest_source", input).unwrap();
    let request = json!({"job_id": job["job_id"]});
    let done = loop {
        let job = app.dispatch(&f.caller, "get_job", request.clone()).unwrap();
        if !matches!(job["state"].as_str(), Some("queued" | "running")) {
            break job;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!(done["state"], "completed", "{done}");
    let offered: Vec<_> = model.0.lock().unwrap().iter().map(|ty| ty.key()).collect();
    assert_eq!(offered[0], "wikidata:P7@1");
    assert!(offered.contains(&"core:DEPENDS_ON@1".into()));
    assert!(offered[1..].iter().all(|key| key.starts_with("core:")));
}
#[cfg(feature = "code-adapter")]
#[test]
fn a_whole_file_read_again_withdraws_the_symbols_it_no_longer_has() {
    use crate::acquisition::code;
    let mut f = Fixture::new();
    let epochs = f.store.epochs().unwrap();
    let request = RegisterTypeRequest {
        relation_type: code::definition_type(),
        expected_registry_epoch: epochs.registry,
        expected_policy_epoch: epochs.policy,
    };
    f.store.register_type(&f.caller, request).unwrap();
    let policy = SourcePolicy {
        source_key: "source-code".into(),
        scope: "local".into(),
        allowed_actors: ["owner".into()].into(),
        allowed_types: ["code:DEFINED_IN@1".into()].into(),
        entity_namespaces: ["repo".into()].into(),
        auto_admit_structured: true,
        auto_admit_semantic: false,
    };
    let request = AdmitSourceRequest {
        policy,
        expected_policy_epoch: f.store.epochs().unwrap().policy,
    };
    f.store.admit_source(&f.caller, request).unwrap();
    // What an earlier Huda read from the file, under the identities it used.
    let old = "def a():\n    pass\n\ndef b():\n    pass\n";
    let mut data = code::extract(old, "python", "m.py", "repo", &|| Ok(())).unwrap();
    data.entities.truncate(2);
    data.assertions.truncate(1);
    let mut batch = f.batch("0", 0, false, data);
    batch.source_key = "source-code".into();
    batch.scope_key = "m.py".into();
    batch.extractor_digest = "tree-sitter-syntax-v1".into();
    f.store.publish_source(&f.caller, batch).unwrap();

    let epoch = f.store.epochs().unwrap().policy;
    let app = crate::api::App::new(f.store, std::sync::Arc::new(UnavailableModel));
    let read = |generation: u64, text: &str, complete: bool| {
        let input = json!({
            "source_key": "source-code", "revision": format!("r{generation}"),
            "expected_generation": generation, "extraction_scope_key": "m.py",
            "coverage_complete_for_scope": complete,
            "idempotency_key": format!("read-{generation}"), "expected_policy_epoch": epoch,
            "payload": {
                "format": "code", "text": text, "language": "python",
                "relative_path": "m.py", "root_namespace": "repo",
            },
        });
        let job = app.dispatch(&f.caller, "ingest_source", input).unwrap();
        let request = json!({"job_id": job["job_id"]});
        loop {
            let job = app.dispatch(&f.caller, "get_job", request.clone()).unwrap();
            if !matches!(job["state"].as_str(), Some("queued" | "running")) {
                break job["report"]["import"].clone();
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    let count = |import: &Value, key: &str| import[key].as_array().unwrap().len();
    let first = read(1, old, true);
    assert_eq!(
        (
            count(&first, "published"),
            count(&first, "withdrawn_assertion_ids")
        ),
        (2, 1)
    );
    // `a` moved and stays the same symbol; `b` is gone.
    let edited = "import os\n\ndef a():\n    pass\n\ndef c():\n    pass\n";
    let partial = read(2, edited, false);
    assert_eq!(count(&partial, "withdrawn_assertion_ids"), 0);
    assert_eq!(
        partial["published"][0]["assertion_id"],
        first["published"][0]["assertion_id"]
    );
    let whole = read(3, edited, true);
    assert_eq!(
        whole["withdrawn_assertion_ids"],
        json!([first["published"][1]["assertion_id"]])
    );
}
struct OversizedInputModel;
impl LocalLlm for OversizedInputModel {
    fn available(&self) -> bool {
        true
    }
    fn generate(&self, _purpose: ModelUse, _input: &Value) -> Result<Value> {
        Err(crate::error::Error::new(
            "LIMIT_EXCEEDED",
            "Model input exceeds context byte limit",
        ))
    }
}
#[test]
fn model_input_over_budget_degrades_instead_of_failing() {
    let mut f = Fixture::new();
    f.store
        .assert_relation(&f.caller, f.request("manual"))
        .unwrap();
    let request: AskRequest =
        serde_json::from_value(json!({"question":"What does Project A depend on in production?"}))
            .unwrap();
    let entities = f.store.visible_entities(&f.caller).unwrap();
    let types = f.store.list_types(&f.caller).unwrap();
    let goal = answer::understand(&request, &entities, &types, &OversizedInputModel)
        .unwrap()
        .goal;
    assert_eq!(goal, f.goal());
    let context = f.store.query_goal(&f.caller, goal).unwrap();
    let response = answer::formulate(&context, &OversizedInputModel).unwrap();
    assert!(matches!(response.status, AnswerStatus::ModelUnavailable));
    assert!(
        response
            .degraded_components
            .contains(&"model_input_exceeds_budget".to_string())
    );
}
#[test]
fn a_provider_owned_source_refuses_local_imports() {
    use crate::acquisition::providers::{OfflineRequest, ProviderPolicy, ProviderPolicyRequest};
    let mut f = Fixture::new();
    let epoch = f.store.epochs().unwrap().policy;
    f.store
        .set_offline(
            &f.caller,
            OfflineRequest {
                offline: false,
                expected_policy_epoch: epoch,
            },
        )
        .unwrap();
    let epoch = f.store.epochs().unwrap().policy;
    f.store
        .set_provider_policy(
            &f.caller,
            ProviderPolicyRequest {
                policy: ProviderPolicy {
                    provider_id: "wikidata".into(),
                    scope: "local".into(),
                    allowed_actors: ["owner".into()].into(),
                    languages: ["en".into()].into(),
                    approved_public_terms: ["Photosynthesis".into()].into(),
                    may_fetch: true,
                    auto_register_provider_types: false,
                    auto_admit_structured: true,
                    auto_admit_semantic: false,
                    semantic_types: Default::default(),
                    user_agent: format!("Huda/{} (ops@example.invalid)", crate::VERSION),
                    ttl_seconds: 3600,
                },
                expected_policy_epoch: epoch,
            },
        )
        .unwrap();
    let mut provider = f.batch("rev-1", 0, false, ExtractedData::default());
    provider.source_key = "provider-source".into();
    provider.capture.provider_id = Some("wikidata".into());
    f.store.publish_source(&f.caller, provider).unwrap();
    // An ingest principal must not publish or withdraw under the provider-created policy.
    let mut local = f.batch("local-1", 1, true, f.data());
    local.source_key = "provider-source".into();
    assert_eq!(
        f.store.publish_source(&f.caller, local).unwrap_err().code,
        "POLICY_DENIED"
    );
}
#[test]
fn a_rejected_assertion_stays_rejected_when_its_source_refreshes() {
    let mut f = Fixture::new();
    f.admit(false);
    let batch = f.batch("1", 0, false, f.data());
    let proposed = f.store.publish_source(&f.caller, batch).unwrap().published[0].clone();
    let epoch = f.store.epochs().unwrap().policy;
    f.store
        .review_assertion(
            &f.caller,
            super::publish::ReviewAssertionRequest {
                assertion_id: proposed.assertion_id.clone(),
                expected_version: proposed.assertion_version,
                expected_policy_epoch: epoch,
                approve: false,
                proposal_id: None,
            },
        )
        .unwrap();
    // Even with auto-admission, a refresh of the same statement goes back to review.
    f.admit(true);
    let batch = f.batch("2", 1, false, f.data());
    let refreshed = f.store.publish_source(&f.caller, batch).unwrap();
    assert!(refreshed.published.is_empty());
    assert_eq!(refreshed.proposal_ids.len(), 1);
    let status: String = f
        .store
        .conn
        .query_row(
            "SELECT current_status FROM relation_assertions WHERE assertion_id=?1",
            [&proposed.assertion_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status, "rejected");
}
#[test]
fn a_rejected_statement_does_not_keep_removed_ones_alive() {
    let mut f = Fixture::new();
    f.admit(false);
    let mut both = f.data();
    let mut second = both.assertions[0].clone();
    second.anchor = "second".into();
    second
        .relation
        .qualifiers
        .insert("environment".into(), Literal::String("staging".into()));
    both.assertions.push(second);
    let batch = f.batch("1", 0, true, both.clone());
    let proposed = f.store.publish_source(&f.caller, batch).unwrap().published;
    for (published, approve) in proposed.iter().zip([false, true]) {
        let request = super::publish::ReviewAssertionRequest {
            assertion_id: published.assertion_id.clone(),
            expected_version: published.assertion_version,
            expected_policy_epoch: f.store.epochs().unwrap().policy,
            approve,
            proposal_id: None,
        };
        f.store.review_assertion(&f.caller, request).unwrap();
    }
    f.admit(true);
    // The rejected statement is still in the source, the approved one is gone.
    both.assertions.truncate(1);
    let batch = f.batch("2", 1, true, both);
    let refreshed = f.store.publish_source(&f.caller, batch).unwrap();
    assert_eq!(refreshed.proposal_ids.len(), 1);
    assert_eq!(
        refreshed.withdrawn_assertion_ids,
        [proposed[1].assertion_id.clone()]
    );
}
impl Fixture {
    fn review(
        &mut self,
        assertion: &str,
        version: u64,
        proposal: Option<&str>,
        approve: bool,
    ) -> Result<Published> {
        let request = super::publish::ReviewAssertionRequest {
            assertion_id: assertion.into(),
            expected_version: version,
            expected_policy_epoch: self.store.epochs().unwrap().policy,
            approve,
            proposal_id: proposal.map(Into::into),
        };
        self.store.review_assertion(&self.caller, request)
    }
    /// Imports the fixture's statement under manual review and returns its proposals.
    fn import(&mut self, revision: &str, scope: &str) -> ImportResult {
        let generation = self.store.source_generation(&self.caller, "source-json");
        let mut batch = self.batch(revision, generation.unwrap(), true, self.data());
        batch.request_key = format!("{scope}-{revision}-{}", batch.expected_generation);
        batch.scope_key = scope.into();
        if scope != "facet" {
            batch.data = ExtractedData::default();
        }
        self.store.publish_source(&self.caller, batch).unwrap()
    }
    /// What `list_proposals` shows, as proposal ID, assertion version and status.
    fn pending(&self) -> Vec<(String, u64, String)> {
        let listed = self.store.proposals(&self.caller).unwrap();
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        listed["proposals"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                (
                    text(&row["proposal_id"]),
                    row["assertion_version"].as_u64().unwrap(),
                    text(&row["assertion_status"]),
                )
            })
            .collect()
    }
}
#[test]
fn a_reviewer_decides_the_refresh_of_a_reviewed_assertion() {
    let mut f = Fixture::new();
    f.admit(false);
    let first = f.import("1", "facet").published[0].clone();
    let id = first.assertion_id.clone();
    f.review(&id, 1, None, true).unwrap();
    let second = f.import("2", "facet").proposal_ids;
    let third = f.import("3", "facet").proposal_ids;
    let request = RelationRequest {
        relation_id: first.relation_id.clone(),
        tx_as_of: None,
    };
    let view = f.store.get_relation(&f.caller, request.clone()).unwrap();
    assert!(view.assertions[0].stale);
    // Only the newest reading waits. Neither the replaced one, another version, nor a review
    // that names no refresh decides it.
    let pending = f.pending();
    assert_eq!(pending, [(third[0].clone(), 2, "active".into())]);
    for (version, proposal) in [(2, Some(&second[0])), (1, Some(&third[0])), (2, None)] {
        let error = f.review(&id, version, proposal.map(String::as_str), true);
        assert_eq!(error.unwrap_err().code, "VERSION_CONFLICT");
    }
    let approved = f.review(&id, 2, Some(&third[0]), true).unwrap();
    assert_eq!(approved.assertion_version, 3);
    let view = f.store.get_relation(&f.caller, request.clone()).unwrap();
    assert!(!view.assertions[0].stale);
    let origin = &view.assertions[0].origin;
    assert_eq!(origin.source_revision.as_deref(), Some("3"));
    assert!(!origin.operation_id.is_empty());
    let pending = f.pending();
    assert!(pending.is_empty());
    let error = f.review(&id, 3, Some(&third[0]), false).unwrap_err();
    assert_eq!(error.code, "VERSION_CONFLICT");
    // A refresh can be rejected, and a later one approved again.
    let fourth = f.import("4", "facet").proposal_ids;
    f.review(&id, 3, Some(&fourth[0]), false).unwrap();
    let error = f.store.get_relation(&f.caller, request.clone());
    assert_eq!(error.unwrap_err().code, "NOT_FOUND");
    let fifth = f.import("5", "facet").proposal_ids;
    let pending = f.pending();
    assert_eq!(pending, [(fifth[0].clone(), 4, "rejected".into())]);
    f.review(&id, 4, Some(&fifth[0]), true).unwrap();
    let view = f.store.get_relation(&f.caller, request).unwrap();
    assert!(!view.assertions[0].stale);
}
#[test]
fn a_reviewed_revision_captured_again_waits_for_no_review() {
    let mut f = Fixture::new();
    f.admit(false);
    let first = f.import("1", "facet").published[0].clone();
    f.review(&first.assertion_id, 1, None, true).unwrap();
    assert!(f.import("1", "facet").proposal_ids.is_empty());
    // Another reading of the same revision does.
    let mut data = f.data();
    data.assertions[0].epistemic_kind = EpistemicKind::Hypothetical;
    let mut batch = f.batch("1", 2, true, f.data());
    batch.data = data;
    batch.request_key = "read-again".into();
    let again = f.store.publish_source(&f.caller, batch).unwrap();
    f.review(&first.assertion_id, 2, Some(&again.proposal_ids[0]), true)
        .unwrap();
}
#[test]
fn a_withdrawn_source_closes_its_refreshes_and_another_scope_does_not() {
    let mut f = Fixture::new();
    f.admit(false);
    let first = f.import("1", "facet").published[0].clone();
    let id = first.assertion_id.clone();
    f.review(&id, 1, None, false).unwrap();
    let refresh = f.import("2", "facet").proposal_ids;
    f.import("2", "other");
    let pending = f.pending();
    assert_eq!(pending, [(refresh[0].clone(), 2, "rejected".into())]);
    let request = WithdrawSourceRequest {
        source_key: "source-json".into(),
        expected_generation: 3,
        expected_policy_epoch: f.store.epochs().unwrap().policy,
    };
    f.store.withdraw_source(&f.caller, request).unwrap();
    f.admit(false);
    f.import("3", "other");
    let pending = f.pending();
    assert!(pending.is_empty());
    let error = f.review(&id, 2, Some(&refresh[0]), true).unwrap_err();
    assert_eq!(error.code, "VERSION_CONFLICT");
}
#[test]
fn a_refresh_is_listed_to_the_owner_of_its_assertion() {
    let mut f = Fixture::new();
    let request = crate::runtime::auth::PrincipalRequest {
        actor: "importer".into(),
        read_scopes: ["local".into()].into(),
        write_scopes: ["local".into()].into(),
        permissions: ["read", "write", "ingest", "review"]
            .map(String::from)
            .into(),
        expected_policy_epoch: f.store.epochs().unwrap().policy,
    };
    let token = "c".repeat(64);
    f.store.add_principal(&f.caller, request, &token).unwrap();
    let importer = f.store.authenticate(&token).unwrap();
    let policy = SourcePolicy {
        source_key: "source-json".into(),
        scope: "local".into(),
        allowed_actors: ["owner".into(), "importer".into()].into(),
        allowed_types: ["core:DEPENDS_ON@1".into()].into(),
        entity_namespaces: ["demo".into()].into(),
        auto_admit_structured: false,
        auto_admit_semantic: false,
    };
    let request = AdmitSourceRequest {
        policy,
        expected_policy_epoch: f.store.epochs().unwrap().policy,
    };
    f.store.admit_source(&f.caller, request).unwrap();
    let first = f.import("1", "facet").published[0].clone();
    f.review(&first.assertion_id, 1, None, true).unwrap();
    // Versions before this one stored a refresh without its assertion and revision.
    f.store
        .conn
        .execute(
            "INSERT INTO relation_proposals VALUES('old','owner','local','source-json','refresh_requires_review','{}',1)",
            [],
        )
        .unwrap();
    let batch = f.batch("2", 1, true, f.data());
    let refresh = f
        .store
        .publish_source(&importer, batch)
        .unwrap()
        .proposal_ids;
    assert_eq!(f.pending(), [(refresh[0].clone(), 2, "active".into())]);
    let listed = f.store.proposals(&importer).unwrap();
    assert_eq!(listed["proposals"], json!([]));
    f.review(&first.assertion_id, 2, Some(&refresh[0]), true)
        .unwrap();
}
struct TimeModel(Option<i64>);
impl LocalLlm for TimeModel {
    fn available(&self) -> bool {
        true
    }
    fn generate(&self, purpose: ModelUse, input: &Value) -> Result<Value> {
        if matches!(purpose, ModelUse::Answer) {
            assert!(input["relation_context"]["unknowns"].is_array());
            return AnswerFixture.generate(purpose, input);
        }
        Ok(json!({
            "schema_version": 1, "goal_id": "pending", "language": "en", "modality": "asserted",
            "seeds": [{"seed_id": "s1", "label": "Project A", "entity_id": null}],
            "relation_type_filter": {"mode": "open"}, "valid_at": self.0, "facts": {},
            "qualifier_filter": {},
            "target_slots": [{
                "slot_id": "about", "predicate": {"kind": "relation_about_seed"},
                "seed_ids": ["s1"], "required": true, "max_hops": 1
            }]
        }))
    }
}
#[test]
fn a_time_in_the_question_is_not_dropped_without_a_word() {
    let mut f = Fixture::new();
    let request = f.request("manual");
    f.store.assert_relation(&f.caller, request).unwrap();
    let entities = f.store.visible_entities(&f.caller).unwrap();
    let types = f.store.list_types(&f.caller).unwrap();
    let mut ask = |question: &str, valid_at: Option<i64>, model: &dyn LocalLlm| {
        let request = json!({"question": question, "valid_at": valid_at});
        let request: AskRequest = serde_json::from_value(request).unwrap();
        let understood = answer::understand(&request, &entities, &types, model).unwrap();
        assert_eq!(understood.goal.valid_at, valid_at);
        let context = f
            .store
            .query_understood(&f.caller, understood.goal, understood.unknowns)
            .unwrap();
        answer::formulate(&context, model).unwrap()
    };
    let dated = "What did Project A depend on in 2019?";
    // The model's reading, the model that read none, and no model at all.
    for model in [
        &TimeModel(Some(1_546_300_800_000)) as &dyn LocalLlm,
        &TimeModel(None),
        &UnavailableModel,
    ] {
        let response = ask(dated, None, model);
        assert_eq!(response.unknowns.len(), 1);
        assert!(response.unknowns[0].contains("names 2019;"));
        assert!(!matches!(response.status, AnswerStatus::Answered));
    }
    let response = ask(
        "What did Project A depend on back then?",
        None,
        &TimeModel(Some(5)),
    );
    assert!(response.unknowns[0].contains("read the time 5 "));
    let response = ask("What does Project A depend on?", None, &TimeModel(None));
    assert!(response.unknowns.is_empty());
    assert!(matches!(response.status, AnswerStatus::Answered));
    // A time that the request sets is applied, so nothing was dropped.
    let response = ask(dated, Some(1_546_300_800_000), &UnavailableModel);
    assert!(response.unknowns.iter().all(|u| !u.starts_with("time:")));
}
#[test]
fn a_year_in_a_name_is_not_a_time() {
    let entity = |name: &str| crate::relation::query::EntityView {
        entity_id: format!("entity:{name}"),
        namespace: "demo".into(),
        kind: "concept".into(),
        canonical_key: name.into(),
        labels: vec![name.into()],
    };
    let unknowns = |question: &str| {
        let request: AskRequest = serde_json::from_value(json!({"question": question})).unwrap();
        let entities = [entity("Windows 2000"), entity("Kernel")];
        answer::understand(&request, &entities, &[], &UnavailableModel)
            .unwrap()
            .unknowns
    };
    assert!(unknowns("What does Windows 2000 depend on?").is_empty());
    assert!(unknowns("What does Kernel depend on for 20000 users and 512 hosts?").is_empty());
    for dated in ["on 2019-05-01?", "since 2019, or later?", "(2019)?"] {
        let found = unknowns(&format!("What did Kernel depend on {dated}"));
        assert!(found[0].contains("names 2019;"), "{dated}");
    }
    // Not every language writes ASCII punctuation beside it.
    for (question, year) in [
        ("What did Kernel depend on in 2018–2020?", "2018"),
        ("What did Kernel depend on in “2019”?", "2019"),
        ("على ماذا اعتمد Kernel في 2019؟", "2019"),
    ] {
        let found = unknowns(question);
        assert!(found[0].contains(&format!("names {year};")), "{question}");
    }
}
#[test]
fn one_type_spelled_twice_is_a_duplicate_anchor() {
    let mut f = Fixture::new();
    f.admit(true);
    let mut data = f.data();
    let mut twin = data.assertions[0].clone();
    twin.relation.relation_type = "core:DEPENDS_ON@01".into();
    twin.epistemic_kind = EpistemicKind::Extracted;
    data.assertions.push(twin);
    let batch = f.batch("1", 0, true, data);
    let error = f.store.publish_source(&f.caller, batch).unwrap_err();
    assert_eq!(error.code, "INVALID_INPUT");
}
#[test]
fn unchanged_content_captured_again_is_fresh_again() {
    let mut f = Fixture::new();
    f.admit(true);
    let mut batch = f.batch("1", 0, false, f.data());
    batch.capture.expires_at = Some(now_ms() - 1);
    let first = f.store.publish_source(&f.caller, batch).unwrap();
    let request = RelationRequest {
        relation_id: first.published[0].relation_id.clone(),
        tx_as_of: None,
    };
    let stale = |f: &mut Fixture| {
        let view = f.store.get_relation(&f.caller, request.clone()).unwrap();
        view.assertions[0].stale
    };
    assert!(stale(&mut f));
    let mut batch = f.batch("1", 1, false, f.data());
    batch.capture.expires_at = Some(now_ms() + 60_000);
    batch.request_key = "fetched-again".into();
    f.store.publish_source(&f.caller, batch).unwrap();
    assert!(!stale(&mut f));
}
#[test]
fn content_captured_again_is_published_but_not_stored_again() {
    let mut f = Fixture::new();
    f.admit(false);
    let publish = |f: &mut Fixture, key: &str, change: &dyn Fn(&mut Capture)| {
        let generation = f.store.source_generation(&f.caller, "source-json").unwrap();
        let mut batch = f.batch("1", generation, false, f.data());
        batch.request_key = key.into();
        change(&mut batch.capture);
        f.store.publish_source(&f.caller, batch).unwrap()
    };
    let first = publish(&mut f, "first", &|_| {});
    // The rules for publishing it can change while the content does not.
    f.admit(true);
    let read_at = now_ms() + 1000;
    let again = publish(&mut f, "again", &|capture| capture.retrieved_at = read_at);
    assert_eq!((first.generation, again.generation), (1, 2));
    assert_eq!(
        again.published[0].publication_status,
        PublicationStatus::Active
    );
    publish(&mut f, "third", &|capture| capture.retrieved_at = read_at);
    // The same bytes under another license are another capture.
    publish(&mut f, "license", &|capture| {
        capture.license = Some("CC0-1.0".into());
    });
    publish(&mut f, "license again", &|capture| {
        capture.license = Some("CC0-1.0".into());
    });
    let mut statement = f
        .store
        .conn
        .prepare("SELECT content_generation,json_type(capture_json,'$.payload') FROM source_revisions ORDER BY generation")
        .unwrap();
    let rows: Vec<(Option<u64>, String)> = statement
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    let row = |content: Option<u64>| {
        let kind = if content.is_some() { "null" } else { "object" };
        (content, kind.to_owned())
    };
    assert_eq!(rows, [None, Some(1), Some(1), None, Some(4)].map(row));
    // A reader gets the content, with the times of the last reading.
    let (held_by, latest) = super::publish::latest_capture(&f.store.conn, "source-json")
        .unwrap()
        .unwrap();
    assert_eq!(held_by, 4);
    assert_eq!(latest.payload, serde_json::to_value(f.data()).unwrap());
}
#[test]
fn a_name_from_a_source_is_shown_while_the_source_has_an_active_statement_about_it() {
    let mut f = Fixture::new();
    f.admit(false);
    let entity = |key: &str, name: &str| EntityInput {
        namespace: "demo".into(),
        kind: "concept".into(),
        canonical_key: key.into(),
        name: name.into(),
        aliases: vec![],
    };
    let postgres = entity("read", "Read name");
    let id = postgres.id().unwrap();
    // The source also has another name for an entity that the owner named.
    let known = entity("project-a", "Injected name");
    let known_id = known.id().unwrap();
    let mut data = f.data();
    data.entities = vec![postgres.clone(), known, entity("alone", "Never named")];
    let party = RoleValue::Entity {
        entity_id: id.clone(),
    };
    let roles = &mut data.assertions[0].relation.roles;
    roles.insert("dependency".into(), vec![party.clone()]);
    let names = |f: &mut Fixture, tx_as_of: Option<u64>, include_proposed: bool| {
        let request: super::query::ExploreRequest = serde_json::from_value(
            json!({"tx_as_of": tx_as_of, "include_proposed": include_proposed}),
        )
        .unwrap();
        let shown = f.store.explore(&f.caller, request).unwrap();
        let labels = |id: &str| {
            let entity = shown.entities.iter().find(|e| e.entity_id == id);
            entity.map_or(Vec::new(), |e| e.labels.clone())
        };
        assert!(
            shown
                .entities
                .iter()
                .all(|e| !e.labels.contains(&"Never named".to_owned()))
        );
        (labels(&id), labels(&known_id), shown.snapshot_tick)
    };
    let own = names(&mut f, None, false).1;
    assert!(!own.is_empty());
    let with_injected = [own.clone(), vec!["Injected name".to_owned()]].concat();
    let none = Vec::<String>::new();

    // Proposals make nothing searchable, unless they are asked for.
    let batch = f.batch("1", 0, false, data.clone());
    let proposed = f.store.publish_source(&f.caller, batch).unwrap().published[0].clone();
    let (read, known, before) = names(&mut f, None, false);
    assert_eq!((&read, &known), (&none, &own));
    let (read, known, _) = names(&mut f, None, true);
    assert_eq!(
        (read, known),
        (vec!["Read name".into()], with_injected.clone())
    );
    assert!(
        f.store
            .visible_entities(&f.caller)
            .unwrap()
            .iter()
            .all(|e| e.entity_id != id)
    );

    // An approval does, and the tick of that snapshot shows the same again.
    f.review(&proposed.assertion_id, 1, None, true).unwrap();
    let (read, known, approved) = names(&mut f, None, false);
    assert_eq!(
        (&read[..], &known),
        (&["Read name".to_owned()][..], &with_injected)
    );
    assert_eq!(
        names(&mut f, Some(approved), false),
        (read, known, approved)
    );
    assert_eq!(names(&mut f, Some(before), false).0, none);

    // Withdrawing the source takes its names away again, but not the history.
    let request = WithdrawSourceRequest {
        source_key: "source-json".into(),
        expected_generation: 1,
        expected_policy_epoch: f.store.epochs().unwrap().policy,
    };
    f.store.withdraw_source(&f.caller, request).unwrap();
    let (read, known, _) = names(&mut f, None, false);
    assert_eq!((read, known), (none, own.clone()));
    let (read, _, _) = names(&mut f, Some(approved), false);
    assert_eq!(read, ["Read name"]);

    // A party of somebody else's statement is never nameless, but takes no other name from it.
    let mut request = f.request("direct");
    request
        .relation
        .roles
        .insert("dependency".into(), vec![party]);
    f.store.assert_relation(&f.caller, request).unwrap();
    let (read, known, tick) = names(&mut f, None, false);
    assert_eq!((&read[..], &known), (&["Read name".to_owned()][..], &own));
    assert_eq!(names(&mut f, Some(tick), false), (read, known, tick));

    // A name that is given directly needs no statement.
    let request = EntityRequest {
        entity: entity("project-a", "Injected name"),
        scope: "local".into(),
        expected_policy_epoch: f.store.epochs().unwrap().policy,
    };
    f.store.upsert_entity(&f.caller, request).unwrap();
    assert_eq!(names(&mut f, None, false).1, with_injected);
}
#[test]
fn one_invalid_statement_costs_a_model_or_connector_batch_only_that_statement() {
    let mut f = Fixture::new();
    f.admit(true);
    let good = f.data().assertions.remove(0);
    let broken = |anchor: &str, change: &dyn Fn(&mut StructuredAssertion)| {
        let mut assertion = good.clone();
        assertion.anchor = anchor.into();
        change(&mut assertion);
        assertion
    };
    let mut data = f.data();
    data.assertions.insert(
        0,
        broken("role missing", &|a| {
            a.relation.roles.remove("dependency");
        }),
    );
    data.assertions.push(broken("entity unknown", &|a| {
        let value = RoleValue::Entity {
            entity_id: "ent_unknown".into(),
        };
        a.relation.roles.insert("dependency".into(), vec![value]);
    }));
    data.assertions.push(broken("evidence unknown", &|a| {
        a.evidence = vec![Evidence {
            source_revision: "source-json@9".into(),
            locator: "line 1".into(),
            sha256: "0".repeat(64),
            approximate: false,
        }];
    }));
    // The caller's own import is published as a whole or not at all.
    let batch = f.batch("1", 0, true, data.clone());
    let error = f.store.publish_source(&f.caller, batch).unwrap_err();
    assert_eq!(error.code, "INVALID_INPUT");
    assert!(f.store.proposals(&f.caller).unwrap()["proposals"] == json!([]));

    // An earlier statement of the same scope stays: the scope was not wholly read.
    let mut earlier = f.data();
    earlier.assertions[0].anchor = "earlier".into();
    let batch = f.batch("0", 0, true, earlier);
    f.store.publish_source(&f.caller, batch).unwrap();
    let mut batch = f.batch("1", 1, true, data);
    batch.origin_kind = "mcp_capture".into();
    let result = f.store.publish_source(&f.caller, batch).unwrap();
    assert_eq!((result.published.len(), result.proposal_ids.len()), (1, 3));
    assert!(result.withdrawn_assertion_ids.is_empty());
    let listed = f.store.proposals(&f.caller).unwrap();
    let mut codes = Vec::new();
    for proposal in listed["proposals"].as_array().unwrap() {
        assert_eq!(proposal["reason"], "invalid_assertion");
        let payload = proposal["payload"].as_object().unwrap();
        assert_eq!(payload.len(), 3);
        assert_eq!(payload["assertion_sha256"].as_str().unwrap().len(), 64);
        codes.push(payload["code"].as_str().unwrap().to_owned());
    }
    codes.sort();
    assert_eq!(codes, ["INVALID_INPUT", "INVALID_INPUT", "NOT_FOUND"]);
}
#[test]
fn what_an_actor_publishes_counts_toward_its_quota_and_an_admin_can_raise_it() {
    let mut f = Fixture::new();
    f.admit(true);
    let used = |f: &Fixture| f.store.storage_usage("owner").unwrap().stored_bytes;
    let quota = |f: &mut Fixture, actor: &str, bytes: u64| {
        let request = crate::runtime::auth::StorageQuotaRequest {
            actor: actor.into(),
            storage_quota_bytes: bytes,
            expected_policy_epoch: f.store.epochs().unwrap().policy,
        };
        f.store.set_storage_quota(&f.caller, request)
    };
    let mut data = f.data();
    // Not admitted, so this one is kept as a proposal.
    let mut other = data.assertions[0].clone();
    other.relation.relation_type = "core:PART_OF@1".into();
    data.assertions.push(other.clone());
    let batch = f.batch("1", 0, false, data.clone());
    let capture = serde_json::to_string(&batch.capture).unwrap().len();
    let result = f.store.publish_source(&f.caller, batch).unwrap();
    let size = |value: Value| value.to_string().len();
    let first = capture
        + size(serde_json::to_value(&other).unwrap())
        + size(serde_json::to_value(&result).unwrap());
    assert_eq!(used(&f), first as u64);

    // A retry stores nothing. The same content read again stores neither it nor its proposal.
    let retry = f.batch("1", 0, false, data.clone());
    f.store.publish_source(&f.caller, retry).unwrap();
    assert_eq!(used(&f), first as u64);
    let mut again = f.batch("1", 1, false, data.clone());
    again.request_key = "again".into();
    f.store.publish_source(&f.caller, again).unwrap();
    assert!(used(&f) - (first as u64) < first as u64);

    let now = used(&f);
    let usage = quota(&mut f, "owner", now).unwrap();
    assert_eq!((usage.stored_bytes, usage.storage_quota_bytes), (now, now));
    let full = |f: &Fixture| f.batch("2", 2, false, data.clone());
    let batch = full(&f);
    let error = f.store.publish_source(&f.caller, batch).unwrap_err();
    assert_eq!(error.code, "QUOTA_EXCEEDED");
    assert_eq!(
        f.store.source_generation(&f.caller, "source-json").unwrap(),
        2
    );
    assert_eq!(used(&f), now);
    quota(&mut f, "owner", now * 2).unwrap();
    let batch = full(&f);
    f.store.publish_source(&f.caller, batch).unwrap();

    assert_eq!(quota(&mut f, "nobody", 1).unwrap_err().code, "NOT_FOUND");
    let too_much = quota(&mut f, "owner", u64::MAX).unwrap_err();
    assert_eq!(too_much.code, "INVALID_INPUT");
    f.caller = f.store.authenticate(&"b".repeat(64)).unwrap();
    let denied = quota(&mut f, "mcp", 1 << 40).unwrap_err();
    assert_eq!(denied.code, "PERMISSION_DENIED");
}
#[test]
fn extraction_context_holds_only_the_target_scope() {
    use crate::runtime::auth::PrincipalRequest;
    let mut f = Fixture::new();
    let epoch = f.store.epochs().unwrap().policy;
    f.store
        .add_principal(
            &f.caller,
            PrincipalRequest {
                actor: "two-scopes".into(),
                read_scopes: ["local".into(), "personal".into()].into(),
                write_scopes: ["local".into(), "personal".into()].into(),
                permissions: ["read".into(), "write".into()].into(),
                expected_policy_epoch: epoch,
            },
            &"d".repeat(64),
        )
        .unwrap();
    let caller = f.store.authenticate(&"d".repeat(64)).unwrap();
    let epoch = f.store.epochs().unwrap().policy;
    f.store
        .upsert_entity(
            &caller,
            EntityRequest {
                entity: EntityInput {
                    namespace: "demo".into(),
                    kind: "concept".into(),
                    canonical_key: "diary".into(),
                    name: "Private diary".into(),
                    aliases: vec![],
                },
                scope: "personal".into(),
                expected_policy_epoch: epoch,
            },
        )
        .unwrap();
    let all = f.store.visible_entities(&caller).unwrap();
    assert!(all.iter().any(|e| e.canonical_key == "diary"));
    let local = f.store.scope_entities(&caller, "local").unwrap();
    assert!(local.iter().all(|e| e.canonical_key != "diary"));
    assert!(local.iter().any(|e| e.canonical_key == "project-a"));
    assert_eq!(
        f.store
            .scope_entities(&f.caller, "personal")
            .unwrap_err()
            .code,
        "PERMISSION_DENIED"
    );
}
#[test]
fn scope_limited_policy_holders_cannot_take_over_profile_controls() {
    use crate::acquisition::providers::{OfflineRequest, ProviderPolicy, ProviderPolicyRequest};
    use crate::runtime::auth::PrincipalRequest;
    let mut f = Fixture::new();
    let consent = |scope: &str, epoch: u64| ProviderPolicyRequest {
        policy: ProviderPolicy {
            provider_id: "wikidata".into(),
            scope: scope.into(),
            allowed_actors: ["owner".into()].into(),
            languages: ["en".into()].into(),
            approved_public_terms: ["Photosynthesis".into()].into(),
            may_fetch: false,
            auto_register_provider_types: false,
            auto_admit_structured: false,
            auto_admit_semantic: false,
            semantic_types: Default::default(),
            user_agent: format!("Huda/{} (ops@example.invalid)", crate::VERSION),
            ttl_seconds: 3600,
        },
        expected_policy_epoch: epoch,
    };
    let epoch = f.store.epochs().unwrap().policy;
    f.store
        .set_provider_policy(&f.caller, consent("local", epoch))
        .unwrap();
    let epoch = f.store.epochs().unwrap().policy;
    f.store
        .add_principal(
            &f.caller,
            PrincipalRequest {
                actor: "team-admin".into(),
                read_scopes: ["team".into()].into(),
                write_scopes: ["team".into()].into(),
                permissions: ["read".into(), "policy".into(), "bridge".into()].into(),
                expected_policy_epoch: epoch,
            },
            &"e".repeat(64),
        )
        .unwrap();
    let team = f.store.authenticate(&"e".repeat(64)).unwrap();
    let epoch = f.store.epochs().unwrap().policy;
    assert_eq!(
        f.store
            .set_provider_policy(&team, consent("team", epoch))
            .unwrap_err()
            .code,
        "PERMISSION_DENIED"
    );
    assert_eq!(
        f.store
            .set_offline(
                &team,
                OfflineRequest {
                    offline: false,
                    expected_policy_epoch: epoch,
                },
            )
            .unwrap_err()
            .code,
        "PERMISSION_DENIED"
    );
    // A Bridge for an unwritable scope is refused before any path is examined.
    let request: crate::bridge::ConfigureBridgeRequest = serde_json::from_value(json!({
        "config": {
            "bridge_id": "b", "source_key": "s", "scope": "local", "enabled": true,
            "executable": "/nonexistent/provider", "executable_sha256": "0".repeat(64),
            "arguments": [], "input_file": null,
            "read": {"method": "tool", "name": "read", "arguments": {}},
            "semantic_text": false, "ttl_seconds": 3600, "license": "test"
        },
        "expected_version": 0,
        "expected_policy_epoch": epoch
    }))
    .unwrap();
    assert_eq!(
        f.store.configure_bridge(&team, request).unwrap_err().code,
        "PERMISSION_DENIED"
    );
}

/// The large-graph gate: one import of 1,000 statements into a store that already holds 200,000.
/// Run it in release mode and read the times it prints:
/// `cargo test --release --lib a_large_store -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement of about a minute, not a check"]
fn a_large_store_imports_in_time_because_assertions_are_found_by_relation() {
    const STORED: u64 = 200_000;
    const IMPORTED: usize = 1_000;
    let mut f = Fixture::new();
    f.admit(true);
    // History that other actors left. Its rows only have to be there to be read past.
    f.store
        .conn
        .execute_batch(&format!(
            "BEGIN IMMEDIATE;
             CREATE TEMP TABLE n AS WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<{STORED}) SELECT i FROM n;
             INSERT INTO relations SELECT 'rel:'||i,'key:'||i,1,'core:DEPENDS_ON',1,'{{}}',1 FROM temp.n;
             INSERT INTO relation_assertions SELECT 'assert:'||i,'rel:'||i,'owner','other',NULL,'anchor:'||i,NULL,NULL,1,'active' FROM temp.n;
             INSERT INTO assertion_versions SELECT 'av:'||i,'assert:'||i,1,1,'active','asserted','{{\"kind\":\"user\",\"actor\":\"owner\",\"operation_id\":\"op\"}}','[]' FROM temp.n;
             COMMIT;"
        ))
        .unwrap();
    let mut seconds = Vec::new();
    for (generation, index) in [(0, true), (1, false)] {
        if !index {
            f.store
                .conn
                .execute_batch("DROP INDEX assertion_relation;")
                .unwrap();
        }
        let mut data = f.data();
        let pattern = data.assertions.pop().unwrap();
        for i in 0..IMPORTED {
            let mut assertion = pattern.clone();
            assertion.anchor = format!("{index}:{i}");
            assertion.relation.qualifiers.insert(
                "environment".into(),
                Literal::String(format!("{index}:{i}")),
            );
            data.assertions.push(assertion);
        }
        let batch = f.batch(&format!("{index}"), generation, false, data);
        f.caller.deadline_ms = u64::MAX;
        let start = std::time::Instant::now();
        let result = f.store.publish_source(&f.caller, batch).unwrap();
        assert_eq!(result.published.len(), IMPORTED);
        seconds.push(start.elapsed().as_secs_f64());
    }
    println!(
        "import of {IMPORTED} into {STORED}: {:.2} s with the index, {:.2} s without",
        seconds[0], seconds[1]
    );
    assert!(seconds[0] < 10.0 && seconds[0] < seconds[1]);
}
