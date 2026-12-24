use crate::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const TEAM_TASKS: &str = include_str!("../fixtures/rox.team-tasks.json");
const INTERACTIVE_ANSWERS: &str = include_str!("../fixtures/rox.interactive-answers.json");
const WORK_PROGRESS: &str = include_str!("../fixtures/rox.work-progress.json");
const INBOX_BOT: &str = include_str!("../fixtures/rox.bots.inbox.json");
const COMPATIBILITY_CASES: &str = include_str!("../fixtures/compatibility-cases.json");

fn fixture(text: &str) -> Value {
    serde_json::from_str(text).expect("fixtures are JSON")
}

fn host() -> HostFacts {
    HostFacts {
        rox: RoxVersion::parse("2026.4.28.0").unwrap(),
        api: HostApi::current(),
        platform: Platform::Web,
    }
}

/// Exports and messages that satisfy the manifest, so a test that breaks one
/// rule sees only that rule's code.
fn module_for(manifest: &ExtensionManifest) -> (ModuleExports, LocaleMessages) {
    let names = |side| -> BTreeSet<String> {
        manifest
            .handlers_on(side)
            .iter()
            .map(|name| name.to_string())
            .collect()
    };
    let mut server = names(RunsOn::Server);
    server.extend(names(RunsOn::Executor));
    let exports = ModuleExports {
        web: Some(names(RunsOn::Web)),
        server: Some(server),
    };
    let keys: BTreeSet<String> = manifest
        .message_keys()
        .iter()
        .map(|key| key.to_string())
        .collect();
    (
        exports,
        LocaleMessages {
            en: keys.clone(),
            ru: keys,
        },
    )
}

fn codes_with(value: &Value, profile: &[ExtensionManifest]) -> Vec<ProblemCode> {
    let (exports, messages) = match decode_manifest(value) {
        Ok(manifest) => module_for(&manifest),
        Err(problems) => return problems.iter().map(|problem| problem.code).collect(),
    };
    let input = ValidationInput {
        manifest: value,
        host: &host(),
        exports: &exports,
        messages: &messages,
        profile,
    };
    match validate(input) {
        Ok(_) => vec![],
        Err(problems) => problems.iter().map(|problem| problem.code).collect(),
    }
}

/// The control manifest with one change; it must fail with exactly `code`.
fn fails_with(code: ProblemCode, change: impl FnOnce(&mut Value)) {
    let mut value = fixture(TEAM_TASKS);
    change(&mut value);
    assert_eq!(codes_with(&value, &[]), vec![code]);
}

fn at<'a>(value: &'a mut Value, pointer: &str) -> &'a mut Value {
    value
        .pointer_mut(pointer)
        .unwrap_or_else(|| panic!("{pointer} exists"))
}

fn decoded(text: &str) -> ExtensionManifest {
    decode_manifest(&fixture(text)).expect("fixture decodes")
}

#[test]
fn the_three_first_packages_validate() {
    let all = [TEAM_TASKS, INTERACTIVE_ANSWERS, WORK_PROGRESS].map(decoded);
    for text in [TEAM_TASKS, INTERACTIVE_ANSWERS, WORK_PROGRESS] {
        // Each alone, and each beside the other two in one profile.
        assert_eq!(codes_with(&fixture(text), &[]), vec![]);
        assert_eq!(codes_with(&fixture(text), &all), vec![]);
    }
}

#[test]
fn a_manifest_survives_a_round_trip() {
    for text in [TEAM_TASKS, INTERACTIVE_ANSWERS, WORK_PROGRESS] {
        let manifest = decoded(text);
        let again = decode_manifest(&serde_json::to_value(&manifest).unwrap()).unwrap();
        assert_eq!(manifest, again);
    }
}

#[test]
fn an_unknown_member_is_schema_invalid() {
    fails_with(ProblemCode::SchemaInvalid, |value| {
        at(value, "/contributions/0")["keybinding"] = json!("mod+k");
    });
    fails_with(ProblemCode::SchemaInvalid, |value| {
        value["extra"] = json!(true)
    });
}

/// The bot template with one change; it must fail with `schema_invalid` at `place`.
fn template_fails_at(place: &str, change: impl FnOnce(&mut Value)) {
    let mut value = fixture(INBOX_BOT);
    change(&mut value);
    let problems = decode_manifest(&value).expect_err("the change breaks a rule");
    let found: Vec<(ProblemCode, &str)> = problems
        .iter()
        .map(|problem| (problem.code, problem.place.as_str()))
        .collect();
    assert_eq!(found, [(ProblemCode::SchemaInvalid, place)]);
}

#[test]
fn a_bot_template_validates_without_a_contribution() {
    assert_eq!(codes_with(&fixture(INBOX_BOT), &[]), vec![]);

    let template = decoded(INBOX_BOT).bot_template.expect("a template");
    assert_eq!(template.name.ru, "Помощник по почте");
    assert_eq!(template.automations.len(), 2);
}

#[test]
fn a_bot_template_cannot_set_what_belongs_to_the_owner() {
    let template = "/botTemplate";
    for (member, value) in [
        ("permissionModes", json!({ "email.send": "allow" })),
        ("autoAcceptPermissions", json!(true)),
        ("memory", json!(["The owner likes short replies."])),
        ("logins", json!([])),
        ("history", json!([])),
    ] {
        template_fails_at(&format!("botTemplate.{member}"), |manifest| {
            at(manifest, template)[member] = value;
        });
    }
    template_fails_at("botTemplate.automations[0].enabled", |manifest| {
        at(manifest, "/botTemplate/automations/0")["enabled"] = json!(true);
    });
    template_fails_at("botTemplate.automations[0].blockReasons", |manifest| {
        at(manifest, "/botTemplate/automations/0")["blockReasons"] = json!([]);
    });
}

#[test]
fn a_bot_template_carries_no_code_and_no_capability() {
    template_fails_at("execution", |manifest| {
        manifest["execution"] = json!({ "kind": "bundled", "web": true });
    });
    template_fails_at("permissions", |manifest| {
        manifest["permissions"] =
            json!([{ "capability": "tasks.read", "reasonKey": "perm_tasks_read_reason" }]);
    });
    template_fails_at("display.categories", |manifest| {
        manifest["display"]["categories"] = json!([]);
    });
}

#[test]
fn a_bot_template_is_whole() {
    template_fails_at("botTemplate.name.ru", |manifest| {
        *at(manifest, "/botTemplate/name/ru") = json!(" ");
    });
    template_fails_at("botTemplate.automations", |manifest| {
        *at(manifest, "/botTemplate/automations/1/id") = json!("morning-digest");
    });
    template_fails_at("botTemplate.automations[1].connections", |manifest| {
        at(manifest, "/botTemplate/automations/1")["connections"] = json!(["slack"]);
    });
    template_fails_at("botTemplate.avatar", |manifest| {
        *at(manifest, "/botTemplate/avatar") = json!("https://example.com/bot.png");
    });
    template_fails_at("botTemplate.automations[0].trigger", |manifest| {
        *at(manifest, "/botTemplate/automations/0/trigger/cron") = json!("every morning");
    });
}

