//! The graph of ports and connections.
use crate::port::{Direction, NodeId, PortId, PortInfo, PortKind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

/// A connection's id.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ConnectionId(pub String);

impl fmt::Display for ConnectionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An output connected to an input.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Connection {
    /// Id.
    pub id: ConnectionId,
    /// An Out port.
    pub from: PortId,
    /// An In port.
    pub to: PortId,
    /// Gain applied on this connection, decibels.
    pub gain_db: f32,
    /// Off connections stay in the graph but carry nothing.
    pub enabled: bool,
    /// The path delay an executor measured, frames (read-only for users).
    pub measured_delay: Option<u32>,
}

/// Options for a new connection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConnectOptions {
    /// Gain, decibels.
    pub gain_db: f32,
    /// On or off.
    pub enabled: bool,
}

impl Default for ConnectOptions {
    fn default() -> Self {
        ConnectOptions { gain_db: 0.0, enabled: true }
    }
}

/// Why a change was refused.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RouteError {
    /// No port with this id.
    #[error("unknown port {0}")]
    UnknownPort(PortId),
    /// A port with this id exists already.
    #[error("port {0} exists")]
    DuplicatePort(PortId),
    /// From must be an Out port and to an In port.
    #[error("a connection goes from an output to an input")]
    WrongDirection,
    /// Audio and control do not connect.
    #[error("port kinds differ")]
    KindMismatch,
    /// Channels or sample rates differ.
    #[error("formats differ")]
    FormatMismatch,
    /// The connection would feed a node back into itself.
    #[error("the connection would make a cycle")]
    Cycle,
    /// The same two ports are connected already.
    #[error("already connected")]
    Duplicate,
    /// No connection with this id.
    #[error("unknown connection {0}")]
    UnknownConnection(ConnectionId),
    /// The gate refused, with its reason.
    #[error("denied: {0}")]
    Denied(String),
}

/// Asked before a connection is made, for example to check permissions and consent.
pub trait Gate {
    /// `Err(reason)` refuses the connection.
    fn check(&self, from: &PortInfo, to: &PortInfo) -> Result<(), String>;
}

impl<F: Fn(&PortInfo, &PortInfo) -> Result<(), String>> Gate for F {
    fn check(&self, from: &PortInfo, to: &PortInfo) -> Result<(), String> {
        self(from, to)
    }
}

/// Something that turns a graph into audio movement.
pub trait Executor {
    /// Make the running system match `graph`.
    fn apply(&mut self, graph: &Graph) -> Result<(), RouteError>;
}

/// One saved item of a graph.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Record {
    /// A port.
    Port(PortInfo),
    /// A connection.
    Connection(Connection),
    /// A node whose inputs do not feed its outputs (for example a recorder).
    Sink(NodeId),
}

/// Ports and connections.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    ports: BTreeMap<PortId, PortInfo>,
    connections: BTreeMap<ConnectionId, Connection>,
    sinks: BTreeSet<NodeId>,
    next: u64,
}

impl Graph {
    /// An empty graph.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a port.
    pub fn add_port(&mut self, port: PortInfo) -> Result<(), RouteError> {
        if self.ports.contains_key(&port.id) {
            return Err(RouteError::DuplicatePort(port.id));
        }
        self.ports.insert(port.id.clone(), port);
        Ok(())
    }

    /// Change a port's details (name, format, latency); its connections stay if still valid.
    pub fn update_port(&mut self, port: PortInfo) -> Result<(), RouteError> {
        let old = self.ports.get(&port.id).ok_or_else(|| RouteError::UnknownPort(port.id.clone()))?.clone();
        self.ports.insert(port.id.clone(), port);
        if let Err(e) = self.validate() {
            self.ports.insert(old.id.clone(), old);
            return Err(e);
        }
        Ok(())
    }

    /// Remove a port and its connections; returns the removed connections' ids.
    pub fn remove_port(&mut self, id: &PortId) -> Result<Vec<ConnectionId>, RouteError> {
        self.ports.remove(id).ok_or_else(|| RouteError::UnknownPort(id.clone()))?;
        let gone: Vec<ConnectionId> = self.connections.values().filter(|c| &c.from == id || &c.to == id).map(|c| c.id.clone()).collect();
        for c in &gone {
            self.connections.remove(c);
        }
        Ok(gone)
    }

    /// Mark `node` as a sink: its inputs do not feed its outputs, so they cannot close a cycle.
    pub fn set_sink(&mut self, node: &NodeId, sink: bool) {
        if sink {
            self.sinks.insert(node.clone());
        } else {
            self.sinks.remove(node);
        }
    }

