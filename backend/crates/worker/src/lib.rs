//! Worker: runner antrean `jobs` (Postgres, `FOR UPDATE SKIP LOCKED`) dan handler housekeeping.

pub mod handlers;
pub mod queue;
pub mod runner;
pub mod service;

pub use domain::clock::{self, Clock, FixedClock, SystemClock};
pub use runner::{HandlerFn, RunReport, Runner};
