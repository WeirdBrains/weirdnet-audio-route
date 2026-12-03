//! Ports and the nodes they belong to.
use serde::{Deserialize, Serialize};
use std::fmt;

macro_rules! id {
    ($(#[$m:meta])* $name:ident) => {
        $(#[$m])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub struct $name(String);

        impl $name {
            /// An id from text.
            pub fn new(s: &str) -> Self {
                $name(s.to_string())
            }
            /// The text.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl From<&str> for $name {
            fn from(s: &str) -> Self {
                $name::new(s)
            }
        }
    };
}

id!(
    /// A node: an app instance, a device, a file, or a controller channel.
    NodeId
);
id!(
    /// A port's id, stable across restarts and saved in projects.
    PortId
);

impl PortId {
    /// The conventional id of port `name` on `node`: `node/name`.
    pub fn of(node: &NodeId, name: &str) -> Self {
        PortId(format!("{}/{}", node.as_str(), name))
    }
}

/// Output or input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Direction {
    /// Produces audio.
    Out,
    /// Takes audio.
    In,
}

/// What a port carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PortKind {
    /// Audio.
    Audio,
    /// Control data (reserved for later).
    Control,
}

/// The audio format of a port.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PortFormat {
    /// The sample rate, if the port has a fixed one.
    pub sample_rate: Option<u32>,
    /// Channels.
    pub channels: u16,
}

impl PortFormat {
    /// Stereo at any sample rate.
    pub const STEREO: PortFormat = PortFormat { sample_rate: None, channels: 2 };
    /// Mono at any sample rate.
    pub const MONO: PortFormat = PortFormat { sample_rate: None, channels: 1 };

    /// Whether audio of this format can flow into `to` without conversion.
    pub fn fits(&self, to: &PortFormat) -> bool {
        self.channels == to.channels && (self.sample_rate.is_none() || to.sample_rate.is_none() || self.sample_rate == to.sample_rate)
    }
}

/// How a latency figure was obtained.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LatencyQuality {
    /// Nobody knows.
    #[default]
    Unknown,
    /// Reported by the owner (for example a device's stated buffer).
    Reported,
    /// Estimated (for example from a round trip).
    Estimated,
    /// Measured (for example a loopback test).
    Measured,
}

/// What a port adds to the path, with its quality and how it was found.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PortLatency {
    /// Frames of delay.
    pub frames: u32,
    /// How good the number is.
    pub quality: LatencyQuality,
    /// How it was obtained, for people.
    pub how: String,
}

/// One port.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortInfo {
    /// Stable id.
    pub id: PortId,
    /// The node it belongs to.
    pub node: NodeId,
    /// A name for people.
    pub name: String,
    /// Out or In.
    pub dir: Direction,
    /// Audio or control.
    pub kind: PortKind,
    /// The format.
    pub format: PortFormat,
    /// What it adds to the path.
    pub latency: PortLatency,
    /// A tap of what a device actually played (an output that mirrors a device output).
    pub tap: bool,
}

impl PortInfo {
    /// An audio port `name` on `node` with id `node/name` and unknown latency.
    pub fn audio(node: &str, name: &str, dir: Direction, format: PortFormat) -> Self {
        let node = NodeId::new(node);
        PortInfo {
            id: PortId::of(&node, name),
            node,
            name: name.to_string(),
            dir,
            kind: PortKind::Audio,
            format,
            latency: PortLatency::default(),
            tap: false,
        }
    }

    /// With a latency.
    pub fn with_latency(mut self, frames: u32, quality: LatencyQuality, how: &str) -> Self {
        self.latency = PortLatency { frames, quality, how: how.to_string() };
        self
    }

    /// Marked as a device-output tap.
    pub fn as_tap(mut self) -> Self {
        self.tap = true;
        self
    }
}
