<div align="center">

<img src="docs/images/banner.png" alt="AirControl: your hand is the mouse, the air is the keyboard" width="100%">

<br>

<img src="https://img.shields.io/badge/Windows-11-0078D4?style=flat-square" alt="Windows: 11">
<img src="https://img.shields.io/badge/Rust-1.88%2B-B7410E?style=flat-square&logo=rust&logoColor=white" alt="Rust: 1.88%2B">
<img src="https://img.shields.io/badge/Version-0.1.1-22B57A?style=flat-square" alt="Version: 0.1.1">
<img src="https://img.shields.io/badge/Status-early_test-F59E0B?style=flat-square" alt="Status: early_test">
<img src="https://img.shields.io/badge/Runs-100%25_locally-555555?style=flat-square" alt="Runs: 100%25_locally">

**Point, click, drag, scroll and type in English or Arabic, with one hand and an ordinary webcam.**

[Quick start](#quick-start) · [Gestures](#gestures) · [Keyboard](#air-keyboard) · [Shortcuts](#shortcuts) · [Settings](#settings) · [Help](#help) · [Build](#build-from-source)

</div>

---

## Why AirControl

| | |
|---|---|
| 🎯 **Clicks land on buttons** | It finds the real buttons on screen and clicks the nearest one, so your aim can be a little off |
| ⌨️ **A keyboard in the air** | Tap single keys, or swipe through whole words, in English and Arabic |
| ⚡ **Fast** | Hand tracking takes about 6 ms per frame on a Dell G15 |
| 🔒 **Private** | Camera images never leave your computer and are never saved |
| 🖱️ **Your mouse still works** | Touch the real mouse and it takes over at once |

## Quick start

1. Download **AirControl-windows.zip** from [Releases](../../releases) and unzip the whole folder.
2. Run `aircontrol.exe`. Windows may show a warning, because the app is not signed yet.
3. Face the camera with light in front of you. Rest your elbow and raise your hand.
4. Hold up an **open palm** until the bar at the bottom right says **On**.
5. Press <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>C</kbd> once to calibrate the pinch to your hand, then show your palm again.

> [!TIP]
> <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Space</kbd> pauses everything at any moment. <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Q</kbd> quits.

## Gestures

<table>
<tr>
<td align="center" width="25%"><img src="docs/images/palm.svg" width="110" alt="palm gesture"><br><b>Start</b><br><sub>Hold an open palm still for about 1 second</sub></td>
<td align="center" width="25%"><img src="docs/images/move.svg" width="110" alt="move gesture"><br><b>Move the pointer</b><br><sub>Move your relaxed hand</sub></td>
<td align="center" width="25%"><img src="docs/images/click.svg" width="110" alt="click gesture"><br><b>Left click</b><br><sub>Touch thumb and index finger, then open. Twice quickly for a double click</sub></td>
<td align="center" width="25%"><img src="docs/images/drag.svg" width="110" alt="drag gesture"><br><b>Drag</b><br><sub>Keep thumb and index finger closed while you move</sub></td>
</tr>
<tr>
<td align="center" width="25%"><img src="docs/images/right-click.svg" width="110" alt="right click gesture"><br><b>Right click</b><br><sub>Touch thumb and middle finger. Keep the others straight</sub></td>
<td align="center" width="25%"><img src="docs/images/scroll.svg" width="110" alt="scroll gesture"><br><b>Scroll</b><br><sub>Two fingers up, move your hand up or down</sub></td>
<td align="center" width="25%"><img src="docs/images/fist.svg" width="110" alt="fist gesture"><br><b>Reposition</b><br><sub>Make a fist, move your hand, open it. The pointer stays put</sub></td>
<td align="center" width="25%"><img src="docs/images/palm.svg" width="110" alt="palm gesture"><br><b>Pause</b><br><sub>Spread your fingers wide and hold for 1.5 seconds</sub></td>
</tr>
</table>

The ring around the pointer **shrinks as your fingers close**, so you can see a click coming. A green outline shows which button it will hit.

## Air keyboard

<div align="center">
<img src="docs/images/keyboard-en.png" width="49%" alt="English air keyboard with a swipe in progress">
<img src="docs/images/keyboard-ar.png" width="49%" alt="Arabic air keyboard with suggestions">
</div>

1. Click inside the place where you want to type.
2. Press <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>K</kbd>, or pinch the keyboard icon in the bar at the bottom right.
3. **One letter:** move to the key and pinch.
4. **A whole word:** pinch on the first letter, stay closed while you move through the others, and open on the last one.

<details>
<summary><b>All special keys</b></summary>
<br>

| Key | What it does |
|---|---|
| Three words at the top | Replace the last word, or finish the word you are typing |
| **Undo** | Remove the last word |
| **ع** / **EN** | Switch between Arabic and English |
| **123** / **abc** | Numbers and symbols, plus Tab, Esc and left/right arrows |
| **Shift arrow** | Next letter or word starts with a capital |
| **×** | Close the keyboard |

- A space is added after each swiped word. Skip double letters: "hello" is h → e → l → o.
- Swipe أ, إ and آ on the ا key. To tap them one by one, open the **123** page.
- In password fields, swiping and suggestions are turned off.

</details>

## Shortcuts

| Keys | Action |
|---|---|
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Space</kbd> | Start or pause (emergency stop) |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>K</kbd> | Open or close the keyboard |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>V</kbd> | Show or hide the camera view |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>C</kbd> | Calibrate the pinch |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Q</kbd> | Quit and turn the camera off |

The icon near the clock has the same commands. Left-click it to start or pause, right-click it for the menu.

## Settings

<details>
<summary><b>Show all settings</b></summary>
<br>

Right-click the icon near the clock and choose **Open settings file**, or open `%APPDATA%\AirControl\settings.toml`. Save the file and changes apply within a second, except where noted.

| Setting | Default | What it does |
|---|---|---|
| `hand` | `"any"` | Use `"right"` or `"left"` to accept only that hand |
| `speed` | `1.0` | Pointer speed, 0.2 to 5 |
| `acceleration` | `1.0` | Extra speed for quick movements, 0 to 3. `0` is off |
| `scroll_speed` | `1.0` | Scrolling speed, 0.1 to 5 |
| `pinch_close` | `0.27` | How close the fingers must be to click. Set by calibration |
| `pinch_open` | `0.4` | How far they must open to release. Set by calibration |
| `right_click` | `true` | `false` turns off the right-click gesture |
| `snapping` | `true` | Clicks go to the nearest button |
| `snap_radius` | `26.0` | How far snapping reaches, 0 to 80 |
| `palm_toggle` | `true` | Open palm starts and pauses |
| `language` | `"en"` | Keyboard language at start: `"en"` or `"ar"`. Needs a restart |
| `camera_name` | `""` | Empty chooses by itself. Or write the exact name, such as `"Integrated Webcam"` |
| `preview` | `true` | Show the camera view |
| `threads` | `4` | Processor threads for tracking, 1 to 8. Needs a restart |

To go back to normal settings, quit the app, delete `settings.toml` and start again.

</details>

## Help

<details>
<summary><b>Fix a problem</b></summary>
<br>

| Problem | Try this |
|---|---|
| Pointer is too fast or slow | Change `speed`, for example to `0.7` or `1.4` |
| Pointer feels laggy | Add light, then close other programs that use the camera |
| Pointer shakes | Add light, rest your elbow, or lower `speed` |
| Clicks are missed | Calibrate again. Open your fingers fully between clicks |
| Clicks happen by accident | Calibrate again, or lower `pinch_close` a little |
| Right click happens by accident | Set `right_click = false` |
| It pauses by itself | Relax your fingers instead of spreading them, or set `palm_toggle = false` and use <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Space</kbd> |
| Clicks jump to the wrong button | Lower `snap_radius`, or set `snapping = false` |
| **No hand** is shown | Show the whole hand and move back a little |
| Black picture | Open the webcam's privacy cover. Check that no key turned the camera off |
| Wrong camera | Put your webcam's exact name in `camera_name` |
| Camera is blocked | Windows Settings > Privacy & security > Camera |
| It works, but not in one program | That program may be running as administrator. Windows blocks control of those |
| The app does not start | Install the Microsoft Visual C++ Redistributable (x64) |
| The app is stuck | <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>Esc</kbd>, select `aircontrol.exe`, then **End task** |

</details>

<details>
<summary><b>Run the self-test</b></summary>
<br>

Open a terminal in the app folder, show your hand to the camera, and run:

```powershell
.\aircontrol.exe --selftest
```

It checks the camera, light, tracking speed and button search, then opens a report. Reports, settings and logs are in `%APPDATA%\AirControl`.

</details>

<details>
<summary><b>Tips for good control</b></summary>
<br>

- Good light matters most. Many webcams slow down in the dark, which feels like lag.
- Rest your elbow, make small movements and take breaks.
- Slow down near the target, aim first, then pinch.
- Open your fingers fully after each click.

</details>

## Privacy and safety

- The app has no online features. Camera images are processed on your computer.
- Camera images are never saved, and typed text is never written to the log.
- While paused, the camera **stays on** so it can see your open palm. To turn it off while paused, set `palm_toggle = false` and hide the camera view. Quitting always turns it off.
- If the app loses your hand during a drag, it releases the mouse button.
- Do not use it where a wrong click could be dangerous or expensive.

## Test results

| Test | Result |
|---|---|
| Camera and tracking, Dell G15, Windows 11 | 29.9 fps, hand seen in 120 of 120 frames, 6.0 ms per frame |
| 24 px buttons, simulated hand | 63% hit without snapping, 100% with it |
| Accidental clicks, simulated hand | 0 in 30 simulated minutes |
| Swiped word correct first time, simulated | English 93%, Arabic 87% |

> [!NOTE]
> Simulated hands are tidier than real ones. Tests with real people have not been done yet.

## Known limits

- One hand at a time, and Windows only for now.
- Good for short text. A real keyboard is faster for long writing.
- It cannot control programs running as administrator, permission prompts or the lock screen.

## Roadmap

- [x] Mouse control with button snapping
- [x] English and Arabic air keyboard
- [ ] Tuning with real users
- [ ] Installer, signed app and settings window
- [ ] Voice typing
- [ ] Ten-finger typing on a desk
- [ ] Other systems

Details are in [PLAN.md](PLAN.md).

## Build from source

Install [Rust](https://rustup.rs) 1.88 or newer, copy `onnxruntime.dll` from the release into the project folder, then run:

```powershell
powershell -File dev.ps1
```

```powershell
cargo test --release --workspace
```

<details>
<summary><b>How it works</b></summary>
<br>

```mermaid
flowchart LR
    A[Webcam] --> B[Hand tracking] --> C[Gestures]
    C --> D[Pointer and clicks]
    E[Buttons on screen] --> D
    C --> F[Air keyboard]
    D --> G[Windows]
    F --> G
```

| Folder | Job |
|---|---|
| `crates/core` | Gestures, pointer, snapping |
| `crates/vision` | Hand tracking with ONNX Runtime |
| `crates/keyboard` | Layouts and swipe decoding |
| `crates/session` | Connects gestures to actions |
| `crates/ui` | Draws the overlays |
| `crates/platform` | Camera, input and windows |
| `crates/app` | The program itself |

</details>

## Credits

Hand models from [MediaPipe](https://github.com/google-ai-edge/mediapipe) (Apache-2.0), [ONNX Runtime](https://github.com/microsoft/onnxruntime) (MIT), and word lists adapted from [FrequencyWords](https://github.com/hermitdave/FrequencyWords) (CC-BY-SA-4.0). Details are in [THIRD-PARTY.md](THIRD-PARTY.md).

## License

Copyright (C) 2026 Yassin Bassam (@Yassinbassam11)

AirControl is free software, licensed under the [GNU General Public License v3.0](LICENSE).
It comes with no warranty. Included third-party parts keep their own licenses. See [THIRD-PARTY.md](THIRD-PARTY.md).