    /// A port.
    pub fn port(&self, id: &PortId) -> Option<&PortInfo> {
        self.ports.get(id)
    }

    /// All ports, by id.
    pub fn ports(&self) -> impl Iterator<Item = &PortInfo> {
        self.ports.values()
    }

    /// A connection.
    pub fn connection(&self, id: &ConnectionId) -> Option<&Connection> {
        self.connections.get(id)
    }

    /// All connections, by id.
    pub fn connections(&self) -> impl Iterator<Item = &Connection> {
        self.connections.values()
    }

    /// The connections into an input, in id order (the order an executor sums them in).
    pub fn inputs_of(&self, to: &PortId) -> Vec<&Connection> {
        self.connections.values().filter(|c| &c.to == to).collect()
    }

    /// The connections out of an output, in id order.
    pub fn outputs_of(&self, from: &PortId) -> Vec<&Connection> {
        self.connections.values().filter(|c| &c.from == from).collect()
    }

    /// Connect an output to an input.
    pub fn connect(&mut self, from: &PortId, to: &PortId, opts: ConnectOptions) -> Result<ConnectionId, RouteError> {
        self.connect_gated(from, to, opts, &|_: &PortInfo, _: &PortInfo| Ok(()))
    }

    /// [`Graph::connect`], asking `gate` last (after every structural check).
    pub fn connect_gated(&mut self, from: &PortId, to: &PortId, opts: ConnectOptions, gate: &dyn Gate) -> Result<ConnectionId, RouteError> {
        let (f, t) = self.check_edge(from, to)?;
        if self.connections.values().any(|c| &c.from == from && &c.to == to) {
            return Err(RouteError::Duplicate);
        }
        if self.would_cycle(&f.node, &t.node) {
            return Err(RouteError::Cycle);
        }
        gate.check(f, t).map_err(RouteError::Denied)?;
        self.next += 1;
        let id = ConnectionId(format!("c{}", self.next));
        self.connections.insert(
            id.clone(),
            Connection { id: id.clone(), from: from.clone(), to: to.clone(), gain_db: opts.gain_db, enabled: opts.enabled, measured_delay: None },
        );
        Ok(id)
    }

    /// Remove a connection.
    pub fn disconnect(&mut self, id: &ConnectionId) -> Result<Connection, RouteError> {
        self.connections.remove(id).ok_or_else(|| RouteError::UnknownConnection(id.clone()))
    }

    /// Change a connection's gain or switch it on or off.
    pub fn set_connection(&mut self, id: &ConnectionId, gain_db: f32, enabled: bool) -> Result<(), RouteError> {
        let c = self.connections.get_mut(id).ok_or_else(|| RouteError::UnknownConnection(id.clone()))?;
        c.gain_db = gain_db;
        c.enabled = enabled;
        Ok(())
    }

    /// Record the path delay an executor measured on a connection.
    pub fn set_measured_delay(&mut self, id: &ConnectionId, frames: Option<u32>) -> Result<(), RouteError> {
        let c = self.connections.get_mut(id).ok_or_else(|| RouteError::UnknownConnection(id.clone()))?;
        c.measured_delay = frames;
        Ok(())
    }

    fn check_edge(&self, from: &PortId, to: &PortId) -> Result<(&PortInfo, &PortInfo), RouteError> {
        let f = self.ports.get(from).ok_or_else(|| RouteError::UnknownPort(from.clone()))?;
        let t = self.ports.get(to).ok_or_else(|| RouteError::UnknownPort(to.clone()))?;
        if f.dir != Direction::Out || t.dir != Direction::In {
            return Err(RouteError::WrongDirection);
        }
        if f.kind != t.kind {
            return Err(RouteError::KindMismatch);
        }
        if f.kind == PortKind::Audio && !f.format.fits(&t.format) {
            return Err(RouteError::FormatMismatch);
        }
        Ok((f, t))
    }

    /// Node-level edges: a connection takes audio from one node to another, and a node that is
    /// not a sink passes its inputs to its outputs.
    fn node_edges(&self) -> BTreeMap<&NodeId, BTreeSet<&NodeId>> {
        let mut m: BTreeMap<&NodeId, BTreeSet<&NodeId>> = BTreeMap::new();
        for c in self.connections.values() {
            if let (Some(f), Some(t)) = (self.ports.get(&c.from), self.ports.get(&c.to)) {
                m.entry(&f.node).or_default().insert(&t.node);
            }
        }
        m
    }