#[test]
fn a_range_string_is_schema_invalid() {
    fails_with(ProblemCode::SchemaInvalid, |value| {
        *at(value, "/compatibility/sdk/min") = json!("^0.1.0");
    });
    fails_with(ProblemCode::SchemaInvalid, |value| {
        *at(value, "/version") = json!(">=0.1.0")
    });
}

#[test]
fn shape_rules_are_schema_invalid() {
    fails_with(ProblemCode::SchemaInvalid, |value| {
        at(value, "/contributions/2")["view"] = json!({ "widgets": [] });
    });
    let mut progress = fixture(WORK_PROGRESS);
    *at(&mut progress, "/contributions/8/everySeconds") = json!(59);
    assert_eq!(codes_with(&progress, &[]), vec![ProblemCode::SchemaInvalid]);
    fails_with(ProblemCode::SchemaInvalid, |value| {
        *at(value, "/execution") = json!({ "kind": "declarative" });
    });
    fails_with(ProblemCode::SchemaInvalid, |value| {
        at(value, "/contributions/6/inputSchema")["oneOf"] = json!([]);
    });
    fails_with(ProblemCode::SchemaInvalid, |value| {
        *at(value, "/contributions/10/events/0") = json!("session.blocked");
    });
    fails_with(ProblemCode::SchemaInvalid, |value| {
        *at(value, "/locales/supported") = json!(["en"]);
    });
}

#[test]
fn a_foreign_publisher_prefix_is_id_namespace_mismatch() {
    fails_with(ProblemCode::IdNamespaceMismatch, |value| {
        *at(value, "/id") = json!("acme.team-tasks")
    });
}

#[test]
fn an_empty_range_is_compat_range_empty() {
    fails_with(ProblemCode::CompatRangeEmpty, |value| {
        *at(value, "/compatibility/sdk/below") = json!("0.1.0");
    });
}

#[test]
fn the_host_outside_a_range_names_the_side() {
    fails_with(ProblemCode::SdkTooOld, |value| {
        *at(value, "/compatibility/sdk") = json!({ "min": "0.2.5", "below": "0.3.0" });
    });
    fails_with(ProblemCode::SdkTooNew, |value| {
        *at(value, "/compatibility/sdk") = json!({ "min": "0.0.1", "below": "0.1.0" });
    });
    // The range every package shipped before SDK 0.2.0.
    fails_with(ProblemCode::SdkTooNew, |value| {
        *at(value, "/compatibility/sdk") = json!({ "min": "0.1.0", "below": "0.2.0" });
    });
    fails_with(ProblemCode::RoxTooOld, |value| {
        *at(value, "/compatibility/rox/min") = json!("2026.5.0.0")
    });
    fails_with(ProblemCode::RoxTooNew, |value| {
        *at(value, "/compatibility/rox") = json!({ "min": "2026.1.0.0", "below": "2026.4.28.0" });
    });
    fails_with(ProblemCode::PlatformUnsupported, |value| {
        *at(value, "/platforms") = json!(["ios"])
    });
}

#[test]
fn the_shared_compatibility_table_holds() {
    let table = fixture(COMPATIBILITY_CASES);
    // The TypeScript SDK checks its constants against the same block.
    assert_eq!(
        table["thisHost"],
        json!({ "sdk": SDK_VERSION, "manifestFormat": MANIFEST_FORMAT, "features": HOST_FEATURES })
    );
    // The TypeScript SDK reports each of these bounds as `schema_invalid`.
    for malformed in table["malformedVersions"].as_array().unwrap() {
        assert!(
            SemVer::parse(malformed.as_str().unwrap()).is_err(),
            "{malformed}"
        );
    }
    let cases = table["cases"].as_array().expect("cases is a list");
    assert!(cases.len() > 10);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let compatibility = &case["compatibility"];
        let sdk = SemVerRange {
            min: SemVer::parse(compatibility["sdk"]["min"].as_str().unwrap()).unwrap(),
            below: SemVer::parse(compatibility["sdk"]["below"].as_str().unwrap()).unwrap(),
        };
        let format = compatibility["manifestFormat"]
            .as_u64()
            .map(|format| u32::try_from(format).unwrap());
        let requires: Vec<&str> = compatibility["requires"]
            .as_array()
            .map(|names| names.iter().map(|name| name.as_str().unwrap()).collect())
            .unwrap_or_default();
        let host = HostApi {
            sdk: SemVer::parse(case["host"]["sdk"].as_str().unwrap()).unwrap(),
            features: case["host"]["features"]
                .as_array()
                .unwrap()
                .iter()
                .map(|name| name.as_str().unwrap().to_owned())
                .collect(),
        };
        let found: Vec<Value> = check_api_fit(&sdk, format, requires, &host)
            .iter()
            .map(|problem| json!({ "code": problem.code.as_str(), "place": problem.place }))
            .collect();
        assert_eq!(Value::Array(found), case["problems"], "{name}");
    }
}

#[test]
fn a_manifest_without_the_new_fields_is_format_1_and_needs_no_feature() {
    let manifest = decoded(TEAM_TASKS);
    assert_eq!(manifest.compatibility.manifest_format, None);
    assert!(manifest.compatibility.requires.is_empty());
    assert_eq!(
        check_manifest_format(manifest.compatibility.manifest_format),
        None
    );
    // Writing it back adds neither field.
    let written = serde_json::to_value(&manifest).unwrap();
    assert_eq!(
        written["compatibility"],
        fixture(TEAM_TASKS)["compatibility"]
    );

    let mut value = fixture(TEAM_TASKS);
    at(&mut value, "/compatibility")["manifestFormat"] = json!(1);
    assert_eq!(codes_with(&value, &[]), vec![]);
}

#[test]
fn a_newer_manifest_format_is_refused_before_its_members_are_read() {
    let mut value = fixture(TEAM_TASKS);
    at(&mut value, "/compatibility")["manifestFormat"] = json!(2);
    // A member only format 2 knows would otherwise be the reported problem.
    value["documentFormats"] = json!([]);
    let problems = decode_manifest(&value).unwrap_err();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].code, ProblemCode::SchemaInvalid);
    assert_eq!(problems[0].place, "compatibility.manifestFormat");

    fails_with(ProblemCode::SchemaInvalid, |value| {
        at(value, "/compatibility")["manifestFormat"] = json!(0);
    });
    fails_with(ProblemCode::SchemaInvalid, |value| {
        at(value, "/compatibility")["manifestFormat"] = json!("1");
    });
}

#[test]
fn a_required_host_feature_is_checked_apart_from_the_sdk() {
    let mut value = fixture(TEAM_TASKS);
    at(&mut value, "/compatibility")["requires"] = json!(["documentProvider"]);
    let manifest = decode_manifest(&value).unwrap();
    let (exports, messages) = module_for(&manifest);
    let validate_on = |api: HostApi| {
        validate(ValidationInput {
            manifest: &value,
            host: &HostFacts { api, ..host() },
            exports: &exports,
            messages: &messages,
            profile: &[],
        })
    };

    // A host without the feature refuses the release, typed.
    let mut without_documents = HostApi::current();
    without_documents.features.clear();
    let problems = validate_on(without_documents).unwrap_err();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].code, ProblemCode::CapabilityUnavailable);
    assert_eq!(problems[0].place, "compatibility.requires[0]");

    // This build provides it.
    assert!(validate_on(HostApi::current()).is_ok());

    // An unknown name refuses the release too, and a malformed one is a schema problem.
    fails_with(ProblemCode::CapabilityUnavailable, |value| {
        at(value, "/compatibility")["requires"] = json!(["teleport"]);
    });
    fails_with(ProblemCode::SchemaInvalid, |value| {
        at(value, "/compatibility")["requires"] = json!(["document-provider"]);
    });
}

