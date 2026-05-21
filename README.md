# forkd-exploration-20260521

This repo is a learning experiment by Steven Li based on [deeplethe/forkd](https://github.com/deeplethe/forkd).

It is not affiliated with the original project. It records one day's experiment with the codebase.

## What's different from upstream

- Added a `--tsc-randomize` flag to `forkd-controller serve` (1 line in `main.rs`, plus the clap field).
- Created a new module `crates/forkd-controller/src/tsc_randomizer.rs` (~160 lines) with a background task that walks the snapshot root every 5 seconds, finds `vmstate` files, and rewrites their `tsc_offset` JSON field to a random value.
- Added 4 unit tests in the new module.

2 files changed, ~180 LOC added.

## Status

This repo is not maintained. Issues filed here will not be addressed. If you want the maintained version of the project, use [the upstream repo](https://github.com/deeplethe/forkd).

If something here is useful, port it upstream yourself or open an issue on the upstream repo with a link to this work.

The original project workflow files are stored in `UPSTREAM_WORKFLOWS_DISABLED/` for reference. They are not active in this snapshot.

## License

The original LICENSE file is preserved verbatim in this repository.

## Upstream attribution

Original project: deeplethe/forkd
Upstream commit at fork time: 2ce6ce4f73d3714c25f1621647fe90f570c6841e
