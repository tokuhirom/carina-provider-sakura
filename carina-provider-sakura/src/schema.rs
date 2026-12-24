//! Resource schemas.

use crate::automated_action::{SIMPLE_NOTIFICATION, WORKFLOW};
use carina_plugin_sdk::core::provider_text::ProviderDiagnostic;
use carina_plugin_sdk::core::resource::{ConcreteValue, Value};
use carina_plugin_sdk::core::schema::{
    AttributeSchema, AttributeType, FieldGroup, FieldGroupKind, ResourceSchema, SecretRequirement,
    StructField, TypeIdentity, ValidatedConfigSchema, ValidatedResourceSchema,
};
use carina_plugin_sdk::expect_diagnostic;

/// Attributes of the `provider sakura { ... }` block.
///
/// `bearer_token` is the SAKURA Cloud access token that `carina-sakura`
/// obtains from a service principal key (ADR 0007). It is a secret: Carina
/// accepts only a direct `env('NAME')`, reads the variable only when it
/// runs the provider, and keeps the value out of plans and diagnostics.
/// When it is omitted, Carina reads `SAKURA_BEARER_TOKEN`, declared in
/// `main.rs` (ADR 0015). It is optional so that `plan` with no state works without credentials.
pub(crate) fn provider_config() -> ValidatedConfigSchema {
    ValidatedConfigSchema::builder()
        .secret_attribute(
            crate::ATTR_BEARER_TOKEN,
            AttributeType::string(),
            SecretRequirement::Optional,
        )
        .build()
        .expect("the provider config schema is valid")
}

/// `sakura.security_control.Activation`.
pub(crate) const ACTIVATION: &str = "security_control.Activation";