#[test]
fn every_bundled_manifest_fits_the_host_sdk() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut paths = vec![root.join("extensions/rox.control-package/rox-extension.json")];
    for package in std::fs::read_dir(root.join("apps/web/src/extensions")).unwrap() {
        let dir = package.unwrap().path();
        for path in [
            dir.join("rox-extension.json"),
            dir.join("previous/rox-extension.json"),
        ] {
            if path.is_file() {
                paths.push(path);
            }
        }
    }
    assert!(paths.len() > 100, "found {} manifests", paths.len());
    for path in paths {
        let value: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let manifest = decode_manifest(&value)
            .unwrap_or_else(|problems| panic!("{}: {problems:?}", path.display()));
        let compatibility = &manifest.compatibility;
        let mut with_documents = HostApi::current();
        with_documents
            .features
            .insert("documentProvider".to_owned());
        for host in [HostApi::current(), with_documents] {
            assert_eq!(
                check_api_fit(
                    &compatibility.sdk,
                    compatibility.manifest_format,
                    compatibility.requires.iter().map(HostFeature::as_str),
                    &host,
                ),
                vec![],
                "{}",
                path.display()
            );
        }
        for contribution in &manifest.contributions {
            if let Contribution::Panel {
                icon: Some(icon), ..
            }
            | Contribution::ObjectAction {
                icon: Some(icon), ..
            } = contribution
            {
                assert!(
                    ICON_NAMES.contains(&icon.as_str()),
                    "{}: unknown icon {icon}",
                    path.display()
                );
            }
        }
    }
}

#[test]
fn a_module_without_an_entry_or_a_handler_is_refused() {
    let value = fixture(TEAM_TASKS);
    let manifest = decode_manifest(&value).unwrap();
    let (mut exports, messages) = module_for(&manifest);
    let run = |exports: &ModuleExports| {
        let input = ValidationInput {
            manifest: &value,
            host: &host(),
            exports,
            messages: &messages,
            profile: &[],
        };
        validate(input)
            .unwrap_err()
            .iter()
            .map(|problem| problem.code)
            .collect::<Vec<_>>()
    };
    exports.web.as_mut().unwrap().remove("taskRunsPanel");
    assert_eq!(run(&exports), vec![ProblemCode::HandlerMissing]);
    exports.server = None;
    assert_eq!(
        run(&exports),
        vec![ProblemCode::HandlerMissing, ProblemCode::EntryMissing]
    );
}

#[test]
fn registration_rules() {
    fails_with(ProblemCode::RegistrationDuplicateId, |value| {
        *at(value, "/contributions/1/id") = json!("delegate-task");
    });
    fails_with(ProblemCode::RegistrationUnknownPart, |value| {
        at(value, "/contributions/4")["part"] = json!("nowhere");
    });
    fails_with(ProblemCode::ChatCardUnknownTool, |value| {
        *at(value, "/contributions/3/tool") = json!("missing")
    });
    fails_with(ProblemCode::SchemaInvalid, |value| {
        let panel = value["contributions"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|c| c["kind"] == "panel")
            .unwrap();
        panel["icon"] = json!("not-an-icon");
    });
    let mut known = fixture(TEAM_TASKS);
    for contribution in known["contributions"].as_array_mut().unwrap() {
        if contribution["kind"] == "panel" {
            contribution["icon"] = json!("terminal");
        }
    }
    assert_eq!(codes_with(&known, &[]), vec![]);
}

#[test]
fn the_icon_names_are_sorted_and_unique() {
    let mut sorted = ICON_NAMES.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted, ICON_NAMES);
}

fn rail_panel(id: &str) -> Value {
    json!({ "kind": "panel", "id": id, "titleKey": "card_name", "placement": "rail", "handler": "taskRunsPanel" })
}

#[test]
fn the_rail_holds_four_extension_panels() {
    let holders: Vec<ExtensionManifest> = ["rox.rail-a", "rox.rail-b", "rox.rail-c", "rox.rail-d"]
        .into_iter()
        .map(|id| {
            other(id, |value| {
                value["contributions"]
                    .as_array_mut()
                    .unwrap()
                    .push(rail_panel("rail"))
            })
        })
        .collect();
    let add_rail = |value: &mut Value| {
        value["contributions"]
            .as_array_mut()
            .unwrap()
            .push(rail_panel("rail"))
    };
    fails_beside(ProblemCode::RegistrationSlotTaken, &holders, add_rail);

    // Three taken: the fourth fits.
    let mut fits = fixture(TEAM_TASKS);
    add_rail(&mut fits);
    assert_eq!(codes_with(&fits, &holders[..3]), vec![]);

    // A package without a rail panel is never refused for the rail.
    assert_eq!(codes_with(&fixture(TEAM_TASKS), &holders), vec![]);

    // An update of a package already on the rail keeps its place.
    let mut previous = fixture(TEAM_TASKS);
    add_rail(&mut previous);
    let mut profile = holders.clone();
    profile.push(decode_manifest(&previous).unwrap());
    assert_eq!(codes_with(&fits, &profile), vec![]);
}

#[test]
fn data_and_text_rules() {
    fails_with(ProblemCode::SettingsDuplicateKey, |value| {
        let first = value["settings"][0].clone();
        value["settings"].as_array_mut().unwrap().push(first);
    });
    fails_with(ProblemCode::MigrationsNotContiguous, |value| {
        value["dataVersion"] = json!(2)
    });

    let value = fixture(TEAM_TASKS);
    let manifest = decode_manifest(&value).unwrap();
    let (exports, mut messages) = module_for(&manifest);
    messages.ru.remove("card_name");
    let input = ValidationInput {
        manifest: &value,
        host: &host(),
        exports: &exports,
        messages: &messages,
        profile: &[],
    };
    let codes: BTreeSet<_> = validate(input)
        .unwrap_err()
        .iter()
        .map(|problem| problem.code)
        .collect();
    assert_eq!(codes, BTreeSet::from([ProblemCode::LocaleMissingMessage]));
}

#[test]
fn capability_rules() {
    fails_with(ProblemCode::CapabilityUnknown, |value| {
        *at(value, "/permissions/0/capability") = json!("conversation.read");
    });
    fails_with(ProblemCode::CapabilityUnknown, |value| {
        *at(value, "/contributions/6/requires/0") = json!("tasks.everything");
    });
    fails_with(ProblemCode::CapabilityUnavailable, |value| {
        value["permissions"].as_array_mut().unwrap().push(
            json!({ "capability": "computer.control", "reasonKey": "perm_tasks_read_reason" }),
        );
    });
    fails_with(ProblemCode::ToolRequiresUndeclared, |value| {
        *at(value, "/contributions/6/requires/2") = json!("messages.write");
    });
}

