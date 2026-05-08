//! Shared wire types used across the management plane and the agent.
//!
//! Anything that crosses a process boundary (HTTP body, queue message,
//! signed bundle) lives here so the API server, workers, and agent agree
//! on schema. Domain rows that never leave the backend stay in `db`.

pub mod api;
pub mod checkin;
pub mod enrollment;
pub mod errors;
pub mod policy;
pub mod remote_action;
pub mod status;

pub use errors::ApiError;
