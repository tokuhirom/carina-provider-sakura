//! SAKURA Cloud service principal keys and the RFC 7523 token exchange.
//!
//! A service principal key signs a short-lived RS256 JWT, which the IAM
//! token endpoint exchanges for a bearer access token
//! (`docs/adr/0002-service-principal-keys-only.md`). This follows
//! sacloud-sdk-go `common/saclient/rfc7523.go`: `iss` and `sub` are the
//! service principal ID, `aud` is the token endpoint, `kid` names the key,
//! and the assertion is valid for ten minutes.
//!
//! Only a [`Transport`](crate::transport::Transport) uses this module.
//! Request-building and resource code never see these values.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use carina_plugin_sdk::types::{ProviderError, Value};
use rsa::RsaPrivateKey;
use rsa::pkcs1::DecodeRsaPrivateKey;
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::DecodePrivateKey;
use rsa::sha2::Sha256;
use rsa::signature::{SignatureEncoding, Signer};
use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

/// The production IAM token endpoint (sacloud-sdk-go's default).
pub const DEFAULT_TOKEN_ENDPOINT: &str =
    "https://secure.sakura.ad.jp/cloud/api/iam/1.0/service-principals/oauth2/token";

/// Provider block attribute: the service principal ID.
pub const ATTR_SERVICE_PRINCIPAL_ID: &str = "service_principal_id";
/// Provider block attribute: the key ID (`kid`) of the service principal key.
pub const ATTR_SERVICE_PRINCIPAL_KEY_KID: &str = "service_principal_key_kid";
/// Provider block attribute: the PEM-encoded RSA private key.
pub const ATTR_PRIVATE_KEY: &str = "private_key";

/// Every credential attribute of the provider block.
pub const CREDENTIAL_ATTRIBUTES: [&str; 3] = [
    ATTR_SERVICE_PRINCIPAL_ID,
    ATTR_SERVICE_PRINCIPAL_KEY_KID,
    ATTR_PRIVATE_KEY,
];

/// How long a signed assertion is valid (sacloud-sdk-go uses 10 minutes).
const ASSERTION_LIFETIME_SECS: u64 = 600;
/// How far `nbf` is backdated to tolerate clock skew.
const ASSERTION_SKEW_SECS: u64 = 60;

/// A parsed service principal key. Its `Debug` output never shows the key.
#[derive(Clone)]
pub struct ServicePrincipalKey {
    service_principal_id: String,
    kid: String,
    signing_key: SigningKey<Sha256>,
}

impl fmt::Debug for ServicePrincipalKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServicePrincipalKey")
            .field("service_principal_id", &self.service_principal_id)
            .field("kid", &self.kid)
            .finish_non_exhaustive()
    }
}

/// Why credentials could not be read or used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialError(pub String);

impl fmt::Display for CredentialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CredentialError {}

impl From<CredentialError> for ProviderError {
    fn from(error: CredentialError) -> Self {
        ProviderError::invalid_input(error.0).for_provider(crate::PROVIDER_NAME)
    }
}

impl ServicePrincipalKey {
    /// Parse a key from its parts. `private_key_pem` may be PKCS#8
    /// (`BEGIN PRIVATE KEY`) or PKCS#1 (`BEGIN RSA PRIVATE KEY`), like
    /// sacloud-sdk-go accepts.
    pub fn new(
        service_principal_id: impl Into<String>,
        kid: impl Into<String>,
        private_key_pem: &str,
    ) -> Result<Self, CredentialError> {
        let service_principal_id = service_principal_id.into();
        let kid = kid.into();
        if service_principal_id.trim().is_empty() {
            return Err(CredentialError(format!(
                "{ATTR_SERVICE_PRINCIPAL_ID} must not be empty"
            )));
        }
        if kid.trim().is_empty() {
            return Err(CredentialError(format!(
                "{ATTR_SERVICE_PRINCIPAL_KEY_KID} must not be empty"
            )));
        }
        let pem = private_key_pem.trim();
        // Errors from the PEM parsers are dropped: they could quote the key.
        let key = RsaPrivateKey::from_pkcs8_pem(pem)
            .or_else(|_| RsaPrivateKey::from_pkcs1_pem(pem))
            .map_err(|_| {
                CredentialError(format!(
                    "{ATTR_PRIVATE_KEY} is not a PEM-encoded RSA private key \
                     (PKCS#8 or PKCS#1)"
                ))
            })?;
        Ok(Self {
            service_principal_id,
            kid,
            signing_key: SigningKey::<Sha256>::new(key),
        })
    }

