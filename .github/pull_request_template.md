## What it changes

<!-- One change per pull request. Link the issue it settles: "Fixes #12". -->

## How it was checked

- [ ] `cargo fmt --all` and `cargo test --workspace`
- [ ] Pages touched checked in `target/screens` (`cargo run -p shimmer-ui --example screens`)
- [ ] Hardware: no new write path, or it passed the test ladder in `docs/testing.md`
- [ ] Protocol data only from captures of the vendor app or a documented open implementation, as facts in `data/protocols/`; no code from GPL, unlicensed or noncommercial projects
