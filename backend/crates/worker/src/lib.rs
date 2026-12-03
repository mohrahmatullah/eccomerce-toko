//! Worker: runner antrean `jobs` (Postgres, `FOR UPDATE SKIP LOCKED`) dan handler housekeeping.

pub mod clock;
pub mod handlers;
pub mod queue;
pub mod runner;
pub mod service;

pub use clock::{Clock, FixedClock, SystemClock};
pub use runner::{HandlerFn, RunReport, Runner};
