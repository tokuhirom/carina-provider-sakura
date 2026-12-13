//! `sakura.iam.*` lifecycles against sakumock.

mod support;

use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CarinaProvider, dispatch_create};
use carina_provider_sakura::SakuraProvider;
use std::collections::BTreeMap;
use support::{Sakumock, SignedTransport, create, read, resource_id, update};

const PROJECT: &str = "iam.Project";
const FOLDER: &str = "iam.Folder";
const GROUP: &str = "iam.Group";
const SERVICE_PRINCIPAL: &str = "iam.ServicePrincipal";
const KEY: &str = "iam.ServicePrincipalKey";

/// A throwaway RSA public key; sakumock stores keys verbatim.
const PUBLIC_KEY: &str = "\
-----BEGIN PUBLIC KEY-----
MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA55TLmKrkQEMbUu8Rlyx+
Kw8DcwF6JoRaG+allI7kCpXcUlcmqmqTiPTmvwy4g3mUI2IrKjPj2qmlBXUYuF9E
XGYYNFLNFQh8QbuHshnb/TUmiNuD906P+nqmElv6qVWy4HLyFo858qvoR7NNmKza
aUgqqa1NCMSSGUhHFJNiwUz+81W7QoNO+k1UfSJTFmm69FpCgbyS5dQuSqCbOV+c
AqXr8br3yVUBf9HbFqsXQkTKJ6SfeYpzsbTK46sH3GAO2XfX4gdOqRPV7GAIqH2f
eqCwmfeo7N/qDcZQsPDxs8dkL/LFh6GyyTWbdnwTTFhfVOBKiIu5PofkDKv4D1RI
BQIDAQAB
-----END PUBLIC KEY-----
";

fn iam() -> Option<(Sakumock, SakuraProvider<SignedTransport>)> {
    let mock = Sakumock::start_service("iam")?;
    let provider = SakuraProvider::with_transport(SignedTransport::default())
        .with_iam_endpoint(mock.endpoint());
    Some((mock, provider))
}

fn string(value: &str) -> Value {
    Value::String(value.into())
}

fn attributes(entries: &[(&str, Value)]) -> BTreeMap<String, Value> {
    entries
        .iter()
        .map(|(key, value)| (key.to_string(), value.clone()))
        .collect()
}

fn delete_twice(
    provider: &SakuraProvider<SignedTransport>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) {
    for _ in 0..2 {
        provider
            .delete(id, identifier, DeleteRequest::default())
            .unwrap();
    }
    assert_eq!(read(provider, id, identifier), None);
}

#[test]
fn folder_and_project_lifecycle() {
    let Some((_mock, provider)) = iam() else {
        return;
    };
    let parent_id = resource_id(FOLDER, "parent");
    let (parent, parent_attributes) = create(
        &provider,
        &parent_id,
        attributes(&[("name", string("platform"))]),
    );
    assert_eq!(parent_attributes["folder_id"], string(parent.as_str()));
    assert!(!parent_attributes.contains_key("parent_id"));

    let child_id = resource_id(FOLDER, "child");
    let (child, child_attributes) = create(
        &provider,
        &child_id,
        attributes(&[
            ("name", string("staging")),
            ("description", string("staging projects")),
            ("parent_id", string(parent.as_str())),
        ]),
    );
    assert_eq!(child_attributes["parent_id"], string(parent.as_str()));
    assert_eq!(
        read(&provider, &child_id, &child),
        Some(child_attributes.clone())
    );

    // Rename the child and move it to the top level.
    update(
        &provider,
        &child_id,
        &child,
        &child_attributes,
        vec![
            PatchOp::Replace {
                key: "name".into(),
                value: string("stage"),
            },
            PatchOp::Remove {
                key: "parent_id".into(),
            },
        ],
    )
    .unwrap();
    let observed = read(&provider, &child_id, &child).unwrap();
    assert_eq!(observed["name"], string("stage"));
    assert!(!observed.contains_key("parent_id"), "{observed:?}");

    let project_id = resource_id(PROJECT, "app");
    let (project, project_attributes) = create(
        &provider,
        &project_id,
        attributes(&[
            ("code", string("carina-app")),
            ("name", string("app")),
            ("parent_folder_id", string(parent.as_str())),
        ]),
    );
    assert_eq!(project_attributes["project_id"], string(project.as_str()));
    assert_eq!(project_attributes["code"], string("carina-app"));
    assert_eq!(
        project_attributes["parent_folder_id"],
        string(parent.as_str())
    );
    assert!(project_attributes.contains_key("status"));
    assert_eq!(
        read(&provider, &project_id, &project),
        Some(project_attributes.clone())
    );

    // Rename the project and move it into the child folder.
    update(
        &provider,
        &project_id,
        &project,
        &project_attributes,
        vec![
            PatchOp::Add {
                key: "description".into(),
                value: string("the app"),
            },
            PatchOp::Replace {
                key: "parent_folder_id".into(),
                value: string(child.as_str()),
            },
        ],
    )
    .unwrap();
    let observed = read(&provider, &project_id, &project).unwrap();
    assert_eq!(observed["description"], string("the app"));
    assert_eq!(observed["parent_folder_id"], string(child.as_str()));

    // The code cannot change in place.
    assert!(
        update(
            &provider,
            &project_id,
            &project,
            &observed,
            vec![PatchOp::Replace {
                key: "code".into(),
                value: string("other"),
            }],
        )
        .is_err()
    );

    delete_twice(&provider, &project_id, &project);
    delete_twice(&provider, &child_id, &child);
    delete_twice(&provider, &parent_id, &parent);
}