fn other(id: &str, change: impl FnOnce(&mut Value)) -> ExtensionManifest {
    let mut value = fixture(INTERACTIVE_ANSWERS);
    value["id"] = json!(id);
    change(&mut value);
    decode_manifest(&value).expect("the other package decodes")
}

fn fails_beside(code: ProblemCode, profile: &[ExtensionManifest], change: impl FnOnce(&mut Value)) {
    let mut value = fixture(TEAM_TASKS);
    change(&mut value);
    assert_eq!(codes_with(&value, profile), vec![code]);
}

#[test]
fn set_rules_over_the_profile() {
    let dependency =
        json!([{ "id": "rox.helper", "version": { "min": "1.0.0", "below": "2.0.0" } }]);
    fails_beside(ProblemCode::DependencyMissing, &[], |value| {
        value["dependencies"] = dependency.clone()
    });
    fails_beside(
        ProblemCode::DependencyVersionOutOfRange,
        &[other("rox.helper", |_| {})],
        |value| {
            value["dependencies"] = dependency.clone();
        },
    );

    let back = json!([{ "id": "rox.team-tasks", "version": { "min": "0.1.0", "below": "0.2.0" } }]);
    let helper = other("rox.helper", |value| value["dependencies"] = back);
    fails_beside(ProblemCode::DependencyCycle, &[helper], |value| {
        value["dependencies"] =
            json!([{ "id": "rox.helper", "version": { "min": "0.1.0", "below": "0.2.0" } }]);
    });

    let conflicting = other("rox.helper", |value| {
        value["conflicts"] = json!([{ "id": "rox.team-tasks", "reasonKey": "card_name" }]);
    });
    fails_beside(ProblemCode::ConflictDeclared, &[conflicting], |_| {});

    let adapter = json!({ "kind": "executorAdapter", "id": "shell", "titleKey": "card_name", "scheme": "shell", "handler": "shellAdapter" });
    let holder = other("rox.helper", |value| {
        value["contributions"]
            .as_array_mut()
            .unwrap()
            .push(adapter.clone())
    });
    fails_beside(ProblemCode::RegistrationSlotTaken, &[holder], |value| {
        value["contributions"]
            .as_array_mut()
            .unwrap()
            .push(adapter.clone());
    });
}

/// The control manifest plus a provider of `html` documents that edits them
/// and lists the agent tool `runs`, with the feature and permissions it needs.
fn with_provider(value: &mut Value) {
    at(value, "/compatibility")["requires"] = json!(["documentProvider"]);
    let permissions = value["permissions"].as_array_mut().unwrap();
    permissions
        .push(json!({ "capability": "documents.read", "reasonKey": "perm_tasks_read_reason" }));
    permissions.push(json!({ "capability": "documents.write", "reasonKey": "perm_tasks_read_reason", "optional": true }));
    value["contributions"].as_array_mut().unwrap().push(json!({
        "kind": "documentProvider",
        "id": "deck",
        "titleKey": "deckEditor",
        "formats": [{ "fileType": "html", "version": 1 }],
        "capabilities": ["preview", "edit", "agentTools"],
        "agentTools": ["runs"],
        "handler": "deckEditor"
    }));
}

fn provider_fails_with(code: ProblemCode, change: impl FnOnce(&mut Value)) {
    fails_with(code, |value| {
        with_provider(value);
        change(value);
    });
}

const PROVIDER: &str = "/contributions/12";

#[test]
fn a_document_provider_validates_with_its_feature() {
    let mut value = fixture(TEAM_TASKS);
    with_provider(&mut value);
    assert_eq!(
        *at(&mut value, &format!("{PROVIDER}/kind")),
        "documentProvider"
    );
    assert_eq!(codes_with(&value, &[]), vec![]);
    let manifest = decode_manifest(&value).unwrap();
    assert!(
        manifest
            .handlers_on(RunsOn::Web)
            .iter()
            .any(|name| name.as_str() == "deckEditor")
    );

    // Without the feature an older host could not tell why it fails to decode.
    let mut without = value.clone();
    at(&mut without, "/compatibility")["requires"] = json!([]);
    let problems = decode_manifest(&without).unwrap_err();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].code, ProblemCode::SchemaInvalid);
    assert_eq!(problems[0].place, "compatibility.requires");
}

#[test]
fn a_web_background_task_runs_on_demand_with_its_feature() {
    let mut value = fixture(TEAM_TASKS);
    at(&mut value, "/compatibility")["requires"] = json!(["taskRuns"]);
    value["contributions"].as_array_mut().unwrap().push(json!({
        "kind": "backgroundTask",
        "id": "export-deck",
        "runsOn": "web",
        "requires": ["tasks.read"],
        "handler": "exportDeck"
    }));
    assert_eq!(codes_with(&value, &[]), vec![]);
    let manifest = decode_manifest(&value).unwrap();
    assert!(
        manifest
            .handlers_on(RunsOn::Web)
            .iter()
            .any(|name| name.as_str() == "exportDeck")
    );
    assert!(
        !manifest
            .handlers_on(RunsOn::Server)
            .iter()
            .any(|name| name.as_str() == "exportDeck")
    );

    let place = |value: &Value| decode_manifest(value).unwrap_err()[0].place.clone();
    let mut without = value.clone();
    at(&mut without, "/compatibility")["requires"] = json!([]);
    assert_eq!(place(&without), "compatibility.requires");
    // A web task is never scheduled.
    let mut scheduled = value.clone();
    let task = value["contributions"].as_array().unwrap().len() - 1;
    at(&mut scheduled, &format!("/contributions/{task}"))["everySeconds"] = json!(300);
    assert_eq!(
        place(&scheduled),
        format!("contributions[{task}].everySeconds")
    );
}

#[test]
fn document_provider_shape_rules() {
    let shape = |change: fn(&mut Value)| provider_fails_with(ProblemCode::SchemaInvalid, change);
    shape(|value| *at(value, &format!("{PROVIDER}/formats")) = json!([]));
    shape(|value| *at(value, &format!("{PROVIDER}/formats/0/fileType")) = json!("HTML"));
    shape(|value| *at(value, &format!("{PROVIDER}/formats/0/version")) = json!(0));
    shape(|value| {
        *at(value, &format!("{PROVIDER}/formats")) =
            json!([{ "fileType": "html", "version": 1 }, { "fileType": "html", "version": 2 }]);
    });
    shape(|value| {
        *at(value, &format!("{PROVIDER}/capabilities")) = json!(["export", "agentTools"])
    });
    shape(|value| {
        *at(value, &format!("{PROVIDER}/capabilities")) =
            json!(["preview", "preview", "agentTools"])
    });
    shape(|value| {
        *at(value, &format!("{PROVIDER}/capabilities")) = json!(["preview", "print", "agentTools"])
    });
    // `agentTools` lists tools exactly when the capability is declared, and
    // only tools of this package.
    shape(|value| *at(value, &format!("{PROVIDER}/capabilities")) = json!(["preview", "edit"]));
    shape(|value| {
        at(value, PROVIDER)
            .as_object_mut()
            .unwrap()
            .remove("agentTools");
    });
    shape(|value| *at(value, &format!("{PROVIDER}/agentTools")) = json!(["nope"]));
    shape(|value| {
        at(value, PROVIDER)
            .as_object_mut()
            .unwrap()
            .remove("handler");
    });
}

