//! REVERSA core.
//!
//! The crate has one job per module:
//!
//! * `hash`      - streaming SHA-256 used for content identity.
//! * `json`      - small JSON writer helpers (no parser dependency).
//! * `time`      - millisecond timestamps and ISO-8601 rendering.
//! * `model`     - the persisted domain types.
//! * `store`     - content-addressed object storage.
//! * `meta`      - append-only event log and rebuilt index.
//! * `scan`      - filesystem snapshotting.
//! * `watch`     - polling monitor that turns snapshots into events.
//! * `graph`     - causal edges between events and resources.
//! * `plan`      - recovery plan construction and persistence.
//! * `recovery`  - safe execution of approved plans.
//! * `integrity` - verification of stored objects.
//! * `config`    - local settings.
//! * `lock`      - one writer per home directory.
//! * `gc`        - conservative object cleanup.

pub mod config;
pub mod error;
pub mod gc;
pub mod graph;
pub mod hash;
pub mod integrity;
pub mod json;
pub mod lock;
pub mod meta;
pub mod model;
pub mod plan;
pub mod recovery;
pub mod scan;
pub mod store;
pub mod time;
pub mod watch;

pub use error::{Error, Result};
pub use model::{Event, EventKind, Reversibility};