#[test]
fn group_lifecycle() {
    let Some((_mock, provider)) = iam() else {
        return;
    };
    let id = resource_id(GROUP, "ops");
    let (identifier, attributes) = create(&provider, &id, attributes(&[("name", string("ops"))]));
    assert_eq!(attributes["group_id"], string(identifier.as_str()));
    assert!(attributes.contains_key("created_at"));
    update(
        &provider,
        &id,
        &identifier,
        &attributes,
        vec![PatchOp::Add {
            key: "description".into(),
            value: string("on call"),
        }],
    )
    .unwrap();
    assert_eq!(
        read(&provider, &id, &identifier).unwrap()["description"],
        string("on call")
    );
    delete_twice(&provider, &id, &identifier);
}

#[test]
fn service_principal_and_key_lifecycle() {
    let Some((_mock, provider)) = iam() else {
        return;
    };
    let project_id = resource_id(PROJECT, "sp-home");
    let (project, _) = create(
        &provider,
        &project_id,
        attributes(&[("code", string("carina-sp")), ("name", string("sp home"))]),
    );

    let sp_id = resource_id(SERVICE_PRINCIPAL, "deployer");
    let (sp, sp_attributes) = create(
        &provider,
        &sp_id,
        attributes(&[
            ("name", string("deployer")),
            ("project_id", string(project.as_str())),
        ]),
    );
    assert_eq!(sp_attributes["service_principal_id"], string(sp.as_str()));
    assert_eq!(sp_attributes["project_id"], string(project.as_str()));
    update(
        &provider,
        &sp_id,
        &sp,
        &sp_attributes,
        vec![PatchOp::Replace {
            key: "name".into(),
            value: string("ci deployer"),
        }],
    )
    .unwrap();
    assert_eq!(
        read(&provider, &sp_id, &sp).unwrap()["name"],
        string("ci deployer")
    );

    // Upload a key disabled, then enable it.
    let key_id = resource_id(KEY, "ci");
    let (key, key_attributes) = create(
        &provider,
        &key_id,
        attributes(&[
            ("service_principal_id", string(sp.as_str())),
            ("public_key", string(PUBLIC_KEY)),
            ("enabled", Value::Bool(false)),
        ]),
    );
    let key_uuid = match &key_attributes["key_id"] {
        Value::String(value) => value.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(key.as_str(), format!("{}/{key_uuid}", sp.as_str()));
    assert_eq!(key_attributes["enabled"], Value::Bool(false));
    assert!(key_attributes.contains_key("kid"));
    assert_eq!(read(&provider, &key_id, &key), Some(key_attributes.clone()));
    update(
        &provider,
        &key_id,
        &key,
        &key_attributes,
        vec![PatchOp::Replace {
            key: "enabled".into(),
            value: Value::Bool(true),
        }],
    )
    .unwrap();
    assert_eq!(
        read(&provider, &key_id, &key).unwrap()["enabled"],
        Value::Bool(true)
    );

    delete_twice(&provider, &key_id, &key);
    delete_twice(&provider, &sp_id, &sp);
    delete_twice(&provider, &project_id, &project);
}

#[test]
fn a_key_must_be_a_pem_public_key() {
    let Some((_mock, provider)) = iam() else {
        return;
    };
    let id = resource_id(KEY, "bad");
    let verdict = dispatch_create(
        &provider,
        &id,
        CreateRequest {
            resource: Resource {
                id: id.clone(),
                attributes: attributes(&[
                    ("service_principal_id", string("113700000001")),
                    ("public_key", string("ssh-rsa AAAA")),
                ]),
                directives: Default::default(),
            },
        },
    )
    .unwrap_err();
    assert!(
        format!("{verdict:?}").starts_with("NotCreated(InvalidInput("),
        "{verdict:?}"
    );
}