fn without(value: &mut Value, capability: &str) {
    value["permissions"]
        .as_array_mut()
        .unwrap()
        .retain(|permission| permission["capability"] != capability);
}

#[test]
fn document_provider_permissions() {
    let undeclared =
        |change: fn(&mut Value)| provider_fails_with(ProblemCode::ToolRequiresUndeclared, change);
    // Every provider reads the documents it opens: a required permission.
    undeclared(|value| without(value, "documents.read"));
    undeclared(|value| {
        let permissions = value["permissions"].as_array_mut().unwrap();
        let read = permissions
            .iter_mut()
            .find(|p| p["capability"] == "documents.read")
            .unwrap();
        read["optional"] = json!(true);
    });
    // Editing, creating or importing writes: the permission must be declared,
    // and it may stay optional, so a person can grant view only.
    undeclared(|value| without(value, "documents.write"));
    for writes in ["create", "import"] {
        let mut value = fixture(TEAM_TASKS);
        with_provider(&mut value);
        without(&mut value, "documents.write");
        at(&mut value, "/compatibility")["requires"] =
            json!(["documentProvider", "documentCreate"]);
        *at(&mut value, &format!("{PROVIDER}/capabilities")) =
            json!(["preview", writes, "agentTools"]);
        assert_eq!(
            codes_with(&value, &[]),
            vec![ProblemCode::ToolRequiresUndeclared],
            "{writes}"
        );
    }
    // Creating needs `Host.documents`, so an older host refuses the release.
    let mut creator = fixture(TEAM_TASKS);
    with_provider(&mut creator);
    *at(&mut creator, &format!("{PROVIDER}/capabilities")) =
        json!(["preview", "create", "agentTools"]);
    assert_eq!(codes_with(&creator, &[]), vec![ProblemCode::SchemaInvalid]);
    let mut viewer = fixture(TEAM_TASKS);
    with_provider(&mut viewer);
    without(&mut viewer, "documents.write");
    *at(&mut viewer, &format!("{PROVIDER}/capabilities")) =
        json!(["preview", "export", "templates", "agentTools"]);
    assert_eq!(codes_with(&viewer, &[]), vec![]);
}

#[test]
fn one_provider_opens_each_file_type() {
    let provider = |file_type: &str| {
        json!({
            "kind": "documentProvider", "id": "viewer", "titleKey": "card_name",
            "formats": [{ "fileType": file_type, "version": 1 }],
            "capabilities": ["preview"], "handler": "viewer"
        })
    };
    let holder = |file_type: &str| {
        let contribution = provider(file_type);
        other("rox.helper", move |value| {
            at(value, "/compatibility")["requires"] = json!(["documentProvider"]);
            value["contributions"]
                .as_array_mut()
                .unwrap()
                .push(contribution);
        })
    };
    let mut value = fixture(TEAM_TASKS);
    with_provider(&mut value);
    let problems = {
        let manifest = decode_manifest(&value).unwrap();
        let (exports, messages) = module_for(&manifest);
        validate(ValidationInput {
            manifest: &value,
            host: &host(),
            exports: &exports,
            messages: &messages,
            profile: &[holder("html")],
        })
        .unwrap_err()
    };
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].code, ProblemCode::RegistrationSlotTaken);
    assert_eq!(problems[0].place, "contributions[12].formats[0].fileType");
    assert_eq!(codes_with(&value, &[holder("md")]), vec![]);
    // Two providers of one package may not share a type either.
    value["contributions"]
        .as_array_mut()
        .unwrap()
        .push(provider("html"));
    assert_eq!(
        codes_with(&value, &[]),
        vec![ProblemCode::RegistrationSlotTaken]
    );
}

#[test]
fn tool_names_collide_after_replacement() {
    // `rox.team-tasks` and `rox-team.tasks` both give `ext__rox_team_tasks__runs`.
    let twin = other("rox-team.tasks", |value| {
        value["publisher"]["id"] = json!("rox-team");
        *at(value, "/contributions/0/id") = json!("runs");
        *at(value, "/contributions/1/tool") = json!("runs");
    });
    fails_beside(ProblemCode::ToolNameCollision, &[twin], |_| {});
    let progress = decoded(WORK_PROGRESS);
    let tool = progress.agent_tools().next().unwrap();
    assert_eq!(
        model_tool_name(&progress.id, tool.id),
        "ext__rox_work_progress__progress_tree"
    );
}

#[test]
fn an_update_ignores_the_release_it_replaces() {
    let previous = decoded(TEAM_TASKS);
    assert_eq!(codes_with(&fixture(TEAM_TASKS), &[previous]), vec![]);
}

#[test]
fn problems_never_quote_the_manifest() {
    let mut value = fixture(TEAM_TASKS);
    value["publisher"]["name"] = json!(["SECRET-sk-123"]);
    let problems = decode_manifest(&value).unwrap_err();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].place, "publisher.name");
    assert!(!problems[0].to_string().contains("SECRET"));

    value["publisher"]["name"] = json!("Rox");
    *at(&mut value, "/id") = json!("SECRET.Bad");
    let problems = decode_manifest(&value).unwrap_err();
    assert!(
        !problems[0].to_string().contains("SECRET"),
        "{}",
        problems[0]
    );
}

#[test]
fn an_oversized_manifest_is_refused_before_parsing() {
    let bytes = vec![b' '; MAX_MANIFEST_BYTES + 1];
    let problems = decode_manifest_bytes(&bytes).unwrap_err();
    assert_eq!(problems[0].code, ProblemCode::SchemaInvalid);
}

#[test]
fn codes_and_capabilities_keep_their_wire_names() {
    for code in ProblemCode::ALL {
        assert_eq!(serde_json::to_value(code).unwrap(), json!(code.as_str()));
    }
    for capability in Capability::ALL {
        assert_eq!(
            serde_json::to_value(capability).unwrap(),
            json!(capability.as_str())
        );
    }
    let enforced = Capability::ALL
        .iter()
        .filter(|c| c.status() == CapabilityStatus::Enforced)
        .count();
    let executor = Capability::ALL
        .iter()
        .filter(|c| c.status() == CapabilityStatus::Executor)
        .count();
    let reserved = Capability::ALL
        .iter()
        .filter(|c| c.status() == CapabilityStatus::Reserved)
        .count();
    assert_eq!(
        (Capability::ALL.len(), enforced, executor, reserved),
        (34, 25, 3, 6)
    );
}

#[test]
fn versions_compare_as_tuples() {
    let rox = |text| RoxVersion::parse(text).unwrap();
    assert!(rox("2026.10.1.0") > rox("2026.9.30.0"));
    assert!(RoxVersion::parse("v2026.4.28.0").is_err());
    assert!(RoxVersion::parse("2026.4.28").is_err());
    assert!(SemVer::parse("0.1.0+build").is_err());
    assert_eq!(rox("2026.4.28.0").to_string(), "2026.4.28.0");
}

