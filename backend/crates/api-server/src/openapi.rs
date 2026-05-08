//! OpenAPI document.
//!
//! For the MVP we expose the wire-type schemas through utoipa. Full
//! per-handler `#[utoipa::path(...)]` annotations are intentionally not
//! added on every route yet — the schemas alone are enough for the agent
//! and the React client to be generated against, and per-path docs land
//! incrementally as endpoints stabilize.

use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "USG-UEM API",
        version = env!("CARGO_PKG_VERSION"),
        description = "Sovereign Unified Endpoint Management API. \
                       Admin (OIDC), Device (mTLS), and Public surfaces."
    ),
    components(schemas(
        // Errors
        shared_types::errors::ApiError,
        shared_types::errors::FieldError,

        // Enrollment
        shared_types::enrollment::EnrollRequest,
        shared_types::enrollment::EnrollResponse,
        shared_types::enrollment::PlatformInfo,
        shared_types::enrollment::HardwareInfo,

        // Check-in
        shared_types::checkin::CheckInRequest,
        shared_types::checkin::LastKnownState,
        shared_types::checkin::CheckInResponse,
        shared_types::checkin::PolicyHandle,
        shared_types::checkin::AppAssignment,
        shared_types::checkin::AppIntent,
        shared_types::checkin::PackageHandle,
        shared_types::checkin::InstallSpec,
        shared_types::checkin::InstallContext,
        shared_types::checkin::RestartBehavior,
        shared_types::checkin::DetectionRule,
        shared_types::checkin::RequirementRule,
        shared_types::checkin::ReturnCodeMapping,
        shared_types::checkin::ReturnCodeResult,
        shared_types::checkin::UpdateAssignment,
        shared_types::checkin::RemoteActionItem,
        shared_types::checkin::CdnEndpoint,

        // Status
        shared_types::status::StatusReport,
        shared_types::status::DeploymentStatusItem,
        shared_types::status::DeploymentState,
        shared_types::status::UpdateStatusItem,
        shared_types::status::InventorySnapshot,
        shared_types::status::ComplianceSnapshot,

        // Policy
        shared_types::policy::PolicyBundle,
        shared_types::policy::PolicyKind,

        // Remote action
        shared_types::remote_action::RemoteActionKind,
        shared_types::remote_action::RemoteActionState,
        shared_types::remote_action::RemoteActionResult,

        // Admin DTOs
        shared_types::api::DeviceSummary,
        shared_types::api::CreateApplicationRequest,
        shared_types::api::ApplicationDto,
        shared_types::api::CreateApplicationVersionRequest,
        shared_types::api::ApplicationVersionDto,
        shared_types::api::PackageMetadataRequest,
        shared_types::api::PackageMetadataDto,
        shared_types::api::CreateAssignmentRequest,
        shared_types::api::AssignmentDto,
        shared_types::api::AuditEventDto,
    )),
    tags(
        (name = "admin",  description = "Admin portal API"),
        (name = "device", description = "Endpoint agent API"),
        (name = "public", description = "Health, version, OpenAPI")
    )
)]
pub struct ApiDoc;
