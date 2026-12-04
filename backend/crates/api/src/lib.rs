//! Crate `api`: server HTTP Axum (FRD §8.1).

pub mod app;
pub mod config;
pub mod error;
pub mod extract;
pub mod idempotency;
pub mod middleware;
pub mod openapi;
pub mod redact;
pub mod route_guard;
pub mod routes;
pub mod state;