#[test]
fn the_schema_rejects_unknown_members_and_names_the_kinds() {
    let schema = manifest_schema();
    assert_eq!(schema["title"], json!("RoxExtensionManifest"));
    assert_eq!(schema["additionalProperties"], json!(false));
    let text = schema.to_string();
    for kind in [
        "panel",
        "objectAction",
        "command",
        "settingsPage",
        "chatCard",
        "eventHandler",
        "agentTool",
        "backgroundTask",
        "executorAdapter",
        "beforeToolCallAdvisor",
        "styleSlot",
        "sidebarGroup",
        "slot",
        "contentTransform",
        "agentSkill",
        "agentInstructions",
        "mcpServer",
    ] {
        assert!(
            text.contains(&format!("\"const\":\"{kind}\"")),
            "{kind} is in the schema"
        );
    }
}

#[test]
fn v02_contributions_and_capabilities_validate() {
    let v02_manifest = json!({
        "manifestVersion": "0.2",
        "id": "rox.core-v02-sample",
        "publisher": { "id": "rox", "name": "Rox" },
        "version": "0.2.0",
        "display": {
            "nameKey": "card_name",
            "summaryKey": "card_summary",
            "descriptionKey": "card_description"
        },
        "compatibility": {
            "rox": { "min": "2026.4.28.0", "below": "2027.1.0.0" },
            "sdk": { "min": "0.2.0", "below": "0.3.0" }
        },
        "platforms": ["web", "desktop"],
        "locales": { "namespace": "extCoreV02Sample", "supported": ["en", "ru"] },
        "execution": { "kind": "bundled", "web": true, "server": true },
        "contributions": [
            {
                "kind": "beforeToolCallAdvisor",
                "id": "policy-advisor",
                "titleKey": "advisor_title",
                "toolFilters": ["bash", "ext__*"],
                "timeoutMs": 250,
                "handler": "adviseToolCall"
            },
            {
                "kind": "styleSlot",
                "id": "chat-theme",
                "titleKey": "style_title",
                "slot": "chat-surface",
                "allowedTokens": ["--rox-chat-bg", "--rox-chat-bubble-radius"],
                "tokens": {
                    "--rox-chat-bg": "#18181b",
                    "--rox-chat-bubble-radius": "12px"
                }
            },
            {
                "kind": "sidebarGroup",
                "id": "conv-groups",
                "titleKey": "sidebar_title",
                "target": "conversations",
                "supportsBulkActions": true,
                "handler": "groupConversations"
            },
            {
                "kind": "eventHandler",
                "id": "on-interrupt",
                "events": ["session.turn-interrupted"],
                "runsOn": "server",
                "handler": "handleInterrupt"
            }
        ],
        "permissions": [
            {
                "capability": "secrets.use",
                "reasonKey": "perm_secrets",
                "scope": {
                    "kind": "secretOperation",
                    "allowedHosts": ["api.gitlab.com"],
                    "operations": ["mr-sync"]
                }
            },
            {
                "capability": "memory.read",
                "reasonKey": "perm_mem_read",
                "scope": { "kind": "project" }
            },
            {
                "capability": "sessions.read",
                "reasonKey": "perm_sess_read"
            },
            {
                "capability": "sessions.share",
                "reasonKey": "perm_sess_share"
            },
            {
                "capability": "catalog.propose",
                "reasonKey": "perm_cat_propose",
                "scope": { "kind": "curatorQueue" }
            }
        ],
        "remoteMcp": [
            {
                "connection": "linear",
                "readTools": ["list_issues"],
                "writeTools": ["create_issue"]
            }
        ],
        "license": "MIT",
        "source": { "kind": "original" }
    });
    let manifest = decode_manifest(&v02_manifest).expect("v0.2 manifest decodes");
    let (exports, messages) = module_for(&manifest);
    let result = validate(ValidationInput {
        manifest: &v02_manifest,
        host: &host(),
        exports: &exports,
        messages: &messages,
        profile: &[],
    });
    assert!(result.is_ok(), "{result:?}");
}

#[test]
fn v02_security_shape_guards_reject_unsafe_manifests() {
    // 1. secrets.use without allowedHosts is rejected.
    let mut bad_secret = fixture(TEAM_TASKS);
    bad_secret["permissions"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "capability": "secrets.use", "reasonKey": "perm_tasks_read_reason" }));
    assert_eq!(
        codes_with(&bad_secret, &[]),
        vec![ProblemCode::SchemaInvalid]
    );

    // 2. styleSlot rejects CSS injection (`url(...)`) and non-allowlisted tokens.
    let mut bad_css = fixture(TEAM_TASKS);
    bad_css["contributions"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "kind": "styleSlot",
            "id": "bad-style",
            "titleKey": "card_name",
            "slot": "chat-surface",
            "allowedTokens": ["--rox-chat-bg"],
            "tokens": { "--rox-chat-bg": "url(https://evil.example/x.png)" }
        }));
    assert_eq!(codes_with(&bad_css, &[]), vec![ProblemCode::SchemaInvalid]);

    // 3. beforeToolCallAdvisor timeout above 500ms is rejected.
    let mut bad_advisor = fixture(TEAM_TASKS);
    bad_advisor["contributions"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "kind": "beforeToolCallAdvisor",
            "id": "slow-advisor",
            "titleKey": "card_name",
            "timeoutMs": 5000,
            "handler": "slowAdvise"
        }));
    assert_eq!(
        codes_with(&bad_advisor, &[]),
        vec![ProblemCode::SchemaInvalid]
    );

    // 4. memory.read with Team scope (must be Project) is rejected.
    let mut bad_mem = fixture(TEAM_TASKS);
    bad_mem["permissions"].as_array_mut().unwrap().push(json!({
        "capability": "memory.read",
        "reasonKey": "perm_tasks_read_reason",
        "scope": { "kind": "team" }
    }));
    assert_eq!(codes_with(&bad_mem, &[]), vec![ProblemCode::SchemaInvalid]);

    // 5. remoteMcp overlapping readTools and writeTools is rejected.
    let mut bad_mcp = fixture(TEAM_TASKS);
    bad_mcp["remoteMcp"] = json!([{
        "connection": "linear",
        "readTools": ["get_issue"],
        "writeTools": ["get_issue"]
    }]);
    assert_eq!(codes_with(&bad_mcp, &[]), vec![ProblemCode::SchemaInvalid]);
}

#[test]
fn model_call_allows_team_scope_and_model_limits_are_bounded() {
    assert!(
        Capability::ModelCall
            .scope_forms()
            .contains(&ScopeForm::Entities)
    );
    assert!(
        Capability::ModelCall
            .scope_forms()
            .contains(&ScopeForm::Team)
    );

    let mut value = fixture(WORK_PROGRESS);
    value["permissions"] = json!([
        {
            "capability": "sessions.read",
            "reasonKey": "perm_sessions_reason",
            "scope": { "kind": "team" }
        },
        {
            "capability": "model.call",
            "reasonKey": "perm_model_reason",
            "scope": { "kind": "team" }
        }
    ]);
    value["limits"] = json!({
        "modelCallsPerRun": 1,
        "modelResponseBytes": 32768
    });
    assert!(decode_manifest(&value).is_ok());

    value["limits"] = json!({
        "modelCallsPerRun": 2,
        "modelResponseBytes": 70000
    });
    let problems = decode_manifest(&value).unwrap_err();
    assert!(
        problems
            .iter()
            .any(|p| p.place == "limits.modelCallsPerRun")
    );
    assert!(
        problems
            .iter()
            .any(|p| p.place == "limits.modelResponseBytes")
    );
}

