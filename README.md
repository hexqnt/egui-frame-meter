# egui-frame-meter

[English](./README.md) · [Русский](./README.ru.md)

[![crates.io](https://img.shields.io/crates/v/egui-frame-meter.svg)](https://crates.io/crates/egui-frame-meter)
[![docs.rs](https://docs.rs/egui-frame-meter/badge.svg)](https://docs.rs/egui-frame-meter)
[![CI](https://github.com/hexqnt/egui-frame-meter/actions/workflows/ci.yml/badge.svg)](https://github.com/hexqnt/egui-frame-meter/actions/workflows/ci.yml)

[![poster](https://raw.githubusercontent.com/hexqnt/egui-frame-meter/main/poster/poster.png)]

A compact frame-time graph for egui 0.37 with a live millisecond readout and an automatically scaled history of the last 240 frames by default. Samples are stored in a fixed buffer without heap allocations.

- Configurable history capacity, graph size, colors and minimum scale.
- Frame budget line with highlighted overruns.
- Hover statistics: mean, maximum, p95, p99 and percentage within budget.
- Pause, resume and clear without recreating the history.

Uses the latest stable Rust toolchain. The application supplies egui fonts; this crate does not enable egui's default features.

## Usage

```toml
[dependencies]
egui = "0.37"
egui-frame-meter = "0.1"
```

The history is stored in application state:

```rust
use egui_frame_meter::{FrameHistory, FrameMeter};

let mut history: FrameHistory = FrameHistory::default();
```

A different fixed capacity can be selected with `FrameHistory::<600>::default()`. The capacity must be greater than zero and cannot change at runtime; storage remains allocation-free. `FrameMeter::new(&history)` infers the capacity.

The history is updated and displayed each UI frame:

```rust
history.update(ui.ctx());
ui.add(FrameMeter::new(&history));
ui.ctx().request_repaint();
```

`update` records `egui::InputState::unstable_dt`, including VSync and input waits, and skips the initial frame and duplicate layout passes. Continuous monitoring requires repaint requests. Custom timings can be added through `history.push(duration)` with `std::time::Duration`; combining both sources adds samples from each to the history.

## Frame budget and appearance

```rust
use std::time::Duration;
use egui_frame_meter::FrameBudget;

let budget = FrameBudget::new(Duration::from_secs_f64(1.0 / 60.0)).unwrap();
ui.add(
    FrameMeter::new(&history)
        .frame_budget(budget)
        .size(egui::vec2(260.0, 96.0))
        .stroke(egui::Stroke::new(1.5, egui::Color32::LIGHT_BLUE))
        .background_color(egui::Color32::from_black_alpha(180))
        .exceeded_color(egui::Color32::LIGHT_RED)
        .minimum_scale(Duration::from_millis(34)),
);
```

`FrameBudget::new` rejects a zero duration. Samples equal to the budget count as within budget. The graph uses at least the configured minimum scale and the budget, expands to fit peaks, and leaves 10% headroom. `minimum_scale(Duration::ZERO)` allows scaling to any positive sample. The default widget size is 196 × 80 points; available UI space limits the requested size.

## Recording and statistics

```rust
history.set_paused(true);
history.set_paused(false);
history.clear();

if let Some(stats) = history.statistics() {
    let mean_ms = stats.mean_ms;
    let p99_ms = stats.p99_ms;
}
let within_budget = history.within_budget_ratio(budget);
```

Pausing preserves existing samples and stops both `update` and `push`. The first `update` after resuming is skipped to exclude the pause interval. `clear` resets samples and frame tracking while preserving the pause state.

Statistics describe the current history window and return `None` when it is empty. Percentiles use the nearest-rank method. Computing statistics sorts a stack copy in O(n log n), so request them when needed; the widget does this only for its hover tooltip. Large capacities increase stack usage. `within_budget_ratio` returns a fraction from 0 to 1. `samples()` iterates from oldest to newest, and `latest()` returns the newest sample; both expose milliseconds.

## Development

```sh
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

## Publishing

Add a crates.io API token with permission to publish `egui-frame-meter` as the repository Actions secret `CARGO_REGISTRY_TOKEN`. Update the version in `Cargo.toml` and `Cargo.lock`, commit the changes, then push a matching tag:

```sh
git tag v0.1.0
git push origin v0.1.0
```

The `Publish to crates.io` workflow checks that the tag matches the package version, runs formatting, Clippy, tests and a publication dry run, then publishes the crate. Use a new version and matching tag for each release.

Licensed under MIT OR Apache-2.0.
