use super::*;
use carina_plugin_sdk::dispatch_create;
use transport::MISSING_CREDENTIALS;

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
            "iam.Project",
            "iam.Folder",
            "iam.Group",
            "iam.GroupMembership",
            "iam.ServicePrincipal",
            "iam.ServicePrincipalKey",
            "iam.Policy",
            "iam.OrganizationIdPolicy",
            "object_storage.Bucket",
            "object_storage.BucketEncryptionConfig",
            "object_storage.BucketReplicationConfig",
            "object_storage.Permission",
            "apigw.Subscription",
            "apigw.Service",
            "apigw.Route",
            "apigw.Group",
            "apigw.User",
            "apigw.Domain",
            "apigw.Cert",
            "apigw.Oidc",
            "monitoring_suite.LogStorage",
            "monitoring_suite.MetricStorage",
            "monitoring_suite.TraceStorage",
            "monitoring_suite.LogRouting",
            "monitoring_suite.MetricRouting",
            "monitoring_suite.AlertProject",
            "monitoring_suite.AlertRule",
            "monitoring_suite.AlertLogMeasureRule",
            "monitoring_suite.AlertNotificationTarget",
            "monitoring_suite.AlertNotificationRouting",
            "monitoring_suite.Dashboard",
            "cloudhsm.CloudHSM",
            "cloudhsm.Client",
            "cloudhsm.License",
            "cloudhsm.Peer",
            "networking_suite.SubnetGroup",
            "networking_suite.Subnet",
            "networking_suite.Address",
            "addon.Ai",
            "addon.Datalake",
            "addon.Dwh",
            "addon.Etl",
            "addon.Query",
            "addon.Search",
            "addon.Streaming",
            "addon.Cdn",
            "addon.Ddos",
            "addon.Waf",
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
fn requests_without_credentials_fail_without_being_sent() {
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
    // No key is configured, so nothing is sent and the verdict is NotCreated.
    let verdict = dispatch_create(&provider, &id, request).unwrap_err();
    assert!(
        format!("{verdict:?}").starts_with("NotCreated("),
        "{verdict:?}"
    );
    assert!(MISSING_CREDENTIALS.contains("bearer_token"));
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

#[test]
fn provider_config_declares_the_bearer_token_as_an_optional_secret() {
    use carina_plugin_sdk::core::schema::{ConfigSecrecy, SecretRequirement};
    let config = SakuraProvider::default().provider_config_attribute_types();
    let names: Vec<&String> = config.parts().keys().collect();
    assert_eq!(names, ["bearer_token"]);
    assert_eq!(
        config.parts()["bearer_token"].secrecy(),
        ConfigSecrecy::Secret(SecretRequirement::Optional)
    );
}

#[test]
fn validate_config_accepts_a_token_or_nothing() {
    let provider = SakuraProvider::default();
    assert!(provider.validate_config(&BTreeMap::new()).is_ok());
    let token = BTreeMap::from([("bearer_token".to_string(), Value::String("t".into()))]);
    assert!(provider.validate_config(&token).is_ok());
    let wrong = BTreeMap::from([("bearer_token".to_string(), Value::Int(1))]);
    assert!(provider.validate_config(&wrong).is_err());
}

mod bearer_token_transport {
    use crate::transport::{
        BearerSender, BearerToken, BearerTokenTransport, TOKEN_REJECTED, Transport, TransportError,
    };
    use http::{Request, Response};
    use std::sync::Mutex;

    /// Records what would have been sent.
    #[derive(Default)]
    struct FakeSender {
        sent: Mutex<Vec<String>>,
        protected: Mutex<Vec<String>>,
        status: Mutex<u16>,
    }

    impl BearerSender for &FakeSender {
        type Protected = String;

        fn protect(&self, value: String) -> Result<String, TransportError> {
            self.protected.lock().unwrap().push(value.clone());
            Ok(value)
        }

        fn send(
            &self,
            bearer: &String,
            request: Request<Vec<u8>>,
        ) -> Result<Response<Vec<u8>>, TransportError> {
            assert!(!request.headers().contains_key(http::header::AUTHORIZATION));
            self.sent.lock().unwrap().push(bearer.clone());
            let status = *self.status.lock().unwrap();
            Ok(Response::builder()
                .status(if status == 0 { 200 } else { status })
                .body(Vec::new())
                .unwrap())
        }
    }

    fn get() -> Request<Vec<u8>> {
        Request::get("https://secure.sakura.ad.jp/api")
            .body(Vec::new())
            .unwrap()
    }

    #[test]
    fn registers_once_and_sends_the_token() {
        let sender = FakeSender::default();
        let transport =
            BearerTokenTransport::new(&sender).with_token(BearerToken::new(" token-1 ").unwrap());
        transport.send(get()).unwrap();
        transport.send(get()).unwrap();
        assert_eq!(*sender.sent.lock().unwrap(), ["token-1", "token-1"]);
        assert_eq!(*sender.protected.lock().unwrap(), ["token-1"]);
    }

    #[test]
    fn unauthorized_tells_the_user_to_refresh() {
        let sender = FakeSender::default();
        *sender.status.lock().unwrap() = 401;
        let transport =
            BearerTokenTransport::new(&sender).with_token(BearerToken::new("old").unwrap());
        let error = transport.send(get()).unwrap_err();
        assert_eq!(
            error,
            TransportError::Unauthenticated(TOKEN_REJECTED.into())
        );
    }

    #[test]
    fn missing_token_is_unauthenticated_and_sends_nothing() {
        let sender = FakeSender::default();
        let transport = BearerTokenTransport::new(&sender);
        let error = transport.send(get()).unwrap_err();
        assert!(
            matches!(error, TransportError::Unauthenticated(_)),
            "{error:?}"
        );
        assert!(sender.sent.lock().unwrap().is_empty());
        assert!(BearerToken::new("  ").is_none());
        assert!(!format!("{:?}", BearerToken::new("secret").unwrap()).contains("secret"));
    }
}