#[test]
fn web_event_names_match_host_bus() {
    let mut value = fixture(TEAM_TASKS);
    *at(&mut value, "/contributions/11/events") =
        json!(["session.updated", "object.opened", "notification.received"]);
    assert_eq!(codes_with(&value, &[]), vec![]);

    fails_with(ProblemCode::SchemaInvalid, |v| {
        *at(v, "/contributions/11/events/0") = json!("agent.session.updated");
    });
}

#[test]
fn two_dot_package_ids_validate() {
    for valid in [
        "rox.team-tasks",
        "rox.agent-session-inspector",
        "rox.ext-catalog-sources",
        "rox.agent.action-review",
        "rox.connector.tencent-docs",
        "rox.ext.deepseek-chat-import",
    ] {
        let parsed = PackageId::parse(valid).expect("1-dot and 2-dot package ids are valid");
        assert_eq!(parsed.publisher(), "rox");
    }
    assert!(PackageId::parse("rox.a.b.c").is_err());
    assert!(PackageId::parse("rox").is_err());
}

/// A web package with the given contributions and required permissions.
fn surface_manifest(contributions: Value, permissions: &[&str]) -> Value {
    json!({
        "manifestVersion": "0.2",
        "id": "rox.surface-sample",
        "publisher": { "id": "rox", "name": "Rox" },
        "version": "0.2.0",
        "display": {
            "nameKey": "card_name",
            "summaryKey": "card_summary",
            "descriptionKey": "card_description"
        },
        "compatibility": {
            "rox": { "min": "2026.4.28.0", "below": "2027.1.0.0" },
            "sdk": { "min": "0.2.0", "below": "0.3.0" }
        },
        "platforms": ["web"],
        "locales": { "namespace": "extSurfaceSample", "supported": ["en", "ru"] },
        "execution": { "kind": "bundled", "web": true, "server": false },
        "contributions": contributions,
        "permissions": permissions
            .iter()
            .map(|capability| json!({
                "capability": capability,
                "reasonKey": "perm_reason",
                "optional": false
            }))
            .collect::<Vec<_>>(),
        "license": "MIT",
        "source": { "kind": "original" }
    })
}

fn surface_codes(contribution: Value, permissions: &[&str]) -> Vec<ProblemCode> {
    codes_with(&surface_manifest(json!([contribution]), permissions), &[])
}

#[test]
fn a_slot_names_its_mode_and_the_capabilities_of_its_props() {
    let code_block = json!({
        "kind": "slot", "id": "sql-block", "titleKey": "slot_title",
        "slot": "chat-code-block", "mode": "exclusive", "qualifiers": ["sql"],
        "handler": "sqlBlock"
    });
    assert_eq!(
        surface_codes(code_block.clone(), &["messages.read"]),
        vec![]
    );

    // The place fixes the mode.
    let mut additive = code_block.clone();
    additive["mode"] = json!("additive");
    assert_eq!(
        surface_codes(additive, &["messages.read"]),
        vec![ProblemCode::SchemaInvalid]
    );

    // A slot without the capabilities of its props is refused.
    assert_eq!(
        surface_codes(code_block, &[]),
        vec![ProblemCode::ToolRequiresUndeclared]
    );

    // An object slot reads its object types.
    let badge = json!({
        "kind": "slot", "id": "row-badge", "titleKey": "slot_title",
        "slot": "entity-row-badge", "mode": "additive", "objectTypes": ["task"],
        "handler": "rowBadge"
    });
    assert_eq!(surface_codes(badge.clone(), &["tasks.read"]), vec![]);
    assert_eq!(
        surface_codes(badge.clone(), &["documents.read"]),
        vec![ProblemCode::ToolRequiresUndeclared]
    );
    let mut untyped = badge;
    untyped.as_object_mut().unwrap().remove("objectTypes");
    assert_eq!(
        surface_codes(untyped, &[]),
        vec![ProblemCode::SchemaInvalid]
    );

    // An overlay reads no host data; it takes no qualifiers.
    let overlay = json!({
        "kind": "slot", "id": "overlay", "titleKey": "slot_title",
        "slot": "app-overlay", "mode": "additive", "handler": "overlay"
    });
    assert_eq!(surface_codes(overlay.clone(), &[]), vec![]);
    let mut qualified = overlay;
    qualified["qualifiers"] = json!(["sql"]);
    assert_eq!(
        surface_codes(qualified, &[]),
        vec![ProblemCode::SchemaInvalid]
    );
}

#[test]
fn every_slot_place_has_a_wire_name_and_a_mode() {
    for slot in SlotId::ALL {
        let wire = serde_json::to_value(slot).unwrap();
        assert_eq!(wire, json!(slot.as_str()));
        let exclusive = slot.mode() == SlotMode::Exclusive;
        assert_eq!(
            exclusive,
            matches!(
                slot,
                SlotId::ChatCodeBlock
                    | SlotId::DocumentPreview
                    | SlotId::TaskCard
                    | SlotId::ToolResultView
                    | SlotId::MessageDirective
                    | SlotId::DiffRenderer
                    | SlotId::PendingInteraction
                    | SlotId::ProviderIcon
            )
        );
    }
    assert_eq!(SlotId::ALL.len(), 27);
    assert_eq!(
        normalize_document_preview_qualifier(".sqlite"),
        Some("sqlite".to_owned())
    );
    assert_eq!(
        normalize_document_preview_qualifier("report.PARQUET"),
        Some("parquet".to_owned())
    );
    assert_eq!(
        normalize_document_preview_qualifier(".jsonl"),
        Some("jsonl".to_owned())
    );
    assert_eq!(normalize_document_preview_qualifier("../etc"), None);
    for cap in [Capability::MessagesRead, Capability::SecretsUse] {
        assert_eq!(cap.status(), CapabilityStatus::Enforced);
    }
    for target in TransformTarget::ALL {
        assert_eq!(
            serde_json::to_value(target).unwrap(),
            json!(target.as_str())
        );
    }
    assert_eq!(
        holder_key(SlotId::ChatCodeBlock, Some("sql")),
        "chat-code-block:sql"
    );
    assert_eq!(holder_key(SlotId::TaskCard, None), "task-card");
    assert_eq!(
        holder_key(SlotId::MessageDirective, Some("callout")),
        "message-directive:callout"
    );
    assert_eq!(
        holder_key(SlotId::PendingInteraction, Some("tool-approval")),
        "pending-interaction:tool-approval"
    );
    assert_eq!(
        holder_key(SlotId::ProviderIcon, Some("anthropic")),
        "provider-icon:anthropic"
    );
}

