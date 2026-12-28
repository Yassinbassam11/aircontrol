# AirControl: project plan

*(AirControl is a placeholder name.)*

Control a computer with your hands and an ordinary webcam: point, click, scroll and type, reliably enough for daily use.

**Status (27 December 2026):** version 0.1.0 is built. Phases 1 to 4 are written and pass their automated and simulated tests. No phase has passed its exit test with a real camera and real people yet.
**Target:** Windows 11 on a Dell G15 5530 with its own webcam. Everything runs locally. Other systems come later.

### Do next, in this order

1. **Run the self-test on the laptop** (`aircontrol.exe --selftest`, hand in view). It covers the parts never run here: the camera and button scanning. Fix anything marked FAIL.
2. **Use it for 20 minutes** and write down each missed click, accidental click and annoyance. Record one session with `--record`.
3. **Turn each problem into a replay test,** then fix it. Expect the pinch thresholds and pointer speed to need tuning.
4. **Measure the whole delay** by filming hand and screen at 240 fps. The goal is under 80 ms.
5. **Check the exit tests** of Phases 2 to 4 with yourself, then with 3 to 5 other people.
6. Before release: installer with the Visual C++ runtime, code signing, an icon, a settings window and a licence review.

Not built yet: the trained pinch model, use of previous words when decoding a swipe, dictation, head direction, and desk typing. The rule-based pinch may be enough, so collect real recordings before training anything.

---

## 1. Main decisions

| Question | Decision | Why |
|---|---|---|
| Main control | One hand: move to point, pinch to click | One simple skill covers both the mouse and the keyboard |
| Typing in the air | On-screen keyboard. Pinch a key, or hold the pinch and swipe through a word | A pinch clearly marks when input starts and stops. Free ten-finger air typing causes accidental keys |
| Fast ten-finger typing | Separate experiment, with fingers tapping on a **desk** | Much better research results than typing in empty air |
| Long text | Optional local voice dictation | Usually faster than any air keyboard |
| Eyes | Not used for clicking | Webcam gaze is too coarse for small buttons |
| Head | Optional safety check: ignore hands when the user looks away | Prevents accidental input |
| Languages | Rust for the app, Python for training only, ONNX to connect them | Python is never in the live path |

**Promise to users:** a comfortable replacement for the mouse in everyday tasks, plus short text entry. It will not beat a physical keyboard for long writing, and we should not claim that it does.

## 2. What the research says about typing