    /// Read the key from provider block attributes.
    ///
    /// Returns `Ok(None)` when no credential attribute is set, and an error
    /// when only some are set or a value is not a string.
    pub fn from_attributes(
        attrs: &BTreeMap<String, Value>,
    ) -> Result<Option<Self>, CredentialError> {
        let mut values = Vec::with_capacity(CREDENTIAL_ATTRIBUTES.len());
        for name in CREDENTIAL_ATTRIBUTES {
            match attrs.get(name) {
                None => values.push(None),
                Some(Value::String(value)) => values.push(Some(value.as_str())),
                Some(_) => return Err(CredentialError(format!("{name} must be a string"))),
            }
        }
        match values.as_slice() {
            [None, None, None] => Ok(None),
            [Some(id), Some(kid), Some(pem)] => Self::new(*id, *kid, pem).map(Some),
            _ => {
                let missing: Vec<&str> = CREDENTIAL_ATTRIBUTES
                    .iter()
                    .zip(&values)
                    .filter(|(_, value)| value.is_none())
                    .map(|(name, _)| *name)
                    .collect();
                Err(CredentialError(format!(
                    "service principal credentials are incomplete; also set {}",
                    missing.join(", ")
                )))
            }
        }
    }

    /// The service principal ID.
    pub fn service_principal_id(&self) -> &str {
        &self.service_principal_id
    }

    /// Sign the RFC 7523 assertion for `audience` (the token endpoint) at
    /// `now`, given as seconds since the Unix epoch.
    pub fn assertion(&self, audience: &str, now: u64) -> String {
        let header = serde_json::json!({ "alg": "RS256", "typ": "JWT", "kid": self.kid });
        let claims = serde_json::json!({
            "iss": self.service_principal_id,
            "sub": self.service_principal_id,
            "aud": audience,
            "iat": now,
            "nbf": now.saturating_sub(ASSERTION_SKEW_SECS),
            "exp": now + ASSERTION_LIFETIME_SECS,
        });
        let signing_input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header.to_string()),
            URL_SAFE_NO_PAD.encode(claims.to_string())
        );
        let signature = self.signing_key.sign(signing_input.as_bytes());
        format!(
            "{signing_input}.{}",
            URL_SAFE_NO_PAD.encode(signature.to_bytes())
        )
    }
}

/// Build the unsigned token request that exchanges `assertion`.
pub fn token_request(endpoint: &str, assertion: &str) -> http::Request<Vec<u8>> {
    let body = format!(
        "grant_type={}&assertion={}",
        form_encode("urn:ietf:params:oauth:grant-type:jwt-bearer"),
        form_encode(assertion)
    );
    http::Request::post(endpoint)
        .header(
            http::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .header(http::header::ACCEPT, "application/json")
        .body(body.into_bytes())
        .expect("a token request with a valid endpoint")
}

/// An access token issued by the token endpoint.
#[derive(Clone, PartialEq, Eq)]
pub struct AccessToken {
    pub token: String,
    pub expires_in: Duration,
}

impl fmt::Debug for AccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessToken")
            .field("expires_in", &self.expires_in)
            .finish_non_exhaustive()
    }
}

#[derive(serde::Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    token_type: Option<String>,
    #[serde(default)]
    expires_in: Option<u64>,
}

/// Interpret the token endpoint's response.
pub fn parse_token_response(
    response: &http::Response<Vec<u8>>,
) -> Result<AccessToken, CredentialError> {
    let status = response.status();
    if !status.is_success() {
        // The body is the server's error description, never our secret.
        let body = String::from_utf8_lossy(response.body());
        return Err(CredentialError(format!(
            "the SAKURA Cloud token endpoint answered {status}: {}",
            body.chars().take(500).collect::<String>()
        )));
    }
    let parsed: TokenResponse = serde_json::from_slice(response.body())
        .map_err(|error| CredentialError(format!("unexpected token endpoint response: {error}")))?;
    if let Some(kind) = &parsed.token_type
        && !kind.eq_ignore_ascii_case("bearer")
    {
        return Err(CredentialError(format!(
            "the token endpoint issued a {kind} token; expected Bearer"
        )));
    }
    if parsed.access_token.is_empty() {
        return Err(CredentialError(
            "the token endpoint issued an empty token".into(),
        ));
    }
    Ok(AccessToken {
        token: parsed.access_token,
        // sacloud-sdk-go treats a missing lifetime as one hour.
        expires_in: Duration::from_secs(parsed.expires_in.unwrap_or(3600)),
    })
}

