//! Error → HTTP response mapping.

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use shared_types::ApiError;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("validation: {0}")]
    Validation(String),
    #[error("not found")]
    NotFound,
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("forbidden")]
    Forbidden,
    #[error("unauthorized")]
    Unauthorized,
    #[error("internal: {0}")]
    Internal(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, kind, title, detail) = match &self {
            AppError::Validation(d) => (
                StatusCode::BAD_REQUEST,
                "https://usg-uem.example/errors/validation",
                "Validation failed",
                Some(d.clone()),
            ),
            AppError::NotFound => (
                StatusCode::NOT_FOUND,
                "https://usg-uem.example/errors/not-found",
                "Not found",
                None,
            ),
            AppError::Conflict(d) => (
                StatusCode::CONFLICT,
                "https://usg-uem.example/errors/conflict",
                "Conflict",
                Some(d.clone()),
            ),
            AppError::Forbidden => (
                StatusCode::FORBIDDEN,
                "https://usg-uem.example/errors/forbidden",
                "Forbidden",
                None,
            ),
            AppError::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "https://usg-uem.example/errors/unauthorized",
                "Unauthorized",
                None,
            ),
            AppError::Internal(d) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "https://usg-uem.example/errors/internal",
                "Internal error",
                Some(d.clone()),
            ),
        };

        // Don't leak internal detail upstream in prod.
        let mut body = ApiError::new(kind, title, status.as_u16());
        if let Some(d) = detail {
            body = body.with_detail(d);
        }
        body.trace_id = Some(Uuid::new_v4().to_string());

        (status, Json(body)).into_response()
    }
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        match uem_db::map_constraint_err(e) {
            uem_db::DbError::UniqueViolation(m) => AppError::Conflict(m),
            uem_db::DbError::ForeignKey(m) => AppError::Validation(m),
            uem_db::DbError::NotFound => AppError::NotFound,
            other => AppError::Internal(other.to_string()),
        }
    }
}

impl From<uem_app_service::AppServiceError> for AppError {
    fn from(e: uem_app_service::AppServiceError) -> Self {
        match e {
            uem_app_service::AppServiceError::NotFound => AppError::NotFound,
            uem_app_service::AppServiceError::Validation(m) => AppError::Validation(m),
            uem_app_service::AppServiceError::Conflict(m) => AppError::Conflict(m),
            uem_app_service::AppServiceError::Db(e) => AppError::from(e),
            uem_app_service::AppServiceError::Serde(e) => AppError::Internal(e.to_string()),
        }
    }
}

impl From<uem_device_service::DeviceServiceError> for AppError {
    fn from(e: uem_device_service::DeviceServiceError) -> Self {
        use uem_device_service::DeviceServiceError as E;
        match e {
            E::InvalidEnrollmentToken | E::TokenRevoked | E::TokenExpired | E::TokenExhausted => {
                AppError::Unauthorized
            }
            E::DeviceNotFound => AppError::NotFound,
            E::ClockSkew => AppError::Validation("clock skew exceeds tolerance".into()),
            E::Internal(m) => AppError::Internal(m),
            E::Db(e) => AppError::from(e),
        }
    }
}
