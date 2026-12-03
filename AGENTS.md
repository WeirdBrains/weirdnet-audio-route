# weirdnet-audio-route agents

The collective `AGENTS.md` in `WeirdBrains/agent-rules` is mandatory and wins on conflict.
- App-agnostic: no SongNotes (or other app) types or names.
- Pure model: no audio I/O and no network here. Executors (the engine locally, weirdnet-audio-stream remotely) live elsewhere and implement `Executor`.
- Public repo: the public-content rules apply (no host names, home paths or IPs; the owner is m3talsmith; clickable links).
- Build outside the source checkout, with `CARGO_TARGET_DIR` on a scratch disk; clean targets afterwards.
