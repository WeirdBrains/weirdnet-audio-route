//! The audio routing model for Weirdnet: ports, a graph of connections, validation and records.
//!
//! * A [`PortInfo`] is an output or input of a node (an app instance, a device, a file or a
//!   controller channel), with a stable [`PortId`] that projects save.
//! * A [`Graph`] holds ports and [`Connection`]s from an output to an input. Fan-out and fan-in
//!   are allowed; [`Graph::connect`] refuses unknown ports, wrong directions, format or kind
//!   mismatches, cycles, duplicates, and anything a [`Gate`] denies (for example the audio
//!   owner's consent).
//! * [`Graph::order`] gives a deterministic processing order, [`Graph::latency_at`] the latency
//!   that reaches an input, and [`Graph::to_records`] / [`Graph::from_records`] a form to save
//!   and sync.
//! * Executors turn a graph into audio movement ([`Executor`]): the engine wires buses in one
//!   process, weirdnet-audio-stream carries remote edges. None of that lives here.
#![forbid(unsafe_code)]

mod graph;
mod port;

pub use graph::{ConnectOptions, Connection, ConnectionId, Executor, Gate, Graph, Record, RouteError};
pub use port::{Direction, LatencyQuality, NodeId, PortFormat, PortId, PortInfo, PortKind, PortLatency};
