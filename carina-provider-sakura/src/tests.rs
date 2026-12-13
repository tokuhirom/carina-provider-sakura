use super::*;
use carina_plugin_sdk::dispatch_create;
use transport::HOST_CREDENTIALS_UNSUPPORTED;

#[test]
fn resource_schemas_validate() {
    let schemas = resource_schemas();
    let types: Vec<&str> = schemas
        .iter()
        .map(|schema| schema.as_schema().resource_type())
        .collect();
    assert_eq!(
        types,
        [
            "security_control.Activation",
            "security_control.EvaluationRule",
            "security_control.AutomatedAction",
            "simple_mq.Queue",
            "kms.Key",
            "secret_manager.Vault",
            "secret_manager.Secret",
            "simple_notification.Destination",
            "simple_notification.Group",
            "simple_notification.Routing",
            "eventbus.ProcessConfiguration",
            "eventbus.Schedule",
            "eventbus.Trigger",
        ]
    );
}

#[test]
fn activation_prevents_destroy_by_default() {
    assert!(
        schema::activation()
            .as_schema()
            .prevents_destroy_by_default()
    );
}

#[test]
fn host_transport_refuses_requests_without_sending_them() {
    let provider = SakuraProvider::default();
    let id = ResourceId {
        provider: PROVIDER_NAME.into(),
        resource_type: schema::ACTIVATION.into(),
        identity: "activation".into(),
    };
    let request = CreateRequest {
        resource: Resource {
            id: id.clone(),
            attributes: BTreeMap::from([(
                "service_principal_id".into(),
                Value::String("100".into()),
            )]),
            directives: Default::default(),
        },
    };
    // The host transport never transmits, so the verdict must be NotCreated.
    let verdict = dispatch_create(&provider, &id, request).unwrap_err();
    assert!(
        format!("{verdict:?}").starts_with("NotCreated("),
        "{verdict:?}"
    );
    assert!(HOST_CREDENTIALS_UNSUPPORTED.contains("SAKURA Cloud credentials"));
}

#[test]
fn unknown_resource_types_are_rejected() {
    let provider = SakuraProvider::default();
    let id = ResourceId {
        provider: PROVIDER_NAME.into(),
        resource_type: "security_control.Nope".into(),
        identity: "x".into(),
    };
    let identifier = AppliedIdentifier::new("x").unwrap();
    assert!(provider.read(&id, &identifier, ReadRequest).is_err());
}

#[test]
fn activation_rejects_foreign_identifiers() {
    let provider = SakuraProvider::default();
    let id = ResourceId {
        provider: PROVIDER_NAME.into(),
        resource_type: schema::ACTIVATION.into(),
        identity: "activation".into(),
    };
    let identifier = AppliedIdentifier::new("other").unwrap();
    assert!(provider.read(&id, &identifier, ReadRequest).is_err());
}