pub(crate) fn activation() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(ACTIVATION)
            .with_description(
                "Security Control activation of the current project. The project has at most \
                 one activation; deleting it turns Security Control off, because the API has no \
                 way to remove an activation.",
            )
            .attribute(
                AttributeSchema::required("service_principal_id", AttributeType::string())
                    .with_description(
                        "ID of the service principal that grants Security Control read access \
                         to the evaluated resources",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("is_active", AttributeType::bool())
                    .with_description("Whether Security Control is enabled for the project")
                    .with_default(Value::Concrete(ConcreteValue::Bool(true)))
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("automated_action_limit", AttributeType::int())
                    .with_description(
                        "Maximum number of automated actions the project can register",
                    )
                    .build(),
            )
            .default_prevent_destroy()
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// `sakura.security_control.EvaluationRule`.
pub(crate) const EVALUATION_RULE: &str = "security_control.EvaluationRule";

/// `sakura.security_control.AutomatedAction`.
pub(crate) const AUTOMATED_ACTION: &str = "security_control.AutomatedAction";

fn string_list() -> AttributeType {
    AttributeType::list(AttributeType::string())
}

pub(crate) fn evaluation_rule() -> ValidatedResourceSchema {
    let rule_id = AttributeType::enum_(
        TypeIdentity::new(
            Some("sakura"),
            ["security_control", "EvaluationRule"],
            "EvaluationRuleId",
        ),
        Some(
            crate::evaluation_rule::RULE_IDS
                .iter()
                .map(|id| id.to_string())
                .collect(),
        ),
        Vec::new(),
        None,
        None,
    );
    expect_diagnostic(
        ResourceSchema::new(EVALUATION_RULE)
            .with_description(
                "Configuration of one Security Control evaluation rule. SAKURA Cloud defines \
                 the rules; they cannot be created or removed. Creating this resource writes \
                 the configuration, and deleting it disables the rule.",
            )
            .attribute(
                AttributeSchema::required("evaluation_rule_id", rule_id)
                    .create_only()
                    .with_description("Evaluation rule, for example server_no_public_ip")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("is_enabled", AttributeType::bool())
                    .with_description("Whether the rule is evaluated")
                    .with_default(Value::Concrete(ConcreteValue::Bool(true)))
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("service_principal_id", AttributeType::string())
                    .with_description(
                        "ID of the service principal used to read the evaluated resources",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("zones", string_list())
                    .with_description(
                        "Zones to evaluate, for zoned rules. Omit to evaluate every zone",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("sites", string_list())
                    .with_description(
                        "Object storage sites to evaluate, for \
                         objectstorage_bucket_encryption_enabled. Omit to evaluate every site",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("description", AttributeType::string())
                    .with_description("Description of the rule")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("iam_roles_required", string_list())
                    .with_description("IAM roles the service principal needs for the rule")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// Name of the recursive JSON value definition used by `workflow.args`.
const JSON_VALUE: &str = "JsonValue";

/// Any JSON value except `null`: a scalar, a list or a map of JSON values.
fn json_value() -> AttributeType {
    AttributeType::union(vec![
        AttributeType::string(),
        AttributeType::int(),
        AttributeType::float(),
        AttributeType::bool(),
        AttributeType::list(AttributeType::ref_(JSON_VALUE)),
        AttributeType::map(AttributeType::ref_(JSON_VALUE)),
    ])
}

pub(crate) fn automated_action() -> ValidatedResourceSchema {
    let simple_notification = AttributeType::struct_(
        "SimpleNotification",
        vec![
            StructField::required("service_principal_id", AttributeType::string())
                .with_description(
                    "ID of a service principal with the create/delete role, used to send \
                     the notification",
                )
                .build(),
            StructField::required("notification_group_id", AttributeType::string())
                .with_description("ID of the simple notification group to notify")
                .build(),
        ],
    );
    let workflow = AttributeType::struct_(
        "Workflow",
        vec![
            StructField::required("service_principal_id", AttributeType::string())
                .with_description(
                    "ID of a service principal with the workflow role, used to run the workflow",
                )
                .build(),
            StructField::required("workflow_id", AttributeType::string())
                .with_description("ID of the workflow to run")
                .build(),
            StructField::optional("args", AttributeType::map(AttributeType::ref_(JSON_VALUE)))
                .with_description(
                    "Arguments passed to the workflow, written as a map; the provider sends \
                     them as a JSON object. Required when the workflow takes arguments",
                )
                .build(),
            StructField::optional("name", AttributeType::string())
                .with_description("Name of the workflow execution")
                .build(),
            StructField::optional("revision_id", AttributeType::int())
                .with_description("Workflow revision to run. Defaults to the latest revision")
                .build(),
            StructField::optional("revision_alias", AttributeType::string())
                .with_description(
                    "Alias of the workflow revision to run. Defaults to the latest revision",
                )
                .build(),
        ],
    );
    expect_diagnostic(
        ResourceSchema::new(AUTOMATED_ACTION)
            .with_def(JSON_VALUE, json_value())
            .with_description(
                "Security Control automated action: a notification or workflow run triggered \
                 by findings that match a CEL condition.",
            )
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .with_description("Name of the automated action")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("description", AttributeType::string())
                    .with_description("Description of the automated action")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("execution_condition", AttributeType::string())
                    .with_description(
                        "CEL expression over a finding. The action runs only when it is true",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("is_enabled", AttributeType::bool())
                    .with_description("Whether the automated action runs")
                    .with_default(Value::Concrete(ConcreteValue::Bool(true)))
                    .build(),
            )
            .attribute(
                AttributeSchema::optional(SIMPLE_NOTIFICATION, simple_notification)
                    .with_description("Send a simple notification")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional(WORKFLOW, workflow)
                    .with_description("Run a workflow")
                    .build(),
            )
            .field_group(
                FieldGroup::new(FieldGroupKind::ExactlyOne, [SIMPLE_NOTIFICATION, WORKFLOW])
                    .expect("two distinct fields"),
            )
            .attribute(
                AttributeSchema::provider_populated("automated_action_id", AttributeType::string())
                    .with_description("ID assigned by SAKURA Cloud")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("created_at", AttributeType::string())
                    .with_description("Creation time (RFC 3339)")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// `sakura.simple_mq.Queue`.
pub(crate) const SIMPLE_MQ_QUEUE: &str = "simple_mq.Queue";

pub(crate) fn simple_mq_queue() -> ValidatedResourceSchema {
    use crate::simple_mq_queue_resource::{
        DEFAULT_EXPIRE_SECONDS, DEFAULT_VISIBILITY_TIMEOUT_SECONDS,
    };
    expect_diagnostic(
        ResourceSchema::new(SIMPLE_MQ_QUEUE)
            .with_description(
                "SimpleMQ message queue. Deleting it discards the messages in it. Send and \
                 receive messages through the SimpleMQ API with an API key issued for the \
                 queue (`skr simplemq-api rotate-api-key`); the provider does not manage that \
                 key.",
            )
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .create_only()
                    .with_description(
                        "Queue name, unique in the account: 5 to 64 letters, digits and \
                         hyphens, starting and ending with a letter or digit. Changing it \
                         replaces the queue",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("description", AttributeType::string())
                    .with_description("Description of the queue")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("tags", string_list())
                    .with_description("Tags of the queue")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("visibility_timeout_seconds", AttributeType::int())
                    .with_description(
                        "Seconds a received message stays invisible to other receivers \
                         (5 to 900)",
                    )
                    .with_default(Value::Concrete(ConcreteValue::Int(
                        DEFAULT_VISIBILITY_TIMEOUT_SECONDS,
                    )))
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("expire_seconds", AttributeType::int())
                    .with_description(
                        "Seconds an unprocessed message is kept (60 to 1209600, 14 days)",
                    )
                    .with_default(Value::Concrete(ConcreteValue::Int(DEFAULT_EXPIRE_SECONDS)))
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("queue_id", AttributeType::string())
                    .with_description("Resource ID assigned by SAKURA Cloud")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("created_at", AttributeType::string())
                    .with_description("Creation time (RFC 3339)")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// `sakura.kms.Key`.
pub(crate) const KMS_KEY: &str = "kms.Key";

pub(crate) fn kms_key() -> ValidatedResourceSchema {
    let status = AttributeType::enum_(
        TypeIdentity::new(Some("sakura"), ["kms", "Key"], "KeyStatus"),
        Some(
            crate::kms_key::STATUSES
                .iter()
                .map(|status| status.to_string())
                .collect(),
        ),
        Vec::new(),
        None,
        None,
    );
    expect_diagnostic(
        ResourceSchema::new(KMS_KEY)
            .with_description(
                "KMS encryption key generated by SAKURA Cloud. Deleting it schedules the key's \
                 destruction in 7 days; data encrypted with a destroyed key cannot be \
                 decrypted, so destroy is prevented by default.",
            )
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .with_description("Name of the key (1 to 255 characters)")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("description", AttributeType::string())
                    .with_description("Description of the key")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("tags", string_list())
                    .with_description("Tags of the key")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("status", status)
                    .with_description(
                        "Whether the key can be used: active, restricted or suspended",
                    )
                    .with_default(Value::Concrete(ConcreteValue::String("active".into())))
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("key_id", AttributeType::string())
                    .with_description("Resource ID assigned by SAKURA Cloud")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("latest_version", AttributeType::int())
                    .with_description("Latest version of the key material")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("created_at", AttributeType::string())
                    .with_description("Creation time")
                    .build(),
            )
            .default_prevent_destroy()
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// `sakura.secret_manager.Vault`.
pub(crate) const SECRET_MANAGER_VAULT: &str = "secret_manager.Vault";

pub(crate) fn secret_manager_vault() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(SECRET_MANAGER_VAULT)
            .with_description(
                "Secret Manager vault: a container of secrets encrypted with a KMS key. \
                 Deleting it deletes its secrets, so destroy is prevented by default.",
            )
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .with_description("Name of the vault (1 to 255 characters)")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("kms_key_id", AttributeType::string())
                    .create_only()
                    .with_description(
                        "ID of the KMS key that encrypts the secrets. Changing it replaces \
                         the vault",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("description", AttributeType::string())
                    .with_description("Description of the vault")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("tags", string_list())
                    .with_description("Tags of the vault")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("vault_id", AttributeType::string())
                    .with_description("Resource ID assigned by SAKURA Cloud")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("created_at", AttributeType::string())
                    .with_description("Creation time")
                    .build(),
            )
            .default_prevent_destroy()
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// `sakura.secret_manager.Secret`.
pub(crate) const SECRET_MANAGER_SECRET: &str = "secret_manager.Secret";

pub(crate) fn secret_manager_secret() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(SECRET_MANAGER_SECRET)
            .with_description(
                "A secret in a Secret Manager vault. Write the value with secret(...) so \
                 Carina keeps only a hash of it in state. Changing the value stores a new \
                 version; deleting the resource deletes every version.",
            )
            .attribute(
                AttributeSchema::required("vault_id", AttributeType::string())
                    .create_only()
                    .with_description("ID of the vault that holds the secret")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .create_only()
                    .with_description(
                        "Name of the secret, unique in the vault (1 to 255 characters)",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::required(
                    crate::secret_manager_secret::VALUE,
                    AttributeType::string(),
                )
                .write_only()
                .with_description(
                    "Value of the secret. Never read back. Write it with secret(...), for \
                         example secret(env('DB_PASSWORD'))",
                )
                .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("latest_version", AttributeType::int())
                    .with_description("Version number of the current value")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// `sakura.simple_notification.Destination`.
pub(crate) const SIMPLE_NOTIFICATION_DESTINATION: &str = "simple_notification.Destination";
/// `sakura.simple_notification.Group`.
pub(crate) const SIMPLE_NOTIFICATION_GROUP: &str = "simple_notification.Group";
/// `sakura.simple_notification.Routing`.
pub(crate) const SIMPLE_NOTIFICATION_ROUTING: &str = "simple_notification.Routing";

/// Attributes every Simple Notification resource has.
fn simple_notification_common(
    schema: ResourceSchema,
    noun: &str,
    id_attribute: &str,
) -> ResourceSchema {
    schema
        .attribute(
            AttributeSchema::required("name", AttributeType::string())
                .with_description(format!(
                    "Name of the {noun}. Names do not have to be unique"
                ))
                .build(),
        )
        .attribute(
            AttributeSchema::optional("description", AttributeType::string())
                .with_description(format!("Description of the {noun}"))
                .build(),
        )
        .attribute(
            AttributeSchema::optional("tags", string_list())
                .with_description(format!("Tags of the {noun}"))
                .build(),
        )
        .attribute(
            AttributeSchema::provider_populated(id_attribute, AttributeType::string())
                .with_description("Resource ID assigned by SAKURA Cloud")
                .build(),
        )
        .attribute(
            AttributeSchema::provider_populated("created_at", AttributeType::string())
                .with_description("Creation time (RFC 3339)")
                .build(),
        )
}

pub(crate) fn simple_notification_destination() -> ValidatedResourceSchema {
    let destination_type = AttributeType::enum_(
        TypeIdentity::new(
            Some("sakura"),
            ["simple_notification", "Destination"],
            "DestinationType",
        ),
        Some(
            crate::simple_notification_resource::DESTINATION_TYPES
                .iter()
                .map(|ty| ty.to_string())
                .collect(),
        ),
        Vec::new(),
        None,
        None,
    );
    let schema = ResourceSchema::new(SIMPLE_NOTIFICATION_DESTINATION).with_description(
        "Simple Notification destination: an email address or a webhook URL that \
         notification groups send to.",
    );
    expect_diagnostic(
        simple_notification_common(schema, "destination", "destination_id")
            .attribute(
                AttributeSchema::required("type", destination_type)
                    .with_description("Kind of destination: email or webhook")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("value", AttributeType::string())
                    .with_description("Email address or webhook URL")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn simple_notification_group() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(SIMPLE_NOTIFICATION_GROUP).with_description(
        "Simple Notification group: the destinations a notification is sent to. Services \
         such as Security Control and Monitoring Suite notify a group.",
    );
    expect_diagnostic(
        simple_notification_common(schema, "group", "group_id")
            .attribute(
                AttributeSchema::required("destinations", string_list())
                    .with_description("IDs of the destinations in the group")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn simple_notification_routing() -> ValidatedResourceSchema {
    let match_label = AttributeType::struct_(
        "MatchLabel",
        vec![
            StructField::required("name", AttributeType::string())
                .with_description("Label name: up to 64 letters, digits, '_' and '-'")
                .build(),
            StructField::required("value", AttributeType::string())
                .with_description("Label value: up to 64 printable ASCII characters")
                .build(),
        ],
    );
    let schema = ResourceSchema::new(SIMPLE_NOTIFICATION_ROUTING).with_description(
        "Simple Notification routing: sends notifications from a source service whose \
         labels match to a group.",
    );
    expect_diagnostic(
        simple_notification_common(schema, "routing", "routing_id")
            .attribute(
                AttributeSchema::required("source_id", AttributeType::string())
                    .with_description(
                        "ID of the service that sends the notifications (GET \
                         /commonserviceitem/simplenotification/sources lists them)",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("match_labels", AttributeType::list(match_label))
                    .with_description(
                        "Labels a notification must carry to be routed. Omit to route every \
                         notification of the source",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::required("target_group_id", AttributeType::string())
                    .with_description("ID of the group that receives the notifications")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("priority_rank", AttributeType::int())
                    .with_description(
                        "Evaluation order among routings (1 is first). Assigned by SAKURA \
                         Cloud; not managed by this resource",
                    )
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// `sakura.eventbus.ProcessConfiguration`.
pub(crate) const EVENTBUS_PROCESS_CONFIGURATION: &str = "eventbus.ProcessConfiguration";
/// `sakura.eventbus.Schedule`.
pub(crate) const EVENTBUS_SCHEDULE: &str = "eventbus.Schedule";
/// `sakura.eventbus.Trigger`.
pub(crate) const EVENTBUS_TRIGGER: &str = "eventbus.Trigger";

fn eventbus_enum(noun: &str, name: &str, values: &[&str]) -> AttributeType {
    AttributeType::enum_(
        TypeIdentity::new(Some("sakura"), ["eventbus", noun], name),
        Some(values.iter().map(|value| value.to_string()).collect()),
        Vec::new(),
        None,
        None,
    )
}

/// Attributes every EventBus resource has.
fn eventbus_common(schema: ResourceSchema, noun: &str, id_attribute: &str) -> ResourceSchema {
    schema
        .attribute(
            AttributeSchema::required("name", AttributeType::string())
                .with_description(format!(
                    "Name of the {noun}. Names do not have to be unique"
                ))
                .build(),
        )
        .attribute(
            AttributeSchema::optional("description", AttributeType::string())
                .with_description(format!("Description of the {noun}"))
                .build(),
        )
        .attribute(
            AttributeSchema::optional("tags", string_list())
                .with_description(format!("Tags of the {noun}"))
                .build(),
        )
        .attribute(
            AttributeSchema::provider_populated(id_attribute, AttributeType::string())
                .with_description("Resource ID assigned by SAKURA Cloud")
                .build(),
        )
        .attribute(
            AttributeSchema::provider_populated("created_at", AttributeType::string())
                .with_description("Creation time (RFC 3339)")
                .build(),
        )
}

fn credential(name: &str, description: &str) -> AttributeSchema {
    AttributeSchema::optional(name, AttributeType::string())
        .write_only()
        .with_description(format!(
            "{description}. Never read back; write it with secret(...)"
        ))
        .build()
}

pub(crate) fn eventbus_process_configuration() -> ValidatedResourceSchema {
    use crate::eventbus_resource::{
        DESTINATIONS, SAKURA_ACCESS_TOKEN, SAKURA_ACCESS_TOKEN_SECRET, SIMPLEMQ_API_KEY,
    };
    let schema = ResourceSchema::new(EVENTBUS_PROCESS_CONFIGURATION)
        .with_def(JSON_VALUE, json_value())
        .with_description(
            "EventBus process configuration: what to do when a schedule or trigger fires \
             (send a simple notification, put a SimpleMQ message, or run an autoscale \
             action).",
        );
    expect_diagnostic(
        eventbus_common(schema, "process configuration", "process_configuration_id")
            .attribute(
                AttributeSchema::required(
                    "destination",
                    eventbus_enum("ProcessConfiguration", "Destination", &DESTINATIONS),
                )
                .with_description("Where the job goes: simplenotification, simplemq or autoscale")
                .build(),
            )
            .attribute(
                AttributeSchema::required(
                    "parameters",
                    AttributeType::map(AttributeType::ref_(JSON_VALUE)),
                )
                .with_description(
                    "Parameters of the destination, written as a map; the provider sends \
                     them as a JSON string. For example group_id and message for \
                     simplenotification, queue_name and content for simplemq",
                )
                .build(),
            )
            .attribute(credential(
                SIMPLEMQ_API_KEY,
                "API key of the SimpleMQ queue, for the simplemq destination",
            ))
            .attribute(credential(
                SAKURA_ACCESS_TOKEN,
                "SAKURA Cloud access token, for the simplenotification and autoscale \
                 destinations",
            ))
            .attribute(credential(
                SAKURA_ACCESS_TOKEN_SECRET,
                "SAKURA Cloud access token secret, for the simplenotification and autoscale \
                 destinations",
            ))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn eventbus_schedule() -> ValidatedResourceSchema {
    use crate::eventbus_resource::RECURRING_UNITS;
    let schema = ResourceSchema::new(EVENTBUS_SCHEDULE).with_description(
        "EventBus schedule: runs a process configuration periodically, by crontab or every \
         recurring_step recurring_unit.",
    );
    expect_diagnostic(
        eventbus_common(schema, "schedule", "schedule_id")
            .attribute(
                AttributeSchema::required("process_configuration_id", AttributeType::string())
                    .with_description("ID of the process configuration to run")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("starts_at", AttributeType::int())
                    .with_description("Start time, in milliseconds since the Unix epoch")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("crontab", AttributeType::string())
                    .with_description(
                        "Five-field crontab, interpreted in JST. Instead of recurring_step",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("recurring_step", AttributeType::int())
                    .with_description("Run every recurring_step recurring_unit. Instead of crontab")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional(
                    "recurring_unit",
                    eventbus_enum("Schedule", "RecurringUnit", &RECURRING_UNITS),
                )
                .with_description("Unit of recurring_step: min, hour or day")
                .build(),
            )
            .field_group(
                FieldGroup::new(FieldGroupKind::ExactlyOne, ["crontab", "recurring_step"])
                    .expect("two distinct fields"),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn eventbus_trigger() -> ValidatedResourceSchema {
    use crate::eventbus_resource::CONDITION_OPS;
    let condition = AttributeType::struct_(
        "Condition",
        vec![
            StructField::required("key", AttributeType::string())
                .with_description("Event field: 1 to 20 lowercase letters and digits, not data")
                .build(),
            StructField::required(
                "op",
                eventbus_enum("Trigger", "ConditionOp", &CONDITION_OPS),
            )
            .with_description("eq (exactly one value) or in (one or more values)")
            .build(),
            StructField::required("values", string_list())
                .with_description("Values the field is compared with")
                .build(),
        ],
    );
    let schema = ResourceSchema::new(EVENTBUS_TRIGGER).with_description(
        "EventBus trigger: runs a process configuration when an event from a source matches.",
    );
    expect_diagnostic(
        eventbus_common(schema, "trigger", "trigger_id")
            .attribute(
                AttributeSchema::required("process_configuration_id", AttributeType::string())
                    .with_description("ID of the process configuration to run")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("source", AttributeType::string())
                    .with_description("Source of the events")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("types", string_list())
                    .with_description("Event types to match. Omit to match every type")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("conditions", AttributeType::list(condition))
                    .with_description("Conditions every matching event satisfies")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// `sakura.iam.Project`.
pub(crate) const IAM_PROJECT: &str = "iam.Project";
/// `sakura.iam.Folder`.
pub(crate) const IAM_FOLDER: &str = "iam.Folder";
/// `sakura.iam.Group`.
pub(crate) const IAM_GROUP: &str = "iam.Group";
/// `sakura.iam.GroupMembership`.
pub(crate) const IAM_GROUP_MEMBERSHIP: &str = "iam.GroupMembership";
/// `sakura.iam.ServicePrincipal`.
pub(crate) const IAM_SERVICE_PRINCIPAL: &str = "iam.ServicePrincipal";
/// `sakura.iam.ServicePrincipalKey`.
pub(crate) const IAM_SERVICE_PRINCIPAL_KEY: &str = "iam.ServicePrincipalKey";

/// `name`, `description`, the ID and `created_at` of an IAM resource.
fn iam_common(schema: ResourceSchema, noun: &str, id_attribute: &str) -> ResourceSchema {
    schema
        .attribute(
            AttributeSchema::required("name", AttributeType::string())
                .with_description(format!("Name of the {noun}"))
                .build(),
        )
        .attribute(
            AttributeSchema::optional("description", AttributeType::string())
                .with_description(format!("Description of the {noun}"))
                .build(),
        )
        .attribute(
            AttributeSchema::provider_populated(id_attribute, AttributeType::string())
                .with_description("Resource ID assigned by SAKURA Cloud")
                .build(),
        )
        .attribute(
            AttributeSchema::provider_populated("created_at", AttributeType::string())
                .with_description("Creation time (RFC 3339)")
                .build(),
        )
}

pub(crate) fn iam_project() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(IAM_PROJECT)
        .with_description(
            "IAM project: the unit that owns SAKURA Cloud resources. Deleting it fails \
             while the project still holds resources.",
        )
        .default_prevent_destroy();
    expect_diagnostic(
        iam_common(schema, "project", "project_id")
            .attribute(
                AttributeSchema::required("code", AttributeType::string())
                    .create_only()
                    .with_description(
                        "Project code, unique across SAKURA Cloud. Changing it replaces the \
                         project",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("parent_folder_id", AttributeType::string())
                    .with_description(
                        "ID of the folder the project is in. Omit for the top level. \
                         Changing it moves the project",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("status", AttributeType::string())
                    .with_description("Project status reported by SAKURA Cloud")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn iam_folder() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(IAM_FOLDER)
        .with_description("IAM folder: groups projects and folders into a tree.");
    expect_diagnostic(
        iam_common(schema, "folder", "folder_id")
            .attribute(
                AttributeSchema::optional("parent_id", AttributeType::string())
                    .with_description(
                        "ID of the parent folder. Omit for the top level. Changing it moves \
                         the folder",
                    )
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn iam_group() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(IAM_GROUP).with_description(
        "IAM group of users. Grant it roles with IAM policies. Manage its users with \
         sakura.iam.GroupMembership.",
    );
    expect_diagnostic(
        iam_common(schema, "group", "group_id")
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn iam_group_membership() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(IAM_GROUP_MEMBERSHIP)
            .with_description(
                "The users in an IAM group. The list replaces the group's members; leave this \
                 resource out to manage members elsewhere.",
            )
            .attribute(
                AttributeSchema::required("group_id", AttributeType::string())
                    .create_only()
                    .with_description(
                        "ID of the group (sakura.iam.Group). Changing it replaces the membership",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::required(
                    crate::iam_group_membership::USERS,
                    AttributeType::unordered_list(AttributeType::string()),
                )
                .with_description(
                    "IDs of the users in the group, at least one. Remove the membership to empty \
                     the group",
                )
                .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn iam_service_principal() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(IAM_SERVICE_PRINCIPAL).with_description(
        "IAM service principal: a non-human identity in a project, for tools and \
         automation. Give it keys with sakura.iam.ServicePrincipalKey.",
    );
    expect_diagnostic(
        iam_common(schema, "service principal", "service_principal_id")
            .attribute(
                AttributeSchema::required("project_id", AttributeType::string())
                    .create_only()
                    .with_description(
                        "ID of the project the service principal belongs to. Changing it \
                         replaces the service principal",
                    )
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn iam_service_principal_key() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(IAM_SERVICE_PRINCIPAL_KEY).with_description(
        "Key of an IAM service principal, uploaded from a public key you hold. The private \
         key never reaches SAKURA Cloud or the state.",
    );
    expect_diagnostic(
        schema
            .attribute(
                AttributeSchema::required("service_principal_id", AttributeType::string())
                    .create_only()
                    .with_description("ID of the service principal. Changing it replaces the key")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("public_key", AttributeType::string())
                    .create_only()
                    .with_description("RSA public key in PEM format. Changing it replaces the key")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("enabled", AttributeType::bool())
                    .with_description("Whether the key can be used to sign in")
                    .with_default(Value::Concrete(ConcreteValue::Bool(true)))
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("key_id", AttributeType::string())
                    .with_description("Key ID assigned by SAKURA Cloud (a UUID)")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("kid", AttributeType::string())
                    .with_description("Key ID to put in the kid header of JWTs signed with the key")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("created_at", AttributeType::string())
                    .with_description("Creation time (RFC 3339)")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("key_expires_at", AttributeType::string())
                    .with_description("Expiry time of the key (RFC 3339), when it has one")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// `sakura.iam.Policy`.
pub(crate) const IAM_POLICY: &str = "iam.Policy";
/// `sakura.iam.OrganizationIdPolicy`.
pub(crate) const IAM_ORGANIZATION_ID_POLICY: &str = "iam.OrganizationIdPolicy";

fn iam_enum(noun: &str, name: &str, values: &[&str]) -> AttributeType {
    AttributeType::enum_(
        TypeIdentity::new(Some("sakura"), ["iam", noun], name),
        Some(values.iter().map(|value| value.to_string()).collect()),
        Vec::new(),
        None,
        None,
    )
}

/// `bindings` of an IAM or ID policy: roles and who holds them.
fn iam_bindings(noun: &str, role: &str) -> AttributeSchema {
    use crate::iam_policy::PRINCIPAL_TYPES;
    let principal = AttributeType::struct_(
        "Principal",
        vec![
            StructField::required("type", iam_enum(noun, "PrincipalType", &PRINCIPAL_TYPES))
                .with_description("user, group or service_principal")
                .build(),
            StructField::required("id", AttributeType::string())
                .with_description("ID of the user, group or service principal")
                .build(),
        ],
    );
    let binding = AttributeType::struct_(
        "Binding",
        vec![
            StructField::required("role", AttributeType::string())
                .with_description(role)
                .build(),
            StructField::required("principals", AttributeType::unordered_list(principal))
                .with_description("Who holds the role")
                .build(),
        ],
    );
    AttributeSchema::required("bindings", AttributeType::unordered_list(binding))
        .with_description("Every role binding of the policy. Bindings not listed here are removed")
        .build()
}

pub(crate) fn iam_policy() -> ValidatedResourceSchema {
    use crate::iam_policy::TARGETS;
    expect_diagnostic(
        ResourceSchema::new(IAM_POLICY)
            .with_description(
                "IAM policy of a project, a folder or the organization: which users, \
                 groups and service principals hold which IAM roles. The resource owns the \
                 whole policy; creating it replaces the bindings the target had.",
            )
            .attribute(
                AttributeSchema::required("target", iam_enum("Policy", "Target", &TARGETS))
                    .create_only()
                    .with_description("project, folder or organization")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("target_id", AttributeType::string())
                    .create_only()
                    .with_description("ID of the project or folder. Omit for the organization")
                    .build(),
            )
            .attribute(iam_bindings(
                "Policy",
                "IAM role ID, for example owner, editor or viewer",
            ))
            .default_prevent_destroy()
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn iam_organization_id_policy() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(IAM_ORGANIZATION_ID_POLICY)
            .with_description(
                "ID policy of the organization: who holds the ID roles that manage users, \
                 groups and sign-in settings. The resource owns the whole policy.",
            )
            .attribute(iam_bindings(
                "OrganizationIdPolicy",
                "ID role ID, for example admin or member",
            ))
            .default_prevent_destroy()
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// `sakura.object_storage.Bucket`.
pub(crate) const OBJECT_STORAGE_BUCKET: &str = "object_storage.Bucket";
/// `sakura.object_storage.BucketEncryptionConfig`.
pub(crate) const OBJECT_STORAGE_BUCKET_ENCRYPTION_CONFIG: &str =
    "object_storage.BucketEncryptionConfig";
/// `sakura.object_storage.BucketReplicationConfig`.
pub(crate) const OBJECT_STORAGE_BUCKET_REPLICATION_CONFIG: &str =
    "object_storage.BucketReplicationConfig";
/// `sakura.object_storage.Permission`.
pub(crate) const OBJECT_STORAGE_PERMISSION: &str = "object_storage.Permission";

fn site_id_attribute(what: &str) -> AttributeSchema {
    AttributeSchema::required("site_id", AttributeType::string())
        .create_only()
        .with_description(format!(
            "Object Storage site, for example isk01, tky01 or arc02. Changing it replaces \
             the {what}"
        ))
        .build()
}

fn bucket_name_attribute(what: &str) -> AttributeSchema {
    AttributeSchema::required("bucket_name", AttributeType::string())
        .create_only()
        .with_description(format!(
            "Name of the bucket. Changing it replaces the {what}"
        ))
        .build()
}

pub(crate) fn object_storage_bucket() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(OBJECT_STORAGE_BUCKET)
            .with_description(
                "Object Storage bucket in a site. Deleting it fails while it holds objects.",
            )
            .attribute(site_id_attribute("bucket"))
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .create_only()
                    .with_description(
                        "Bucket name, unique across SAKURA Cloud: 3 to 64 lowercase letters, \
                         digits and hyphens. Changing it replaces the bucket",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("resource_id", AttributeType::string())
                    .with_description("Resource ID assigned by SAKURA Cloud")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("plan", AttributeType::string())
                    .with_description("Plan of the bucket: standard or archive")
                    .build(),
            )
            .default_prevent_destroy()
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn object_storage_bucket_encryption_config() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(OBJECT_STORAGE_BUCKET_ENCRYPTION_CONFIG)
            .with_description(
                "Server-side encryption of an Object Storage bucket with a KMS key. Deleting \
                 it turns the bucket's encryption configuration off.",
            )
            .attribute(site_id_attribute("configuration"))
            .attribute(bucket_name_attribute("configuration"))
            .attribute(
                AttributeSchema::required("kms_key_id", AttributeType::string())
                    .with_description("ID of the KMS key that encrypts new objects")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("configured_at", AttributeType::string())
                    .with_description("When the configuration was written (RFC 3339)")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn object_storage_bucket_replication_config() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(OBJECT_STORAGE_BUCKET_REPLICATION_CONFIG)
            .with_description(
                "Replication of an Object Storage bucket to a bucket in another site.",
            )
            .attribute(site_id_attribute("configuration"))
            .attribute(bucket_name_attribute("configuration"))
            .attribute(
                AttributeSchema::required("dest_bucket", AttributeType::string())
                    .create_only()
                    .with_description(
                        "Name of the bucket objects are replicated to, in another site. \
                         Changing it replaces the configuration",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("dest_site_id", AttributeType::string())
                    .with_description("Site of the destination bucket")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("config_status", AttributeType::string())
                    .with_description("creating while the sites apply it, then created")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("created_at", AttributeType::string())
                    .with_description("Creation time (RFC 3339)")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn object_storage_permission() -> ValidatedResourceSchema {
    let control = AttributeType::struct_(
        "BucketControl",
        vec![
            StructField::required("bucket_name", AttributeType::string())
                .with_description("Name of a bucket in the same site")
                .build(),
            StructField::optional("can_read", AttributeType::bool())
                .with_description("Whether keys of the permission can read the bucket")
                .build(),
            StructField::optional("can_write", AttributeType::bool())
                .with_description("Whether keys of the permission can write the bucket")
                .build(),
        ],
    );
    expect_diagnostic(
        ResourceSchema::new(OBJECT_STORAGE_PERMISSION)
            .with_description(
                "Object Storage permission: which buckets of a site its access keys can read \
                 or write. Access keys are not managed here, so their secrets stay out of the \
                 state; issue them in the control panel.",
            )
            .attribute(site_id_attribute("permission"))
            .attribute(
                AttributeSchema::required("display_name", AttributeType::string())
                    .with_description("Name of the permission")
                    .build(),
            )
            .attribute(
                AttributeSchema::required(
                    "bucket_controls",
                    AttributeType::unordered_list(control),
                )
                .with_description("Access to each bucket")
                .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("permission_id", AttributeType::string())
                    .with_description("Resource ID assigned by SAKURA Cloud")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("created_at", AttributeType::string())
                    .with_description("Creation time (RFC 3339)")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// `sakura.apigw.Subscription`.
pub(crate) const APIGW_SUBSCRIPTION: &str = "apigw.Subscription";
/// `sakura.apigw.Service`.
pub(crate) const APIGW_SERVICE: &str = "apigw.Service";
/// `sakura.apigw.Route`.
pub(crate) const APIGW_ROUTE: &str = "apigw.Route";
/// `sakura.apigw.Group`.
pub(crate) const APIGW_GROUP: &str = "apigw.Group";
/// `sakura.apigw.User`.
pub(crate) const APIGW_USER: &str = "apigw.User";
/// `sakura.apigw.Domain`.
pub(crate) const APIGW_DOMAIN: &str = "apigw.Domain";
/// `sakura.apigw.Cert`.
pub(crate) const APIGW_CERT: &str = "apigw.Cert";
/// `sakura.apigw.Oidc`.
pub(crate) const APIGW_OIDC: &str = "apigw.Oidc";

/// Every HTTP method, the API's default for routes and CORS.
pub(crate) const APIGW_ALL_METHODS: [&str; 9] = [
    "GET", "POST", "PUT", "DELETE", "PATCH", "OPTIONS", "HEAD", "CONNECT", "TRACE",
];

fn apigw_tags(noun: &str) -> AttributeSchema {
    AttributeSchema::optional("tags", string_list())
        .with_description(format!("Tags to find the {noun} by"))
        .build()
}

fn optional_with<T: Into<String>>(
    name: &str,
    ty: AttributeType,
    default: Value,
    d: T,
) -> AttributeSchema {
    AttributeSchema::optional(name, ty)
        .with_default(default)
        .with_description(d)
        .build()
}

fn bool_default(value: bool) -> Value {
    Value::Concrete(ConcreteValue::Bool(value))
}

fn apigw_int_default(value: i64) -> Value {
    Value::Concrete(ConcreteValue::Int(value))
}

fn apigw_string_default(value: &str) -> Value {
    Value::Concrete(ConcreteValue::String(value.into()))
}

fn apigw_all_methods() -> Value {
    Value::Concrete(ConcreteValue::List(
        APIGW_ALL_METHODS
            .iter()
            .map(|method| apigw_string_default(method))
            .collect(),
    ))
}

pub(crate) fn apigw_subscription() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(APIGW_SUBSCRIPTION)
            .with_description(
                "API Gateway subscription: a paid plan that services run under. Deleting it \
                 cancels the subscription.",
            )
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .with_description("Name of the subscription, unique among your subscriptions")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("plan_id", AttributeType::string())
                    .create_only()
                    .with_description(
                        "ID of the plan to subscribe to. Changing it replaces the subscription",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("subscription_id", AttributeType::string())
                    .with_description("Subscription ID assigned by SAKURA Cloud")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("resource_id", AttributeType::string())
                    .with_description("Resource ID assigned by SAKURA Cloud")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("monthly_request", AttributeType::int())
                    .with_description("Requests made this month")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn apigw_service() -> ValidatedResourceSchema {
    let cors = AttributeType::struct_(
        "CorsConfig",
        vec![
            StructField::optional("access_control_allow_origins", AttributeType::string())
                .with_description("Access-Control-Allow-Origin, comma-separated")
                .build(),
            StructField::optional("access_control_allow_methods", string_list())
                .with_description("Allowed methods. Leave it out to allow every method")
                .build(),
            StructField::optional("access_control_allow_headers", AttributeType::string())
                .with_description("Access-Control-Allow-Headers, comma-separated")
                .build(),
            StructField::optional("access_control_exposed_headers", AttributeType::string())
                .with_description("Access-Control-Expose-Headers, comma-separated")
                .build(),
            StructField::optional("credentials", AttributeType::bool())
                .with_description("Access-Control-Allow-Credentials")
                .build(),
            StructField::optional("max_age", AttributeType::int())
                .with_description("Access-Control-Max-Age in seconds. Leave it out for 0")
                .build(),
            StructField::optional("preflight_continue", AttributeType::bool())
                .with_description("Whether preflight requests are passed to the backend")
                .build(),
            StructField::optional("private_network", AttributeType::bool())
                .with_description("Access-Control-Allow-Private-Network")
                .build(),
        ],
    );
    expect_diagnostic(
        ResourceSchema::new(APIGW_SERVICE)
            .with_description("API Gateway service: the backend that routes forward requests to.")
            .attribute(
                AttributeSchema::required("subscription_id", AttributeType::string())
                    .create_only()
                    .with_description(
                        "ID of the subscription the service runs under. Changing it replaces \
                         the service",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .with_description("Service name: letters, digits and underscores")
                    .build(),
            )
            .attribute(apigw_tags("service"))
            .attribute(
                AttributeSchema::required("protocol", AttributeType::string())
                    .with_description("Backend protocol: http or https")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("host", AttributeType::string())
                    .with_description("Backend host name or IPv4 address")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("port", AttributeType::int())
                    .with_description("Backend port")
                    .build(),
            )
            .attribute(optional_with(
                "path",
                AttributeType::string(),
                apigw_string_default("/"),
                "Path prefix on the backend",
            ))
            .attribute(optional_with(
                "retries",
                AttributeType::int(),
                apigw_int_default(5),
                "Retries when the backend fails",
            ))
            .attribute(optional_with(
                "connect_timeout",
                AttributeType::int(),
                apigw_int_default(60000),
                "Connect timeout in milliseconds",
            ))
            .attribute(optional_with(
                "write_timeout",
                AttributeType::int(),
                apigw_int_default(60000),
                "Write timeout in milliseconds",
            ))
            .attribute(optional_with(
                "read_timeout",
                AttributeType::int(),
                apigw_int_default(60000),
                "Read timeout in milliseconds",
            ))
            .attribute(optional_with(
                "authentication",
                AttributeType::string(),
                apigw_string_default("none"),
                "How clients authenticate: none, basic, hmac, jwt or oidc (oidc needs oidc_id)",
            ))
            .attribute(
                AttributeSchema::optional("oidc_id", AttributeType::string())
                    .with_description(
                        "ID of the OIDC settings (sakura.apigw.Oidc) clients authenticate with, \
                         when authentication is oidc",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("cors_config", cors)
                    .with_description("CORS settings. Leave it out to turn CORS off")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("service_id", AttributeType::string())
                    .with_description("Service ID assigned by SAKURA Cloud")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("route_host", AttributeType::string())
                    .with_description("Host name routes of the service are served at")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("created_at", AttributeType::string())
                    .with_description("Creation time (RFC 3339)")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

fn apigw_ip_restriction() -> AttributeType {
    AttributeType::struct_(
        "IpRestriction",
        vec![
            StructField::required("restricted_by", AttributeType::string())
                .with_description(
                    "allowIps to allow only the listed addresses, denyIps to deny them",
                )
                .build(),
            StructField::required("ips", string_list())
                .with_description("IPv4 addresses")
                .build(),
        ],
    )
}

/// A list of `{name_a, name_b}` string pairs.
fn apigw_pairs(name: &str, a: &str, b: &str) -> AttributeType {
    AttributeType::list(AttributeType::struct_(
        name,
        vec![
            StructField::required(a, AttributeType::string()).build(),
            StructField::required(b, AttributeType::string()).build(),
        ],
    ))
}

fn apigw_block(name: &str, fields: Vec<(&str, AttributeType, &str)>) -> AttributeType {
    AttributeType::struct_(
        name,
        fields
            .into_iter()
            .map(|(field, ty, d)| StructField::optional(field, ty).with_description(d).build())
            .collect(),
    )
}

/// `request_transformation`: the API's `RequestTransformation` in
/// snake_case.
fn apigw_request_transformation() -> AttributeType {
    let renames = |name: &str| apigw_pairs(name, "from", "to");
    let values = |name: &str| apigw_pairs(name, "key", "value");
    let modification = |name: &str| {
        apigw_block(
            name,
            vec![
                ("headers", values(&format!("{name}Header")), "Headers"),
                (
                    "query_params",
                    values(&format!("{name}QueryParam")),
                    "Query parameters",
                ),
                ("body", values(&format!("{name}BodyKey")), "JSON body keys"),
            ],
        )
    };
    apigw_block(
        "RequestTransformation",
        vec![
            (
                "http_method",
                AttributeType::string(),
                "Method to send upstream instead of the client's",
            ),
            (
                "allow",
                apigw_block(
                    "RequestAllow",
                    vec![(
                        "body",
                        string_list(),
                        "JSON body keys to keep (others are dropped)",
                    )],
                ),
                "What to keep",
            ),
            (
                "remove",
                apigw_block(
                    "RequestRemove",
                    vec![
                        ("header_keys", string_list(), "Headers"),
                        ("query_params", string_list(), "Query parameters"),
                        ("body", string_list(), "JSON body keys"),
                    ],
                ),
                "What to remove",
            ),
            (
                "rename",
                apigw_block(
                    "RequestRename",
                    vec![
                        ("headers", renames("RequestRenameHeader"), "Headers"),
                        (
                            "query_params",
                            renames("RequestRenameQueryParam"),
                            "Query parameters",
                        ),
                        ("body", renames("RequestRenameBodyKey"), "JSON body keys"),
                    ],
                ),
                "What to rename (from, to)",
            ),
            (
                "replace",
                modification("RequestReplace"),
                "Values to replace",
            ),
            (
                "add",
                modification("RequestAdd"),
                "Values to add when missing",
            ),
            ("append", modification("RequestAppend"), "Values to append"),
        ],
    )
}

/// `response_transformation`: the API's `ResponseTransformation` in
/// snake_case.
fn apigw_response_transformation() -> AttributeType {
    let status = || {
        (
            "if_status_code",
            AttributeType::list(AttributeType::int()),
            "Status codes the change applies to (all when left out)",
        )
    };
    let renames = |name: &str| apigw_pairs(name, "from", "to");
    let values = |name: &str| apigw_pairs(name, "key", "value");
    let modification = |name: &str, body: bool| {
        let mut fields = vec![
            status(),
            ("headers", values(&format!("{name}Header")), "Headers"),
            ("json", values(&format!("{name}JsonKey")), "JSON body keys"),
        ];
        if body {
            fields.push((
                "body",
                AttributeType::string(),
                "Whole body to send instead",
            ));
        }
        apigw_block(name, fields)
    };
    apigw_block(
        "ResponseTransformation",
        vec![
            (
                "allow",
                apigw_block(
                    "ResponseAllow",
                    vec![(
                        "json_keys",
                        string_list(),
                        "JSON body keys to keep (others are dropped)",
                    )],
                ),
                "What to keep",
            ),
            (
                "remove",
                apigw_block(
                    "ResponseRemove",
                    vec![
                        status(),
                        ("header_keys", string_list(), "Headers"),
                        ("json_keys", string_list(), "JSON body keys"),
                    ],
                ),
                "What to remove",
            ),
            (
                "rename",
                apigw_block(
                    "ResponseRename",
                    vec![
                        status(),
                        ("headers", renames("ResponseRenameHeader"), "Headers"),
                        ("json", renames("ResponseRenameJsonKey"), "JSON body keys"),
                    ],
                ),
                "What to rename (from, to)",
            ),
            (
                "replace",
                modification("ResponseReplace", true),
                "Values to replace",
            ),
            (
                "add",
                modification("ResponseAdd", false),
                "Values to add when missing",
            ),
            (
                "append",
                modification("ResponseAppend", false),
                "Values to append",
            ),
        ],
    )
}

pub(crate) fn apigw_route() -> ValidatedResourceSchema {
    let restriction = apigw_ip_restriction();
    expect_diagnostic(
        ResourceSchema::new(APIGW_ROUTE)
            .with_description("API Gateway route: which requests reach a service.")
            .attribute(
                AttributeSchema::required("service_id", AttributeType::string())
                    .create_only()
                    .with_description("ID of the service. Changing it replaces the route")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .with_description("Route name: letters, digits and underscores")
                    .build(),
            )
            .attribute(apigw_tags("route"))
            .attribute(optional_with(
                "protocols",
                AttributeType::string(),
                apigw_string_default("https"),
                "Protocols the route accepts: https",
            ))
            .attribute(
                AttributeSchema::optional("path", AttributeType::string())
                    .with_description("Path the route matches")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("hosts", string_list())
                    .with_description("Host names the route matches")
                    .build(),
            )
            .attribute(optional_with(
                "methods",
                string_list(),
                apigw_all_methods(),
                "HTTP methods the route matches",
            ))
            .attribute(optional_with(
                "https_redirect_status_code",
                AttributeType::int(),
                apigw_int_default(426),
                "Status code for plain HTTP requests: 301, 302, 303, 307, 308 or 426",
            ))
            .attribute(optional_with(
                "regex_priority",
                AttributeType::int(),
                apigw_int_default(0),
                "Priority among routes whose paths are regular expressions (0 to 255)",
            ))
            .attribute(optional_with(
                "strip_path",
                AttributeType::bool(),
                bool_default(true),
                "Whether the matched path is removed before forwarding",
            ))
            .attribute(optional_with(
                "preserve_host",
                AttributeType::bool(),
                bool_default(false),
                "Whether the client's Host header is forwarded",
            ))
            .attribute(optional_with(
                "request_buffering",
                AttributeType::bool(),
                bool_default(true),
                "Whether request bodies are buffered",
            ))
            .attribute(optional_with(
                "response_buffering",
                AttributeType::bool(),
                bool_default(true),
                "Whether response bodies are buffered",
            ))
            .attribute(
                AttributeSchema::optional("ip_restriction", restriction)
                    .with_description("Source address restriction. Leave it out for none")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional(
                    "authorized_group_ids",
                    AttributeType::unordered_list(AttributeType::string()),
                )
                .with_description(
                    "IDs of the groups (sakura.apigw.Group) whose users may call the route. \
                     Leave it out to let every authenticated client call it",
                )
                .build(),
            )
            .attribute(
                AttributeSchema::optional("request_transformation", apigw_request_transformation())
                    .with_description(
                        "How requests are changed before they reach the service. Leave it out \
                         for none",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional(
                    "response_transformation",
                    apigw_response_transformation(),
                )
                .with_description(
                    "How responses are changed before they reach the client. Leave it out for \
                     none",
                )
                .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("route_id", AttributeType::string())
                    .with_description("Route ID assigned by SAKURA Cloud")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("host", AttributeType::string())
                    .with_description("Host name the route is served at")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("created_at", AttributeType::string())
                    .with_description("Creation time (RFC 3339)")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn apigw_group() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(APIGW_GROUP)
            .with_description(
                "API Gateway group: users in it may call the routes that authorize it.",
            )
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .with_description("Group name: letters, digits and underscores")
                    .build(),
            )
            .attribute(apigw_tags("group"))
            .attribute(
                AttributeSchema::provider_populated("group_id", AttributeType::string())
                    .with_description("Group ID assigned by SAKURA Cloud")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("created_at", AttributeType::string())
                    .with_description("Creation time (RFC 3339)")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn apigw_oidc() -> ValidatedResourceSchema {
    let strings = |name: &str, d: &str| {
        AttributeSchema::optional(name, string_list())
            .with_description(d)
            .build()
    };
    expect_diagnostic(
        ResourceSchema::new(APIGW_OIDC)
            .with_description(
                "API Gateway OIDC settings: an identity provider that services with \
                 authentication = oidc check clients against.",
            )
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .with_description("Name: letters, digits and underscores")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("authentication_methods", string_list())
                    .with_description("OIDC flows to accept: authorizationCodeFlow, accessToken")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("issuer", AttributeType::string())
                    .with_description("Issuer URL of the identity provider")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("client_id", AttributeType::string())
                    .with_description("Client ID at the identity provider")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("client_secret", AttributeType::string())
                    .write_only()
                    .with_description(
                        "Client secret at the identity provider. Never read back. Write it with \
                         secret(...)",
                    )
                    .build(),
            )
            .attribute(strings("scopes", "Scopes to request, such as openid"))
            .attribute(strings(
                "token_audiences",
                "Values the token's aud claim must contain",
            ))
            .attribute(optional_with(
                "hide_credentials",
                AttributeType::bool(),
                bool_default(false),
                "Whether to keep the credentials from the upstream service",
            ))
            .attribute(optional_with(
                "use_session",
                AttributeType::bool(),
                bool_default(false),
                "Whether API Gateway keeps the credentials as a session",
            ))
            .attribute(
                AttributeSchema::provider_populated("oidc_id", AttributeType::string())
                    .with_description("OIDC settings ID assigned by SAKURA Cloud")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("created_at", AttributeType::string())
                    .with_description("Creation time (RFC 3339)")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn apigw_user() -> ValidatedResourceSchema {
    let secret = |name: &str, d: &str| {
        StructField::required(name, AttributeType::string())
            .write_only()
            .with_description(format!("{d}. Never read back. Write it with secret(...)"))
            .build()
    };
    let basic = AttributeType::struct_(
        "BasicAuth",
        vec![
            StructField::required("username", AttributeType::string())
                .with_description("User name for Basic authentication")
                .build(),
            secret("password", "Password for Basic authentication"),
        ],
    );
    let jwt = AttributeType::struct_(
        "Jwt",
        vec![
            StructField::required("key", AttributeType::string())
                .with_description("Key that identifies the JWT credential")
                .build(),
            secret("secret", "Secret the tokens are signed with"),
            StructField::required("algorithm", AttributeType::string())
                .with_description("Signing algorithm: HS256, HS384 or HS512")
                .build(),
        ],
    );
    let hmac = AttributeType::struct_(
        "HmacAuth",
        vec![
            StructField::required("username", AttributeType::string())
                .with_description("User name for HMAC authentication")
                .build(),
            secret("secret", "Secret for HMAC signatures"),
        ],
    );
    let authentication = AttributeType::struct_(
        "Authentication",
        vec![
            StructField::optional("basic_auth", basic)
                .with_description("Basic authentication credentials")
                .build(),
            StructField::optional("jwt", jwt)
                .with_description("JWT credentials")
                .build(),
            StructField::optional("hmac_auth", hmac)
                .with_description("HMAC credentials")
                .build(),
        ],
    );
    expect_diagnostic(
        ResourceSchema::new(APIGW_USER)
            .with_description("API Gateway user: a client that calls routes, with credentials.")
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .with_description("User name: letters, digits and underscores")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("custom_id", AttributeType::string())
                    .with_description("Your own identifier for the user")
                    .build(),
            )
            .attribute(apigw_tags("user"))
            .attribute(
                AttributeSchema::optional("ip_restriction", apigw_ip_restriction())
                    .with_description("Source address restriction. Leave it out for none")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional(
                    "group_ids",
                    AttributeType::unordered_list(AttributeType::string()),
                )
                .with_description("IDs of the groups (sakura.apigw.Group) the user is in")
                .build(),
            )
            .attribute(
                AttributeSchema::optional("authentication", authentication)
                    .with_description(
                        "Credentials the user calls routes with. Credentials can be added or \
                         changed but not removed; replace the user to remove them",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("user_id", AttributeType::string())
                    .with_description("User ID assigned by SAKURA Cloud")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("created_at", AttributeType::string())
                    .with_description("Creation time (RFC 3339)")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn apigw_domain() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(APIGW_DOMAIN)
            .with_description(
                "API Gateway custom domain: a host name that routes can be served at.",
            )
            .attribute(
                AttributeSchema::required("domain_name", AttributeType::string())
                    .create_only()
                    .with_description("Domain name, in lower case. Changing it replaces the domain")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("certificate_id", AttributeType::string())
                    .with_description(
                        "ID of the certificate (sakura.apigw.Cert) served for the domain",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("domain_id", AttributeType::string())
                    .with_description("Domain ID assigned by SAKURA Cloud")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("certificate_name", AttributeType::string())
                    .with_description("Name of the certificate")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("created_at", AttributeType::string())
                    .with_description("Creation time (RFC 3339)")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn apigw_cert() -> ValidatedResourceSchema {
    let pair = |name: &str| {
        AttributeType::struct_(
            name,
            vec![
                StructField::required("cert", AttributeType::string())
                    .write_only()
                    .with_description(
                        "Certificate chain in PEM. Never read back; write it with secret(...)",
                    )
                    .build(),
                StructField::required("key", AttributeType::string())
                    .write_only()
                    .with_description(
                        "Private key in PEM. Never read back; write it with secret(...)",
                    )
                    .build(),
            ],
        )
    };
    let expiry = |name: &str, d: &str| {
        AttributeSchema::provider_populated(name, AttributeType::string())
            .with_description(d)
            .build()
    };
    expect_diagnostic(
        ResourceSchema::new(APIGW_CERT)
            .with_description(
                "API Gateway certificate: an uploaded TLS certificate for custom domains.",
            )
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .create_only()
                    .with_description(
                        "Certificate name: letters, digits, hyphens, underscores and periods. \
                         Changing it replaces the certificate",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("rsa", pair("RsaCertificate"))
                    .with_description("RSA certificate and key")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("ecdsa", pair("EcdsaCertificate"))
                    .with_description("ECDSA certificate and key")
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("certificate_id", AttributeType::string())
                    .with_description("Certificate ID assigned by SAKURA Cloud")
                    .build(),
            )
            .attribute(expiry(
                "rsa_expired_at",
                "When the RSA certificate expires (RFC 3339)",
            ))
            .attribute(expiry(
                "ecdsa_expired_at",
                "When the ECDSA certificate expires (RFC 3339)",
            ))
            .attribute(
                AttributeSchema::provider_populated("created_at", AttributeType::string())
                    .with_description("Creation time (RFC 3339)")
                    .build(),
            )
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// `sakura.monitoring_suite.LogStorage`.
pub(crate) const MONITORING_SUITE_LOG_STORAGE: &str = "monitoring_suite.LogStorage";
/// `sakura.monitoring_suite.MetricStorage`.
pub(crate) const MONITORING_SUITE_METRIC_STORAGE: &str = "monitoring_suite.MetricStorage";
/// `sakura.monitoring_suite.TraceStorage`.
pub(crate) const MONITORING_SUITE_TRACE_STORAGE: &str = "monitoring_suite.TraceStorage";
/// `sakura.monitoring_suite.LogRouting`.
pub(crate) const MONITORING_SUITE_LOG_ROUTING: &str = "monitoring_suite.LogRouting";
/// `sakura.monitoring_suite.MetricRouting`.
pub(crate) const MONITORING_SUITE_METRIC_ROUTING: &str = "monitoring_suite.MetricRouting";
/// `sakura.monitoring_suite.AlertProject`.
pub(crate) const MONITORING_SUITE_ALERT_PROJECT: &str = "monitoring_suite.AlertProject";
/// `sakura.monitoring_suite.Dashboard`.
pub(crate) const MONITORING_SUITE_DASHBOARD: &str = "monitoring_suite.Dashboard";
/// `sakura.monitoring_suite.AlertRule`.
pub(crate) const MONITORING_SUITE_ALERT_RULE: &str = "monitoring_suite.AlertRule";
/// `sakura.monitoring_suite.AlertLogMeasureRule`.
pub(crate) const MONITORING_SUITE_ALERT_LOG_MEASURE_RULE: &str =
    "monitoring_suite.AlertLogMeasureRule";
/// `sakura.monitoring_suite.AlertNotificationTarget`.
pub(crate) const MONITORING_SUITE_ALERT_NOTIFICATION_TARGET: &str =
    "monitoring_suite.AlertNotificationTarget";
/// `sakura.monitoring_suite.AlertNotificationRouting`.
pub(crate) const MONITORING_SUITE_ALERT_NOTIFICATION_ROUTING: &str =
    "monitoring_suite.AlertNotificationRouting";

fn populated(name: &str, ty: AttributeType, d: &str) -> AttributeSchema {
    AttributeSchema::provider_populated(name, ty)
        .with_description(d)
        .build()
}

fn storage_name(noun: &str) -> AttributeSchema {
    AttributeSchema::required("name", AttributeType::string())
        .with_description(format!("Name of the {noun}, up to 64 characters"))
        .build()
}

fn storage_is_system(noun: &str) -> AttributeSchema {
    AttributeSchema::optional("is_system", AttributeType::bool())
        .create_only()
        .with_default(bool_default(false))
        .with_description(format!(
            "Whether this is a system {noun}, for SAKURA Cloud's own telemetry. Changing it \
             replaces the storage"
        ))
        .build()
}

/// Classification, KMS key and service principal of a log or trace storage.
fn storage_encryption() -> Vec<AttributeSchema> {
    vec![
        AttributeSchema::optional("classification", AttributeType::string())
            .create_only()
            .with_default(apigw_string_default("shared"))
            .with_description(
                "Bucket classification: shared or dedicated. Changing it replaces the storage",
            )
            .build(),
        AttributeSchema::optional("kms_key_id", AttributeType::string())
            .create_only()
            .with_description(
                "ID of the KMS key (sakura.kms.Key) that encrypts a dedicated storage. Changing \
                 it replaces the storage",
            )
            .build(),
        AttributeSchema::optional("service_principal_id", AttributeType::string())
            .with_description(
                "ID of the service principal (sakura.iam.ServicePrincipal) that reads the KMS key",
            )
            .build(),
    ]
}

fn retention(name: &str, d: &str) -> AttributeSchema {
    AttributeSchema::optional(name, AttributeType::int())
        .with_default(apigw_int_default(31))
        .with_description(d)
        .build()
}

fn storage_common(schema: ResourceSchema, noun: &str) -> ResourceSchema {
    schema
        .attribute(populated(
            "resource_id",
            AttributeType::string(),
            &format!("{noun} ID assigned by SAKURA Cloud"),
        ))
        .attribute(populated(
            "created_at",
            AttributeType::string(),
            "Creation time (RFC 3339)",
        ))
}

fn ingester(schema: ResourceSchema) -> ResourceSchema {
    schema
        .attribute(populated(
            "ingester_address",
            AttributeType::string(),
            "Address that telemetry is sent to",
        ))
        .attribute(populated(
            "ingester_insecure",
            AttributeType::bool(),
            "Whether the ingester accepts plain connections",
        ))
}

pub(crate) fn monitoring_suite_log_storage() -> ValidatedResourceSchema {
    let mut schema = ResourceSchema::new(MONITORING_SUITE_LOG_STORAGE)
        .with_description("Monitoring Suite log storage.")
        .attribute(storage_name("log storage"))
        .attribute(storage_is_system("log storage"));
    for attribute in storage_encryption() {
        schema = schema.attribute(attribute);
    }
    let schema = schema.attribute(retention("expire_day", "Days logs are kept (1 to 730)"));
    expect_diagnostic(
        ingester(storage_common(schema, "Log storage"))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn monitoring_suite_metric_storage() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(MONITORING_SUITE_METRIC_STORAGE)
        .with_description("Monitoring Suite metric storage.")
        .attribute(storage_name("metric storage"))
        .attribute(storage_is_system("metric storage"))
        .attribute(populated(
            "endpoint_address",
            AttributeType::string(),
            "Address that metrics are written to and queried at",
        ));
    expect_diagnostic(
        storage_common(schema, "Metric storage")
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn monitoring_suite_trace_storage() -> ValidatedResourceSchema {
    let mut schema = ResourceSchema::new(MONITORING_SUITE_TRACE_STORAGE)
        .with_description("Monitoring Suite trace storage.")
        .attribute(storage_name("trace storage"));
    for attribute in storage_encryption() {
        schema = schema.attribute(attribute);
    }
    let schema = schema.attribute(retention(
        "retention_period_days",
        "Days traces are kept (1 to 730)",
    ));
    expect_diagnostic(
        ingester(storage_common(schema, "Trace storage"))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

fn monitoring_suite_routing(
    resource_type: &str,
    noun: &str,
    storage_key: &str,
    storage: &str,
) -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(resource_type)
            .with_description(format!(
                "Monitoring Suite {noun} routing: sends a service's {noun}s to a {noun} storage."
            ))
            .attribute(
                AttributeSchema::required(storage_key, AttributeType::string())
                    .with_description(format!("ID of the {storage} ({noun}s go there)"))
                    .build(),
            )
            .attribute(
                AttributeSchema::required("publisher_code", AttributeType::string())
                    .with_description("Code of the publisher (the service that sends them)")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("variant", AttributeType::string())
                    .with_description("Variant of the publisher's telemetry")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("resource_id", AttributeType::string())
                    .with_description("ID of the resource whose telemetry is routed")
                    .build(),
            )
            .attribute(populated(
                "routing_id",
                AttributeType::string(),
                "Routing UID assigned by SAKURA Cloud",
            ))
            .attribute(populated(
                "created_at",
                AttributeType::string(),
                "Creation time (RFC 3339)",
            ))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn monitoring_suite_log_routing() -> ValidatedResourceSchema {
    monitoring_suite_routing(
        MONITORING_SUITE_LOG_ROUTING,
        "log",
        "log_storage_id",
        "log storage (sakura.monitoring_suite.LogStorage)",
    )
}

pub(crate) fn monitoring_suite_metric_routing() -> ValidatedResourceSchema {
    monitoring_suite_routing(
        MONITORING_SUITE_METRIC_ROUTING,
        "metric",
        "metrics_storage_id",
        "metric storage (sakura.monitoring_suite.MetricStorage)",
    )
}

fn alert_project_id() -> AttributeSchema {
    AttributeSchema::required("project_id", AttributeType::string())
        .with_description("ID of the alert project (sakura.monitoring_suite.AlertProject)")
        .create_only()
        .build()
}

pub(crate) fn monitoring_suite_alert_project() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(MONITORING_SUITE_ALERT_PROJECT)
            .with_description(
                "Monitoring Suite alert project: holds alert rules, notification targets and \
                 notification routings.",
            )
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .with_description("Name of the project, up to 64 characters")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("description", AttributeType::string())
                    .with_description("Description, up to 512 characters")
                    .build(),
            )
            .attribute(populated(
                "project_id",
                AttributeType::string(),
                "Project ID assigned by SAKURA Cloud",
            ))
            .attribute(populated(
                "resource_id",
                AttributeType::string(),
                "Resource ID of the project",
            ))
            .attribute(populated(
                "created_at",
                AttributeType::string(),
                "Creation time (RFC 3339)",
            ))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn monitoring_suite_alert_rule() -> ValidatedResourceSchema {
    let bool_off = |name: &str, d: &str| {
        AttributeSchema::optional(name, AttributeType::bool())
            .with_description(d)
            .with_default(Value::Concrete(ConcreteValue::Bool(false)))
            .build()
    };
    let duration = |name: &str, d: &str| {
        AttributeSchema::optional(name, AttributeType::int())
            .with_description(d)
            .with_default(Value::Concrete(ConcreteValue::Int(0)))
            .build()
    };
    let optional = |name: &str, d: &str| {
        AttributeSchema::optional(name, AttributeType::string())
            .with_description(d)
            .build()
    };
    expect_diagnostic(
        ResourceSchema::new(MONITORING_SUITE_ALERT_RULE)
            .with_description(
                "Monitoring Suite alert rule: a PromQL query on a metric storage, with warning \
                 and critical thresholds.",
            )
            .attribute(alert_project_id())
            .attribute(
                AttributeSchema::required("metrics_storage_id", AttributeType::string())
                    .with_description(
                        "ID of the metric storage (sakura.monitoring_suite.MetricStorage) the \
                         query runs on",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::required("query", AttributeType::string())
                    .with_description("PromQL query, up to 2048 characters")
                    .build(),
            )
            .attribute(optional("name", "Name of the rule, up to 64 characters"))
            .attribute(optional("format", "Format of the value in notifications"))
            .attribute(optional("template", "Template of the notification message"))
            .attribute(bool_off(
                "enabled_warning",
                "Whether the warning threshold is checked",
            ))
            .attribute(bool_off(
                "enabled_critical",
                "Whether the critical threshold is checked",
            ))
            .attribute(optional(
                "threshold_warning",
                "Warning threshold, such as `>80`",
            ))
            .attribute(optional(
                "threshold_critical",
                "Critical threshold, such as `>90`",
            ))
            .attribute(duration(
                "threshold_duration_warning",
                "Seconds the warning threshold must be exceeded before an alert",
            ))
            .attribute(duration(
                "threshold_duration_critical",
                "Seconds the critical threshold must be exceeded before an alert",
            ))
            .attribute(populated(
                "rule_id",
                AttributeType::string(),
                "Rule UID assigned by SAKURA Cloud",
            ))
            .attribute(populated(
                "open",
                AttributeType::bool(),
                "Whether an alert of the rule is open",
            ))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn monitoring_suite_alert_log_measure_rule() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(MONITORING_SUITE_ALERT_LOG_MEASURE_RULE)
            .with_def(JSON_VALUE, json_value())
            .with_description(
                "Monitoring Suite log measure rule: counts the logs of a log storage that \
                 match and writes the count to a metric storage, where alert rules can query \
                 it.",
            )
            .attribute(alert_project_id())
            .attribute(
                AttributeSchema::required("log_storage_id", AttributeType::string())
                    .with_description(
                        "ID of the log storage (sakura.monitoring_suite.LogStorage) to read",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::required("metrics_storage_id", AttributeType::string())
                    .with_description(
                        "ID of the metric storage (sakura.monitoring_suite.MetricStorage) to \
                         write the count to",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("name", AttributeType::string())
                    .with_description("Name of the rule, up to 64 characters")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("description", AttributeType::string())
                    .with_description("Description, up to 512 characters")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("version", AttributeType::string())
                    .with_description("Version of the rule format; only `v1` exists")
                    .with_default(Value::Concrete(ConcreteValue::String("v1".into())))
                    .build(),
            )
            .attribute(
                AttributeSchema::required(
                    "matchers",
                    AttributeType::list(AttributeType::map(AttributeType::ref_(JSON_VALUE))),
                )
                .with_description(
                    "Matchers a log must satisfy, written as maps in the API's form, such as \
                     `{ type = \"string\", field = \"log_name\", operator = \"like\", value = \
                     \"%error%\", value_list = [] }`. `and` and `or` matchers nest more matchers",
                )
                .build(),
            )
            .attribute(populated(
                "log_measure_rule_id",
                AttributeType::string(),
                "Log measure rule UID assigned by SAKURA Cloud",
            ))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn monitoring_suite_alert_notification_target() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(MONITORING_SUITE_ALERT_NOTIFICATION_TARGET)
            .with_description(
                "Monitoring Suite alert notification target: where the alerts of a project are \
                 sent.",
            )
            .attribute(alert_project_id())
            .attribute(
                AttributeSchema::required("service_type", AttributeType::string())
                    .with_description(
                        "Service that receives the alerts: `SAKURA_SIMPLE_NOTICE` (Simple \
                         Notification) or `SAKURA_EVENT_BUS` (EventBus)",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("url", AttributeType::string())
                    .with_description("URL of the receiver, up to 2048 characters")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("description", AttributeType::string())
                    .with_description("Description, up to 512 characters")
                    .build(),
            )
            .attribute(populated(
                "notification_target_id",
                AttributeType::string(),
                "Notification target UID assigned by SAKURA Cloud",
            ))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn monitoring_suite_alert_notification_routing() -> ValidatedResourceSchema {
    let match_label = AttributeType::struct_(
        "AlertMatchLabel",
        vec![
            StructField::required("name", AttributeType::string())
                .with_description("Label name")
                .build(),
            StructField::required("value", AttributeType::string())
                .with_description("Label value")
                .build(),
        ],
    );
    expect_diagnostic(
        ResourceSchema::new(MONITORING_SUITE_ALERT_NOTIFICATION_ROUTING)
            .with_description(
                "Monitoring Suite alert notification routing: sends the alerts whose labels \
                 match to a notification target.",
            )
            .attribute(alert_project_id())
            .attribute(
                AttributeSchema::required("notification_target_id", AttributeType::string())
                    .with_description(
                        "UID of the notification target \
                         (sakura.monitoring_suite.AlertNotificationTarget)",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::required("match_labels", AttributeType::list(match_label))
                    .with_description(
                        "Labels an alert must carry to be routed; `[]` routes every alert",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("resend_interval_minutes", AttributeType::int())
                    .with_description("Minutes before an open alert is sent again")
                    .build(),
            )
            .attribute(populated(
                "routing_id",
                AttributeType::string(),
                "Routing UID assigned by SAKURA Cloud",
            ))
            .attribute(populated(
                "order",
                AttributeType::int(),
                "Position of the routing in the project (routings are tried in order)",
            ))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn monitoring_suite_dashboard() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(MONITORING_SUITE_DASHBOARD)
            .with_description("Monitoring Suite dashboard (a dashboard project).")
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .with_description("Name of the dashboard, up to 64 characters")
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("description", AttributeType::string())
                    .with_description("Description, up to 512 characters")
                    .build(),
            )
            .attribute(populated(
                "dashboard_id",
                AttributeType::string(),
                "Dashboard ID assigned by SAKURA Cloud",
            ))
            .attribute(populated(
                "resource_id",
                AttributeType::string(),
                "Resource ID of the dashboard",
            ))
            .attribute(populated(
                "created_at",
                AttributeType::string(),
                "Creation time (RFC 3339)",
            ))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// `sakura.networking_suite.SubnetGroup`.
pub(crate) const NETWORKING_SUITE_SUBNET_GROUP: &str = "networking_suite.SubnetGroup";
/// `sakura.networking_suite.Subnet`.
pub(crate) const NETWORKING_SUITE_SUBNET: &str = "networking_suite.Subnet";
/// `sakura.networking_suite.Address`.
pub(crate) const NETWORKING_SUITE_ADDRESS: &str = "networking_suite.Address";

fn networking_suite_named(schema: ResourceSchema, noun: &str) -> ResourceSchema {
    schema
        .attribute(
            AttributeSchema::required("name", AttributeType::string())
                .with_description(format!("Name of the {noun}"))
                .build(),
        )
        .attribute(
            AttributeSchema::optional("description", AttributeType::string())
                .with_description("Description")
                .build(),
        )
}

fn networking_suite_srn(noun: &str) -> AttributeSchema {
    populated(
        "srn",
        AttributeType::string(),
        &format!("SAKURA resource name (SRN) of the {noun}"),
    )
}

pub(crate) fn networking_suite_subnet_group() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(NETWORKING_SUITE_SUBNET_GROUP).with_description(
        "Networking Suite subnet group: a region's IPv4 address range that subnets are cut \
         from.",
    );
    expect_diagnostic(
        networking_suite_named(schema, "subnet group")
            .attribute(
                AttributeSchema::required("ipv4_address_range_cidr", AttributeType::string())
                    .with_description("IPv4 address range in CIDR notation")
                    .create_only()
                    .build(),
            )
            .attribute(
                AttributeSchema::required("region", AttributeType::string())
                    .with_description("Region code, such as is1")
                    .create_only()
                    .build(),
            )
            .attribute(networking_suite_srn("subnet group"))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn networking_suite_subnet() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(NETWORKING_SUITE_SUBNET).with_description(
        "Networking Suite subnet: a zone's part of a subnet group's address range.",
    );
    expect_diagnostic(
        networking_suite_named(schema, "subnet")
            .attribute(
                AttributeSchema::required("subnet_group_srn", AttributeType::string())
                    .with_description(
                        "SRN of the subnet group (sakura.networking_suite.SubnetGroup)",
                    )
                    .create_only()
                    .build(),
            )
            .attribute(
                AttributeSchema::required("ipv4_address_range_cidr", AttributeType::string())
                    .with_description(
                        "IPv4 address range in CIDR notation, inside the subnet group's range \
                         and not overlapping its other subnets",
                    )
                    .create_only()
                    .build(),
            )
            .attribute(
                AttributeSchema::required("zone", AttributeType::string())
                    .with_description("Zone code in the subnet group's region, such as is1c")
                    .create_only()
                    .build(),
            )
            .attribute(networking_suite_srn("subnet"))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn networking_suite_address() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(NETWORKING_SUITE_ADDRESS)
            .with_description(
                "Networking Suite address: an IPv4 address reserved in a subnet for a service \
                 endpoint gateway.",
            )
            .attribute(
                AttributeSchema::required("subnet_srn", AttributeType::string())
                    .with_description("SRN of the subnet (sakura.networking_suite.Subnet)")
                    .create_only()
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("ip_address", AttributeType::string())
                    .with_description("IPv4 address. Leave it out to get a free one")
                    .create_only()
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("address_type", AttributeType::string())
                    .with_description("Address type; only SERVICE_ENDPOINT_GATEWAY_ADDRESS")
                    .with_default(Value::Concrete(ConcreteValue::String(
                        "SERVICE_ENDPOINT_GATEWAY_ADDRESS".into(),
                    )))
                    .create_only()
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("ip_version", AttributeType::string())
                    .with_description("IP version; only IPv4")
                    .with_default(Value::Concrete(ConcreteValue::String("IPv4".into())))
                    .create_only()
                    .build(),
            )
            .attribute(networking_suite_srn("address"))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// `sakura.cloudhsm.CloudHSM`.
pub(crate) const CLOUDHSM_CLOUDHSM: &str = "cloudhsm.CloudHSM";
/// `sakura.cloudhsm.Client`.
pub(crate) const CLOUDHSM_CLIENT: &str = "cloudhsm.Client";
/// `sakura.cloudhsm.License`.
pub(crate) const CLOUDHSM_LICENSE: &str = "cloudhsm.License";
/// `sakura.cloudhsm.Peer`.
pub(crate) const CLOUDHSM_PEER: &str = "cloudhsm.Peer";

fn cloudhsm_named(schema: ResourceSchema, noun: &str) -> ResourceSchema {
    schema
        .attribute(
            AttributeSchema::required("name", AttributeType::string())
                .with_description(format!("Name of the {noun}, up to 255 characters"))
                .build(),
        )
        .attribute(
            AttributeSchema::optional("description", AttributeType::string())
                .with_description("Description")
                .build(),
        )
        .attribute(
            AttributeSchema::optional("tags", string_list())
                .with_description("Tags")
                .build(),
        )
}

fn cloudhsm_parent() -> AttributeSchema {
    AttributeSchema::required("cloudhsm_id", AttributeType::string())
        .with_description("ID of the CloudHSM (sakura.cloudhsm.CloudHSM)")
        .create_only()
        .build()
}

pub(crate) fn cloudhsm_cloudhsm() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(CLOUDHSM_CLOUDHSM)
        .with_description("CloudHSM: a partition on a hardware security module.")
        .default_prevent_destroy();
    expect_diagnostic(
        cloudhsm_named(schema, "CloudHSM")
            .attribute(
                AttributeSchema::required("ipv4_network_address", AttributeType::string())
                    .with_description(
                        "Network address the HSM gets an address in, such as 192.168.100.0",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::required("ipv4_prefix_length", AttributeType::int())
                    .with_description("Prefix length of the network, such as 24")
                    .build(),
            )
            .attribute(populated(
                "cloudhsm_id",
                AttributeType::string(),
                "CloudHSM ID assigned by SAKURA Cloud",
            ))
            .attribute(populated(
                "ipv4_address",
                AttributeType::string(),
                "Address of the HSM in the network",
            ))
            .attribute(populated(
                "availability",
                AttributeType::string(),
                "precreate, available or discontinued",
            ))
            .attribute(populated(
                "local_router_id",
                AttributeType::string(),
                "ID of the local router the HSM is reached through",
            ))
            .attribute(populated(
                "partition_name",
                AttributeType::string(),
                "Name of the partition on the HSM",
            ))
            .attribute(populated(
                "partition_id",
                AttributeType::string(),
                "ID of the partition on the HSM",
            ))
            .attribute(populated(
                "server_certificate",
                AttributeType::string(),
                "Server certificate of the HSM (PEM)",
            ))
            .attribute(populated(
                "created_at",
                AttributeType::string(),
                "Creation time",
            ))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn cloudhsm_client() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(CLOUDHSM_CLIENT)
            .with_description("CloudHSM client: a certificate allowed to use a CloudHSM.")
            .attribute(cloudhsm_parent())
            .attribute(
                AttributeSchema::required("name", AttributeType::string())
                    .with_description("Name of the client, up to 255 characters")
                    .build(),
            )
            .attribute(
                AttributeSchema::required("certificate", AttributeType::string())
                    .with_description("Client certificate (PEM)")
                    .create_only()
                    .build(),
            )
            .attribute(populated(
                "client_id",
                AttributeType::string(),
                "Client ID assigned by SAKURA Cloud",
            ))
            .attribute(populated(
                "availability",
                AttributeType::string(),
                "precreate, available or discontinued",
            ))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn cloudhsm_license() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(CLOUDHSM_LICENSE)
        .with_description("CloudHSM software license: the license for the HSM client software.");
    expect_diagnostic(
        cloudhsm_named(schema, "license")
            .attribute(
                AttributeSchema::optional("service_class", AttributeType::string())
                    .with_description("License type; only cloud/cloudhsm/license/l7 (Type-L7)")
                    .with_default(Value::Concrete(ConcreteValue::String(
                        crate::cloudhsm_resource::LICENSE_CLASS.into(),
                    )))
                    .create_only()
                    .build(),
            )
            .attribute(populated(
                "license_id",
                AttributeType::string(),
                "License ID assigned by SAKURA Cloud",
            ))
            .attribute(populated(
                "created_at",
                AttributeType::string(),
                "Creation time",
            ))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

pub(crate) fn cloudhsm_peer() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(CLOUDHSM_PEER)
            .with_description(
                "CloudHSM peer: pairs a CloudHSM's local router with another local router.",
            )
            .attribute(cloudhsm_parent())
            .attribute(
                AttributeSchema::required("router_id", AttributeType::string())
                    .with_description("Resource ID of the local router to pair with")
                    .create_only()
                    .build(),
            )
            .attribute(
                AttributeSchema::required("secret_key", AttributeType::string())
                    .write_only()
                    .create_only()
                    .with_description(
                        "Pairing secret of that local router. Never read back. Write it with \
                         secret(...)",
                    )
                    .build(),
            )
            .attribute(populated(
                "enabled",
                AttributeType::bool(),
                "Whether the pairing is enabled",
            ))
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}

/// `sakura.addon.Ai`.
pub(crate) const ADDON_AI: &str = "addon.Ai";
/// `sakura.addon.Datalake`.
pub(crate) const ADDON_DATALAKE: &str = "addon.Datalake";
/// `sakura.addon.Dwh`.
pub(crate) const ADDON_DWH: &str = "addon.Dwh";
/// `sakura.addon.Etl`.
pub(crate) const ADDON_ETL: &str = "addon.Etl";
/// `sakura.addon.Query`.
pub(crate) const ADDON_QUERY: &str = "addon.Query";
/// `sakura.addon.Search`.
pub(crate) const ADDON_SEARCH: &str = "addon.Search";
/// `sakura.addon.Streaming`.
pub(crate) const ADDON_STREAMING: &str = "addon.Streaming";

/// The attributes every add-on has: the region and what the deployment
/// reports.
fn addon_common(schema: ResourceSchema, noun: &str) -> ResourceSchema {
    schema
        .attribute(
            AttributeSchema::optional("location", AttributeType::string())
                .with_description("Region to deploy in; only japaneast")
                .with_default(Value::Concrete(ConcreteValue::String(
                    crate::addon_resource::LOCATION.into(),
                )))
                .create_only()
                .build(),
        )
        .attribute(populated(
            "resource_group_name",
            AttributeType::string(),
            &format!("Name of the resource group the {noun} is deployed in"),
        ))
        .attribute(populated(
            "deployment_name",
            AttributeType::string(),
            &format!("Name of the deployment that created the {noun}"),
        ))
        .attribute(populated(
            "url",
            AttributeType::string(),
            &format!("Control panel URL of the {noun}"),
        ))
}

fn addon_int(name: &str, description: &str) -> AttributeSchema {
    AttributeSchema::required(name, AttributeType::int())
        .with_description(description)
        .create_only()
        .build()
}

fn addon_schema(schema: ResourceSchema) -> ValidatedResourceSchema {
    expect_diagnostic(schema.validate().map_err(ProviderDiagnostic::new))
}

pub(crate) fn addon_ai() -> ValidatedResourceSchema {
    let schema =
        ResourceSchema::new(ADDON_AI).with_description("Add-on AI service (Azure AI Services).");
    addon_schema(
        addon_common(schema, "AI service").attribute(
            AttributeSchema::optional("sku", AttributeType::int())
                .with_description("SKU: 1 (S0), the only one")
                .with_default(Value::Concrete(ConcreteValue::Int(1)))
                .create_only()
                .build(),
        ),
    )
}

pub(crate) fn addon_datalake() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(ADDON_DATALAKE)
        .with_description("Add-on data lake (Azure Data Lake Storage).")
        .default_prevent_destroy();
    addon_schema(
        addon_common(schema, "data lake")
            .attribute(addon_int(
                "performance",
                "Performance: 1 (Standard) or 2 (Premium)",
            ))
            .attribute(addon_int(
                "redundancy",
                "Redundancy: 1 (LRS), 2 (GRS), 3 (ZRS) or 4 (GZRS)",
            )),
    )
}

pub(crate) fn addon_dwh() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(ADDON_DWH)
        .with_description("Add-on data warehouse.")
        .default_prevent_destroy();
    addon_schema(addon_common(schema, "data warehouse"))
}

pub(crate) fn addon_etl() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(ADDON_ETL).with_description("Add-on data ETL.");
    addon_schema(addon_common(schema, "ETL service"))
}

pub(crate) fn addon_query() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(ADDON_QUERY).with_description("Add-on query service.");
    addon_schema(addon_common(schema, "query service"))
}

pub(crate) fn addon_search() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(ADDON_SEARCH)
        .with_description("Add-on search service (Azure AI Search).")
        .default_prevent_destroy();
    addon_schema(
        addon_common(schema, "search service")
            .attribute(addon_int(
                "sku",
                "SKU: 1 (Free), 2 (Basic), 3 (Standard), 4 (Standard2), 5 (Standard3), \
                 6 (Standard3HD), 7 (StorageOptimizedL1) or 8 (StorageOptimizedL2)",
            ))
            .attribute(addon_int("replica_count", "Number of replicas, 1 to 12"))
            .attribute(addon_int(
                "partition_count",
                "Number of partitions: 1, 2, 3, 4, 6 or 12",
            )),
    )
}

pub(crate) fn addon_streaming() -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(ADDON_STREAMING)
        .with_description("Add-on streaming service (Azure Stream Analytics).");
    addon_schema(
        addon_common(schema, "streaming service").attribute(
            AttributeSchema::required("unit_count", AttributeType::string())
                .with_description(
                    "Streaming units: 3 (1/3 unit), 7 (2/3 unit), or 10 to 660 in steps of 10 \
                     (ten times the units)",
                )
                .create_only()
                .build(),
        ),
    )
}

/// `sakura.addon.Cdn`.
pub(crate) const ADDON_CDN: &str = "addon.Cdn";
/// `sakura.addon.Ddos`.
pub(crate) const ADDON_DDOS: &str = "addon.Ddos";
/// `sakura.addon.Waf`.
pub(crate) const ADDON_WAF: &str = "addon.Waf";

/// An Azure Front Door add-on: a pricing level, the route's path patterns
/// and the origin.
fn addon_front_door(resource_type: &str, description: &str, noun: &str) -> ValidatedResourceSchema {
    let schema = ResourceSchema::new(resource_type).with_description(description);
    addon_schema(
        addon_common(schema, noun)
            .attribute(addon_int(
                "pricing_level",
                "Front Door pricing level: 1 (Standard) or 2 (Premium)",
            ))
            .attribute(
                AttributeSchema::required("patterns", string_list())
                    .with_description(
                        "Path patterns of the route, such as /*; each starts with /, and * may \
                         only end a pattern after /",
                    )
                    .create_only()
                    .build(),
            )
            .attribute(
                AttributeSchema::required(
                    "origin",
                    AttributeType::struct_(
                        "AddonFrontDoorOrigin",
                        vec![
                            StructField::required("host_name", AttributeType::string())
                                .with_description(
                                    "Host name of the origin: a domain name, IPv4 or IPv6 \
                                     address, up to 100 characters",
                                )
                                .build(),
                            StructField::required("host_header", AttributeType::string())
                                .with_description(
                                    "Host header sent to the origin, up to 100 characters",
                                )
                                .build(),
                        ],
                    ),
                )
                .with_description("Where the route sends requests")
                .create_only()
                .build(),
            ),
    )
}

pub(crate) fn addon_cdn() -> ValidatedResourceSchema {
    addon_front_door(ADDON_CDN, "Add-on CDN (Azure Front Door).", "CDN")
}

pub(crate) fn addon_ddos() -> ValidatedResourceSchema {
    addon_front_door(
        ADDON_DDOS,
        "Add-on DDoS protection (Azure Front Door).",
        "DDoS protection",
    )
}

pub(crate) fn addon_waf() -> ValidatedResourceSchema {
    addon_front_door(ADDON_WAF, "Add-on WAF (Azure Front Door).", "WAF")
}
