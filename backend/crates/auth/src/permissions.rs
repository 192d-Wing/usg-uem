//! Permission codes used in `role_permissions.code`.

pub const DEVICES_READ: &str = "devices:read";
pub const DEVICES_WRITE: &str = "devices:write";
pub const APPLICATIONS_READ: &str = "applications:read";
pub const APPLICATIONS_WRITE: &str = "applications:write";
pub const APPLICATIONS_ASSIGN: &str = "applications:assign";
pub const POLICIES_READ: &str = "policies:read";
pub const POLICIES_WRITE: &str = "policies:write";
pub const POLICIES_ASSIGN: &str = "policies:assign";
pub const UPDATES_READ: &str = "updates:read";
pub const UPDATES_WRITE: &str = "updates:write";
pub const AUDIT_READ: &str = "audit:read";
pub const ADMIN_SECRETS: &str = "admin:secrets";
pub const ENROLLMENT_WRITE: &str = "enrollment:write";

/// Returns Ok(()) when the principal carries `code`, otherwise an axum 403.
pub fn require(principal: &crate::AdminPrincipal, code: &str) -> Result<(), axum::http::StatusCode> {
    if principal.has_permission(code) {
        Ok(())
    } else {
        Err(axum::http::StatusCode::FORBIDDEN)
    }
}