/// `application/x-www-form-urlencoded` encoding of one value.
fn form_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'*' => {
                out.push(byte as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A throwaway 2048-bit test key. It protects nothing.
    pub(crate) const TEST_KEY_PKCS8: &str = include_str!("../tests/fixtures/test-sp-key.pem");

    fn key() -> ServicePrincipalKey {
        ServicePrincipalKey::new("100000000001", "kid-1", TEST_KEY_PKCS8).unwrap()
    }

    #[test]
    fn assertion_has_sacloud_claims_and_verifies() {
        use rsa::pkcs1v15::VerifyingKey;
        use rsa::signature::Verifier;

        let jwt = key().assertion(DEFAULT_TOKEN_ENDPOINT, 1_700_000_000);
        let parts: Vec<&str> = jwt.split('.').collect();
        assert_eq!(parts.len(), 3);
        let header: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
        assert_eq!(header["alg"], "RS256");
        assert_eq!(header["kid"], "kid-1");
        let claims: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
        assert_eq!(claims["iss"], "100000000001");
        assert_eq!(claims["sub"], "100000000001");
        assert_eq!(claims["aud"], DEFAULT_TOKEN_ENDPOINT);
        assert_eq!(claims["iat"], 1_700_000_000u64);
        assert_eq!(claims["nbf"], 1_700_000_000u64 - 60);
        assert_eq!(claims["exp"], 1_700_000_000u64 + 600);

        let private = RsaPrivateKey::from_pkcs8_pem(TEST_KEY_PKCS8).unwrap();
        let verifying = VerifyingKey::<Sha256>::new(private.to_public_key());
        let signature = rsa::pkcs1v15::Signature::try_from(
            URL_SAFE_NO_PAD.decode(parts[2]).unwrap().as_slice(),
        )
        .unwrap();
        verifying
            .verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &signature)
            .unwrap();
    }

    #[test]
    fn pkcs1_keys_are_accepted() {
        use rsa::pkcs1::{EncodeRsaPrivateKey, LineEnding};
        let private = RsaPrivateKey::from_pkcs8_pem(TEST_KEY_PKCS8).unwrap();
        let pkcs1 = private.to_pkcs1_pem(LineEnding::LF).unwrap();
        ServicePrincipalKey::new("1", "k", &pkcs1).unwrap();
    }

    #[test]
    fn errors_and_debug_never_show_the_key() {
        let error = ServicePrincipalKey::new(
            "1",
            "k",
            "-----BEGIN PRIVATE KEY-----\nnot-a-key\n-----END PRIVATE KEY-----",
        )
        .unwrap_err();
        assert!(!error.0.contains("not-a-key"), "{error}");
        let debug = format!("{:?}", key());
        assert!(!debug.contains("BEGIN"), "{debug}");
        assert!(debug.contains("kid-1"));
    }

    #[test]
    fn attributes_must_be_all_or_nothing() {
        assert!(
            ServicePrincipalKey::from_attributes(&BTreeMap::new())
                .unwrap()
                .is_none()
        );
        let partial = BTreeMap::from([(
            ATTR_SERVICE_PRINCIPAL_ID.to_string(),
            Value::String("1".into()),
        )]);
        let error = ServicePrincipalKey::from_attributes(&partial).unwrap_err();
        assert!(error.0.contains(ATTR_SERVICE_PRINCIPAL_KEY_KID), "{error}");
        assert!(error.0.contains(ATTR_PRIVATE_KEY), "{error}");
        let full = BTreeMap::from([
            (
                ATTR_SERVICE_PRINCIPAL_ID.to_string(),
                Value::String("1".into()),
            ),
            (
                ATTR_SERVICE_PRINCIPAL_KEY_KID.to_string(),
                Value::String("k".into()),
            ),
            (
                ATTR_PRIVATE_KEY.to_string(),
                Value::String(TEST_KEY_PKCS8.into()),
            ),
        ]);
        assert!(
            ServicePrincipalKey::from_attributes(&full)
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn token_request_is_form_encoded() {
        let request = token_request(DEFAULT_TOKEN_ENDPOINT, "a.b+c/d");
        assert_eq!(request.method(), http::Method::POST);
        assert_eq!(
            std::str::from_utf8(request.body()).unwrap(),
            "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion=a.b%2Bc%2Fd"
        );
        assert!(!request.headers().contains_key(http::header::AUTHORIZATION));
    }

    #[test]
    fn token_responses_are_checked() {
        let ok = http::Response::new(
            br#"{"access_token":"t","token_type":"Bearer","expires_in":3600}"#.to_vec(),
        );
        let token = parse_token_response(&ok).unwrap();
        assert_eq!(token.token, "t");
        assert_eq!(token.expires_in, Duration::from_secs(3600));
        assert!(!format!("{token:?}").contains("\"t\""));
        let denied = http::Response::builder()
            .status(401)
            .body(br#"{"error":"invalid_grant"}"#.to_vec())
            .unwrap();
        assert!(parse_token_response(&denied).unwrap_err().0.contains("401"));
    }
}
