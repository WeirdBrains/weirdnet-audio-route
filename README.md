# weirdnet-audio-route

[![crates.io](https://img.shields.io/crates/v/weirdnet-audio-route.svg)](https://crates.io/crates/weirdnet-audio-route)
[![docs.rs](https://docs.rs/weirdnet-audio-route/badge.svg)](https://docs.rs/weirdnet-audio-route)

Audio routing model for Weirdnet: ports with stable ids, a graph of output-to-input connections, validation (cycles, formats), permission hooks, latency along paths and records for saving and syncing.

Part of [Weirdnet](https://net.weirdbrains.com) by [Weird Brains](https://weirdbrains.com). BSD-3-Clause.

## What it does

- **Ports** with stable ids (`node/name` by convention) that projects save: direction, kind (audio now, control reserved), format (channels, optional sample rate), the latency the port adds with its quality and how it was found, and a flag for device-output taps.
- **A graph** of connections from outputs to inputs, with gain and an on switch. Fan-out and fan-in are allowed. `connect` refuses unknown ports, wrong directions, kind or format mismatches, duplicates and cycles, then asks an optional `Gate` (permissions, the audio owner's consent) and keeps its reason.
- **Sinks**: a node such as a recorder whose inputs do not feed its outputs, so routing its mix back does not count as a loop.
- **Order and latency**: `order` gives a deterministic processing order; `latency_at` the latency reaching an input along the slowest enabled path, with executors able to record measured path delays.
- **Records**: `to_records` / `from_records` save and restore the graph (and sync it, as a host-authoritative list), validated on load.

No audio moves here: executors implement `Executor` (the engine in one process, weirdnet-audio-stream for remote edges).

```sh
cargo run --example patch
```