#[test]
fn a_content_transform_names_only_fields_of_its_target() {
    let transform = json!({
        "kind": "contentTransform", "id": "hide-done", "titleKey": "transform_title",
        "target": "task-list",
        "ops": [
            { "op": "hideWhere", "when": { "field": "status", "values": ["done"] } },
            { "op": "badgeWhere", "when": { "field": "priority", "values": ["high"] }, "labelKey": "badge_hot" },
            { "op": "relabel", "when": { "field": "status", "values": ["todo"] }, "labelKey": "label_next" },
            { "op": "sortBy", "field": "dueDate", "descending": true },
            { "op": "groupBy", "field": "projectId" }
        ]
    });
    assert_eq!(surface_codes(transform.clone(), &["tasks.read"]), vec![]);
    assert_eq!(
        surface_codes(transform.clone(), &[]),
        vec![ProblemCode::ToolRequiresUndeclared]
    );

    let mut unknown_field = transform.clone();
    unknown_field["ops"][0]["when"]["field"] = json!("secretNotes");
    assert_eq!(
        surface_codes(unknown_field, &["tasks.read"]),
        vec![ProblemCode::SchemaInvalid]
    );

    let mut unknown_op = transform.clone();
    unknown_op["ops"][0]["op"] = json!("runScript");
    assert_eq!(
        surface_codes(unknown_op, &["tasks.read"]),
        vec![ProblemCode::SchemaInvalid]
    );

    let mut empty = transform;
    empty["ops"] = json!([]);
    assert_eq!(
        surface_codes(empty, &["tasks.read"]),
        vec![ProblemCode::SchemaInvalid]
    );
}

fn agent_codes(contribution: Value) -> Vec<ProblemCode> {
    let mut manifest = surface_manifest(json!([contribution]), &[]);
    manifest["remoteMcp"] = json!([{ "connection": "docs", "readTools": ["search"] }]);
    codes_with(&manifest, &[])
}

#[test]
fn agent_context_is_static_text_within_limits() {
    let skill = json!({
        "kind": "agentSkill", "id": "work-cost", "titleKey": "skill_title",
        "name": "Work cost", "description": "Estimate the cost of a task.",
        "markdown": "# Work cost\nRead the task, then call the tool.",
        "when": { "providers": ["anthropic"] }
    });
    assert_eq!(agent_codes(skill.clone()), vec![]);

    let mut oversized = skill.clone();
    oversized["markdown"] = json!("x".repeat(MAX_AGENT_SKILL_BYTES + 1));
    assert_eq!(agent_codes(oversized), vec![ProblemCode::SchemaInvalid]);

    let mut empty = skill.clone();
    empty["name"] = json!(" ");
    assert_eq!(agent_codes(empty), vec![ProblemCode::SchemaInvalid]);

    // Text computed by package code is not a manifest shape.
    let mut computed = skill;
    computed["handler"] = json!("skillText");
    assert_eq!(agent_codes(computed), vec![ProblemCode::SchemaInvalid]);

    let instructions = json!({
        "kind": "agentInstructions", "id": "house-style", "titleKey": "instr_title",
        "text": "Answer in short sentences."
    });
    assert_eq!(agent_codes(instructions.clone()), vec![]);
    let mut long = instructions;
    long["text"] = json!("x".repeat(MAX_AGENT_INSTRUCTIONS_BYTES + 1));
    assert_eq!(agent_codes(long), vec![ProblemCode::SchemaInvalid]);
}

#[test]
fn an_mcp_server_is_https_and_names_its_remote_mcp_entry() {
    let server = json!({
        "kind": "mcpServer", "id": "docs-mcp", "titleKey": "mcp_title",
        "url": "https://mcp.example.com/sse", "connection": "docs"
    });
    assert_eq!(agent_codes(server.clone()), vec![]);
    for url in [
        "http://mcp.example.com/sse",
        "https://",
        "https://user@mcp.example.com",
        "ftp://mcp.example.com",
        "https://mcp.example.com/a b",
    ] {
        let mut plain = server.clone();
        plain["url"] = json!(url);
        assert_eq!(
            agent_codes(plain),
            vec![ProblemCode::SchemaInvalid],
            "{url}"
        );
    }
    let mut unknown = server;
    unknown["connection"] = json!("other");
    assert_eq!(agent_codes(unknown), vec![ProblemCode::SchemaInvalid]);
}

#[test]
fn chat_and_app_places_fix_their_mode_and_capabilities() {
    let place = |slot: &str, mode: &str| {
        json!({
            "kind": "slot", "id": "place", "titleKey": "slot_title",
            "slot": slot, "mode": mode, "handler": "place"
        })
    };
    // Message places read messages; a package without messages.read is refused.
    for slot in ["chat-message-action", "chat-message-meta"] {
        assert_eq!(
            surface_codes(place(slot, "additive"), &["messages.read"]),
            vec![]
        );
        assert_eq!(
            surface_codes(place(slot, "additive"), &[]),
            vec![ProblemCode::ToolRequiresUndeclared]
        );
    }
    // Session places read sessions.
    for slot in [
        "approval-detail",
        "session-row-status",
        "session-row-action",
    ] {
        assert_eq!(
            surface_codes(place(slot, "additive"), &["sessions.read"]),
            vec![]
        );
        assert_eq!(
            surface_codes(place(slot, "additive"), &[]),
            vec![ProblemCode::ToolRequiresUndeclared]
        );
    }
    // Home and settings sections read no host data.
    for slot in ["home-section", "settings-section"] {
        assert_eq!(surface_codes(place(slot, "additive"), &[]), vec![]);
        assert_eq!(
            surface_codes(place(slot, "exclusive"), &[]),
            vec![ProblemCode::SchemaInvalid]
        );
    }
    // A tool's result view is exclusive, keyed by tool name.
    let mut view = place("tool-result-view", "exclusive");
    view["qualifiers"] = json!(["read-document"]);
    assert_eq!(surface_codes(view.clone(), &["messages.read"]), vec![]);
    assert_eq!(
        surface_codes(place("tool-result-view", "additive"), &["messages.read"]),
        vec![ProblemCode::SchemaInvalid]
    );
    assert_eq!(
        holder_key(SlotId::ToolResultView, Some("read-document")),
        "tool-result-view:read-document"
    );
    // Message action places take no qualifiers.
    let mut qualified = place("chat-message-action", "additive");
    qualified["qualifiers"] = json!(["x1"]);
    assert_eq!(
        surface_codes(qualified, &["messages.read"]),
        vec![ProblemCode::SchemaInvalid]
    );
}

#[test]
fn a_composer_source_names_its_role_and_reads_typed_text_only_when_it_must() {
    let source = |role: &str| {
        json!({
            "kind": "composerSource", "id": "source", "titleKey": "slot_title",
            "role": role, "handler": "source"
        })
    };
    for role in ["mention", "slash"] {
        assert_eq!(surface_codes(source(role), &["messages.read"]), vec![]);
        assert_eq!(
            surface_codes(source(role), &[]),
            vec![ProblemCode::ToolRequiresUndeclared]
        );
    }
    for role in ["plus", "banner"] {
        assert_eq!(surface_codes(source(role), &[]), vec![]);
    }
    assert_eq!(
        surface_codes(source("toolbar"), &[]),
        vec![ProblemCode::SchemaInvalid]
    );
    let mut without_handler = source("plus");
    without_handler.as_object_mut().unwrap().remove("handler");
    assert_eq!(
        surface_codes(without_handler, &[]),
        vec![ProblemCode::SchemaInvalid]
    );
}
