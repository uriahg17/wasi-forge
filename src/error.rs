//! Error types and HTTP error envelope formatting.

use std::collections::BTreeMap;

use http::StatusCode;
use serde::Serialize;

/// Field-level validation errors returned with `422 Unprocessable Entity`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ValidationErrors {
    /// Map of field name to human-readable validation messages.
    pub fields: BTreeMap<String, Vec<String>>,
}

impl ValidationErrors {
    /// Creates an empty validation error set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a validation message for a specific field.
    pub fn add(&mut self, field: impl Into<String>, message: impl Into<String>) {
        self.fields
            .entry(field.into())
            .or_default()
            .push(message.into());
    }

    /// Returns `true` if no validation errors have been recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }
}

/// Core framework error type with explicit HTTP status mapping and safe public messages.
#[derive(Debug, thiserror::Error)]
pub enum ForgeError {
    /// Client sent a malformed or invalid request (`400`).
    #[error("bad request: {0}")]
    BadRequest(String),

    /// Caller is not authenticated (`401`).
    #[error("unauthorized: {0}")]
    Unauthorized(String),

    /// Caller is authenticated but lacks permission (`403`).
    #[error("forbidden: {0}")]
    Forbidden(String),

    /// Requested resource does not exist (`404`).
    #[error("not found: {0}")]
    NotFound(String),

    /// State conflict such as duplicate unique key (`409`).
    #[error("conflict: {0}")]
    Conflict(String),

    /// Request body exceeded configured maximum size (`413`).
    #[error("payload too large: max {max_bytes} bytes")]
    PayloadTooLarge {
        /// Configured maximum body size in bytes.
        max_bytes: usize,
    },

    /// Request failed domain validation (`422`).
    #[error("validation failed")]
    Validation(ValidationErrors),

    /// Caller exceeded a rate limit (`429`).
    #[error("too many requests (retry after {retry_after_secs}s)")]
    TooManyRequests {
        /// Suggested seconds to wait before retrying.
        retry_after_secs: u64,
    },

    /// Internal database, storage, or runtime error (`500`, redacted in public responses).
    #[error("internal error: {0}")]
    Internal(String),
}

impl ForgeError {
    /// Maps this error to its HTTP status code.
    #[must_use]
    pub const fn status_code(&self) -> StatusCode {
        match self {
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            Self::Forbidden(_) => StatusCode::FORBIDDEN,
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::PayloadTooLarge { .. } => StatusCode::PAYLOAD_TOO_LARGE,
            Self::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::TooManyRequests { .. } => StatusCode::TOO_MANY_REQUESTS,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// Stable machine-readable error code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::BadRequest(_) => "bad_request",
            Self::Unauthorized(_) => "unauthorized",
            Self::Forbidden(_) => "forbidden",
            Self::NotFound(_) => "not_found",
            Self::Conflict(_) => "conflict",
            Self::PayloadTooLarge { .. } => "payload_too_large",
            Self::Validation(_) => "validation_error",
            Self::TooManyRequests { .. } => "too_many_requests",
            Self::Internal(_) => "internal_error",
        }
    }

    /// Safe public message (redacts internal details for `500` errors).
    #[must_use]
    pub fn public_message(&self) -> String {
        match self {
            Self::Internal(_) => "Internal server error".to_owned(),
            other => other.to_string(),
        }
    }

    /// Serializes the error into a JSON response body.
    #[must_use]
    pub fn to_json_body(&self) -> String {
        #[derive(Serialize)]
        struct Envelope<'a> {
            error: &'a str,
            message: String,
            #[serde(skip_serializing_if = "Option::is_none")]
            fields: Option<&'a BTreeMap<String, Vec<String>>>,
        }

        let fields = match self {
            Self::Validation(v) => Some(&v.fields),
            _ => None,
        };
        let env = Envelope {
            error: self.code(),
            message: self.public_message(),
            fields,
        };
        serde_json::to_string(&env).unwrap_or_else(|_| {
            r#"{"error":"internal_error","message":"Internal server error"}"#.to_owned()
        })
    }
}

/// Convenience result alias for framework operations.
pub type Result<T> = std::result::Result<T, ForgeError>;