    fn reaches(&self, edges: &BTreeMap<&NodeId, BTreeSet<&NodeId>>, start: &NodeId, goal: &NodeId) -> bool {
        let mut seen = BTreeSet::new();
        let mut q = VecDeque::from([start]);
        while let Some(n) = q.pop_front() {
            if n == goal {
                return true;
            }
            if !seen.insert(n) || self.sinks.contains(n) {
                continue;
            }
            if let Some(next) = edges.get(n) {
                q.extend(next.iter().copied());
            }
        }
        false
    }

    fn would_cycle(&self, from: &NodeId, to: &NodeId) -> bool {
        // a sink's inputs never reach its outputs, so no loop can pass through one
        if self.sinks.contains(to) || self.sinks.contains(from) {
            return false;
        }
        from == to || self.reaches(&self.node_edges(), to, from)
    }

    /// Check the whole graph: ports exist, directions, kinds and formats fit, no duplicates and
    /// no cycles.
    pub fn validate(&self) -> Result<(), RouteError> {
        let mut pairs = BTreeSet::new();
        for c in self.connections.values() {
            self.check_edge(&c.from, &c.to)?;
            if !pairs.insert((&c.from, &c.to)) {
                return Err(RouteError::Duplicate);
            }
        }
        self.order().map(|_| ())
    }

    /// The nodes in processing order: every node after the nodes that feed it, ties broken by
    /// id so the order is the same on every machine. Connections into a sink do not hold the
    /// sink back (an executor reads a sink's inputs once the block is done). `Err(Cycle)` if
    /// there is no such order.
    pub fn order(&self) -> Result<Vec<NodeId>, RouteError> {
        let nodes: BTreeSet<&NodeId> = self.ports.values().map(|p| &p.node).collect();
        let edges = self.node_edges();
        let counts = |t: &NodeId| !self.sinks.contains(t);
        let mut indeg: BTreeMap<&NodeId, usize> = nodes.iter().map(|n| (*n, 0)).collect();
        for tos in edges.values() {
            for t in tos.iter().filter(|t| counts(t)) {
                *indeg.entry(t).or_default() += 1;
            }
        }
        let mut ready: BTreeSet<&NodeId> = indeg.iter().filter(|(_, d)| **d == 0).map(|(n, _)| *n).collect();
        let mut out = Vec::new();
        while let Some(n) = ready.pop_first() {
            out.push(n.clone());
            for t in edges.get(n).into_iter().flatten().filter(|t| counts(t)) {
                let d = indeg.get_mut(t).expect("every node counted");
                *d -= 1;
                if *d == 0 {
                    ready.insert(t);
                }
            }
        }
        if out.len() == nodes.len() { Ok(out) } else { Err(RouteError::Cycle) }
    }

    /// The latency that reaches input `to`: the largest over its enabled connections of the
    /// source port's latency plus the connection's measured delay, with that source port's
    /// quality. `None` with no enabled connection.
    pub fn latency_at(&self, to: &PortId) -> Option<(u32, crate::port::LatencyQuality)> {
        self.inputs_of(to)
            .into_iter()
            .filter(|c| c.enabled)
            .filter_map(|c| {
                let f = self.ports.get(&c.from)?;
                Some((f.latency.frames + c.measured_delay.unwrap_or(0), f.latency.quality))
            })
            .max_by_key(|(frames, _)| *frames)
    }

    /// The graph as records, in a fixed order: ports, sinks, then connections.
    pub fn to_records(&self) -> Vec<Record> {
        let mut v: Vec<Record> = self.ports.values().cloned().map(Record::Port).collect();
        v.extend(self.sinks.iter().cloned().map(Record::Sink));
        v.extend(self.connections.values().cloned().map(Record::Connection));
        v
    }

    /// A graph from records, checked with [`Graph::validate`].
    pub fn from_records(records: impl IntoIterator<Item = Record>) -> Result<Graph, RouteError> {
        let mut g = Graph::new();
        for r in records {
            match r {
                Record::Port(p) => g.add_port(p)?,
                Record::Sink(n) => g.set_sink(&n, true),
                Record::Connection(c) => {
                    if let Some(n) = c.id.0.strip_prefix('c').and_then(|n| n.parse::<u64>().ok()) {
                        g.next = g.next.max(n);
                    }
                    if g.connections.insert(c.id.clone(), c).is_some() {
                        return Err(RouteError::Duplicate);
                    }
                }
            }
        }
        g.validate()?;
        Ok(g)
    }
}
