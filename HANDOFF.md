# Handoff

Running log for [weirdnet-audio-route](https://github.com/WeirdBrains/weirdnet-audio-route), newest first. Shared rules: the collective `AGENTS.md` and this repo's [AGENTS.md](AGENTS.md).

## 2026-12-02 - Released 0.1.0

Tag v0.1.0, release commit f549dfc, published on crates.io after green CI on the first commit.

## 2026-12-02 - First version

**What changed:** the whole crate: `PortInfo` and ids, `Graph` (connect with structural checks and a gate, disconnect, update and remove ports, sinks, `validate`, `order`, `latency_at`, measured delays), `Record` and `from_records`, the `Executor` trait.

**Checks:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (13 tests: stable ids, fan-out and fan-in, each refusal, sample-rate rules, cycles and sinks, deterministic order, gates asked last, port removal and updates, path latency, record round trips and bad records, an executor), `cargo run --example patch`.

**Not tested:** any executor that moves audio (none exists yet).

**What's left:** the local executor on engine buses and the fan-in mixer (S1, in weirdnet-audio-engine), the remote executor on weirdnet-audio-stream (S2), control ports.

**Next:** the drum machine's port model (P6d and P6e) and the monitor (S1b) use these ports and records.