| Method | Result | Source |
|---|---|---|
| Air keyboard, index fingers | About 12 WPM. Ten-finger air typing caused many accidental keys | [Mixed reality typing](https://arxiv.org/html/2410.04177v2) |
| Air keyboard, one finger, with a smart touch model | 26.1 WPM | [From 2D to 3D](https://pi.cs.tsinghua.edu.cn/wp-content/uploads/2024/05/From-2D-to-3D-%E6%98%93%E9%91%AB.pdf) |
| Ten fingers on a surface, headset cameras | 37 WPM, 2.9% uncorrected errors | [TouchInsight](https://arxiv.org/html/2410.05940v1) |
| Ten fingers on a surface, one front camera | 93.5% character accuracy for known users, 85.7% for new users | [typeNet](https://openaccess.thecvf.com/content/WACV2022/papers/Maman_Typenet_Towards_Camera_Enabled_Touch_Typing_on_Flat_Surfaces_Through_WACV_2022_paper.pdf) |
| Voice compared with an air keyboard | 28 WPM against 11 WPM | [Speech and midair keyboard](https://par.nsf.gov/servlets/purl/10237293) |

What this means for us:

1. Most of these studies used headsets with better tracking than a webcam. Expect lower numbers at first.
2. A language model that corrects noisy input is essential, not an extra.
3. 85.7% character accuracy is roughly one wrong letter in seven, so desk typing needs personal calibration and correction before anyone would use it.

## 3. How the user controls it

Only one mode is active at a time, and the overlay always shows which one.

| Mode | Enter | What it does |
|---|---|---|
| **Off** (default) | Hotkey, or open palm held for 1 second | Hands are ignored |
| **Pointer** | Turn on from Off | Move, click, drag, scroll |
| **Keyboard** | Select a text box, or pinch the keyboard icon | On-screen keyboard |
| **Dictation** (later) | Pinch the microphone icon | Local speech to text |

| Action | Gesture |
|---|---|
| Move pointer | Move the hand, with the forearm resting on the desk |
| Click | Short pinch, thumb and index finger |
| Drag | Hold the pinch and move |
| Right click | Pinch, thumb and middle finger |
| Scroll | Index and middle fingers extended, move up or down |
| Reposition the hand | Close the fist, move, open again (like lifting a mouse) |
| Stop everything | Open palm, or physical `Ctrl+Alt+Space` |

Do not add more gestures in version 1. Each new gesture makes the others less reliable.

## 4. Architecture

```
camera -> [newest frame only] -> hand model -> filter -> gesture state machine
                                                              |
              UI Automation cache (button positions) -> snapping
              language decoder (English / Arabic)    -> typing
                                                              |
                                              Windows input + overlay
```

### Threads

| Thread | Job | Rule |
|---|---|---|
| Capture | Read the camera | Keep only the newest frame, never build a queue |
| Vision | Run hand tracking | Drop old frames |
| Control | Filter, gestures, input | No blocking calls, no disk access |
| UI Automation | Read button positions | May be slow, so use a timeout and cached results |
| Overlay | Draw cursor, keyboard, mode | Never takes focus from the active app |

### Suggested tools

Claude Code must check current documentation and maintenance status before adding any of these.

| Need | First choice |
|---|---|
| Model inference | `ort` (ONNX Runtime for Rust), CPU first, then test GPU |
| Camera | Media Foundation through the `windows` crate, or `nokhwa` |
| Input, button positions | `windows` crate: `SendInput`, UI Automation |
| Overlay | Transparent, click-through, non-activating window |
| Hand model | MediaPipe palm detector and hand landmark model in ONNX format |
| Training | Python, PyTorch, ONNX export |

### Repository

```
crates/
  core/       types, filters, gesture state machine (no Windows code, fully testable)
  vision/     camera, hand tracking
  platform/   SendInput, UI Automation
  keyboard/   layouts, decoder, word lists
  overlay/    cursor and keyboard drawing
  app/        settings, startup, wiring
  replay/     run recorded landmark sessions through the engine
training/     Python: data collection, training, export, evaluation
models/       ONNX files with source, licence and checksum
docs/         decisions and benchmark results
```

`replay` matters most. Every tracking or gesture bug becomes a recorded session and a permanent automatic test.

## 5. Performance

Rust helps with steady timing, memory safety and a single small app. It does **not** make the model or the camera faster. The model runs in ONNX Runtime either way, and the camera is often one of the largest delays.

Google reports about [17 ms on CPU for the full hand pipeline on a Pixel 6](https://developers.google.com/edge/mediapipe/solutions/vision/hand_landmarker/index), so real time on a laptop is realistic. We must still measure it on the target machine.

| Stage | Budget |
|---|---|
| Camera exposure and transfer | 35 ms |
| Decode frame | 3 ms |
| Hand tracking | 15 ms |
| Filter, gestures, input | 2 ms |
| Screen update | 20 ms |
| **Total** | **75 ms** |

Targets (our own goals, to be adjusted after Phase 0):

- Our engine, from frame received to input sent: **95% of frames under 25 ms**
- Hand movement to screen movement: **typically under 80 ms**, measured with a phone filming at 240 fps
- Camera at 60 fps if supported. At 30 fps, waiting for the next frame alone adds up to 33 ms
- CPU under 25% on a mid-range laptop, close to 0% when Off
- No memory growth during an 8-hour run

## 6. Reliability features

1. **Snap to buttons.** Read real button positions from Windows and pull the pointer to the likely one. If an app exposes none, fall back to normal pointing.
2. **Click where the user was aiming.** The hand moves while pinching, so use the position from just before the pinch began.
3. **Two pinch thresholds.** Close at one distance and release at a larger one, so clicks do not flicker. Scale distances by palm size so distance to the camera matters less.
4. **Adaptive smoothing.** One Euro filter: steady when slow, fast when moving.
5. **Confidence gate.** When tracking is weak, freeze the pointer. Never guess a click.
6. **Safe release.** If the hand disappears during a drag, release the button. The same applies on a crash or exit.
7. **Clear feedback.** Highlight the target, and show pinch closing before the click happens.
8. **Personal calibration.** Under 60 seconds: reach area, pinch size, preferred hand.

## 7. Keyboard design

**Version A, pinch a key.** Large on-screen keys, highlight under the pointer, pinch to type. Three word suggestions above. Works for passwords, names and code.

**Version B, pinch and swipe.** Pinch on the first letter, pass through the others, release to finish. The decoder compares the path with words:

`score = path match + word frequency   (previous words: later)`

- Show the best word and three alternatives.
- One pinch on Undo removes the whole word.
- Start with path matching and an n-gram language model. Add a neural model only if tests show it is needed.
- Arabic needs its own layout, right-to-left display and word list. Send text as Unicode, not as key codes.

**Version C, desk typing (experiment).** Ten fingers tap a flat surface with no keyboard. A small sequence model reads fingertip movement and the language model corrects it.

## 8. Data and training

Version 1 needs **no training for hand tracking**, because the pretrained model is used. We train only small models on hand landmarks.

| Model | Data | Where to train |
|---|---|---|
| Pinch and gesture detector | Our own recordings, 10 to 20 people | Laptop |
| Static gestures (optional) | A subset of HaGRID. The full set is [about 1.5 TB](https://cs231n.stanford.edu/papers/text_file_841435106-231n%20Final%20Report.pdf), so do not download it all | Laptop or free cloud GPU |
| Word decoder | English and Arabic text corpora | Laptop |
| Desk typing | Our own recordings, where a real keyboard labels each key press automatically | Cloud GPU if needed |

Rules:

- Save hand landmarks, not video, unless a participant agrees in writing.
- The collection tool records keys **only inside its own window**, using sentences we supply.
- Split training and test data **by person**. Otherwise accuracy looks better than it is.
- Include different skin tones, hand sizes, lighting, sleeves, rings and cameras.
- Typing on a real keyboard differs from tapping a desk, so also record some flat-desk sessions.
- Check the licence of every model and dataset before release.

## 9. Security and privacy

This app has a camera and can type into other programs, so trust is a feature.

- No network access in the engine, no telemetry.
- Never save camera frames or typed text. Diagnostic logs contain timings only.
- In password fields: no suggestions, no learning, no history. Warn that pointing at keys can be seen by people nearby.
- Always show when the camera is active.
- Do not run as administrator. Windows blocks normal apps from controlling administrator windows and permission prompts. Accept this limit, document it, and never try to bypass it.
- Ask for a second confirmation only for actions the app itself launches, since it cannot reliably know what every button does.

## 10. Phases

Do not start a phase until the previous exit test passes.

### Phase 0: Prove it is possible
Python prototype: camera, MediaPipe, pointer and pinch. Record landmark sessions.
**Exit:** real delay measured on the target laptop, tracking judged usable with the hand resting on the desk, and the best camera position chosen.

### Phase 1: Rust engine
Capture, ONNX hand tracking, filter, benchmark tool, replay tool.
**Exit:** 95% of frames under 25 ms, landmarks closely match the Python version, and a 1-hour run without a crash.

### Phase 2: Mouse replacement
State machine, click, drag, scroll, overlay, emergency stop, calibration.
**Exit:** 95% of intended clicks succeed on 48 px targets, and at most 1 accidental click in 30 minutes.

### Phase 3: Snapping
UI Automation cache and target selection.
**Exit:** 95% success on 24 px targets, no freezes when an app responds slowly, and measurably better than Phase 2.

### Phase 4: Air keyboard
4a pinch keys, 4b English swipe and decoder, 4c Arabic.
**Exit:** after 30 minutes of practice, 10 WPM with pinch and 20 WPM with swipe, with at most 2% of characters left wrong.

### Phase 5: Real users
Ten people compare a mouse, a basic gesture cursor and AirControl. Measure time, errors, accidental clicks, tiredness and willingness to use it again. Then build the installer and settings screen.
**Exit:** at least 7 of 10 would use it again for a named task.

**This is version 1. Release it here.**

### Phase 6: Experiments, one at a time
- Desk typing. Continue only if new users reach 25 WPM with at most 5% errors.
- Local dictation.
- Head direction as a safety check.
- Head-only control for people who cannot use their hands.

## 11. Main risks

| Risk | Response |
|---|---|
| Tired arms | Resting hand, small movements, test 20-minute sessions |
| Fingers hidden from the camera | Test camera angles in Phase 0, freeze on low confidence |
| Low light or a slow webcam | Detect it and tell the user, publish minimum requirements |
| Air typing too slow | Swipe and dictation, honest claims |
| Project grows too large | Phase gates, no new gestures in version 1 |

## 12. Working with Claude Code

The rules are in `CLAUDE.md`.

First prompt:

```
Read CLAUDE.md, README.md and the "Do next" list in PLAN.md.
Build with dev.ps1 and run the self-test. Show me the report.
Fix anything marked FAIL before changing anything else.
Then stop and tell me what to try with my hand.
```

Use one session per task, commit after each passing task, and test every build by hand. Claude Code cannot feel lag or tiredness, so that part is yours.
