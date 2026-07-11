//! Bearer-token auth middleware.

use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};

/// Cloneable state for the auth middleware.
///
/// `api_key = None` → all requests pass. `Some(key)` → requests must include
/// `Authorization: Bearer <key>`.
#[derive(Clone)]
pub struct AuthState {
    pub api_key: Option<String>,
}

pub async fn require_auth(
    State(auth): State<AuthState>,
    headers: HeaderMap,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let Some(expected) = auth.api_key.as_deref() else {
        return next.run(request).await;
    };

    let provided = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(str::trim);

    if provided == Some(expected) {
        next.run(request).await
    } else {
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "error": {
                    "message": "Invalid or missing bearer token",
                    "type": "authentication_error"
                }
            })),
        )
            .into_response()
    }
}
