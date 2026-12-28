# AirControl: notes for Claude Code

Read README.md for what the app does and PLAN.md for what is next.

## Map

| Crate | Job |
|---|---|
| `core` | Pose features, gesture recogniser, pointer engine, snapping, synthetic hand. No OS code |
| `vision` | Palm detector and landmarks on ONNX Runtime |
| `keyboard` | Layouts, swipe decoder, text state |
| `session` | Routes gestures to desktop, keyboard or status bar. Returns `Act`s |
| `ui` | Draws overlays into images. No OS code |
| `platform` | Windows: camera, input, UI Automation, overlay windows, tray. All `unsafe` lives here |
| `app` | Threads, settings, self-test |

Threads: camera -> newest-frame slot -> vision -> `Session::on_frame`; control calls `Session::tick` about 120 times a second and sends input; one thread scans for buttons; the main thread draws. All share one mutex around `Session`, so hold it briefly and never do disk, COM or drawing work under it.

## Rules

- No `unwrap`, `expect` or indexing that can panic in live code. On any failure, release the mouse button.
- Every gesture bug gets a failing test first, in `crates/core/tests` or `crates/session/tests`.
- Never log typed text or save camera images.
- Use no network. Do not add telemetry.
- Report measured numbers. If a target is missed, say so.
- Before finishing: `cargo fmt --all`, `cargo clippy --workspace --all-targets`, `cargo test --release --workspace`.

## Debugging with real hands

- `dev.ps1 --selftest`: camera, speed and tracking report.
- `dev.ps1 --record hands.jsonl`: saves hand positions only, no images.
- `dev.ps1 --start --replay hands.jsonl`: plays them back exactly. It really moves the mouse.
- `cargo run -p ac-session --example make_replay -- out.jsonl hello world`: makes a simulated typing session.
- `cargo run -p ac-ui --features png --example shots -- <folder>`: pictures of all overlays.

## Things learned

- When pointing with one finger, the thumb rests on the curled middle finger (thumb-middle distance 0.13 to 0.21). It looks like a right-click pinch unless the middle finger must be fairly straight.
- A relaxed hand looks almost like an open palm, so pausing needs wide fingers and a longer hold.
- The palm detector misses hands that fill the view. The tracker alternates with a zoomed-out image until it finds one.
- MediaPipe's handedness label assumes a mirrored image. We feed the plain image.
- ONNX Runtime threads spin by default and cost over one full core. Keep spinning off.
