# Third-party parts

| Part | Used for | Licence |
|---|---|---|
| `models/palm_detection.onnx`, `models/hand_landmark.onnx` | Hand tracking. Converted with tf2onnx from the "full" models in the mediapipe 0.10.21 package by Google | Apache-2.0 |
| `onnxruntime.dll` 1.32.0, Microsoft | Runs the models | MIT |
| `assets/words_en.txt`, `assets/words_ar.txt` | Word lists. Filtered and adapted from FrequencyWords by Hermit Dave (OpenSubtitles 2018) | CC-BY-SA-4.0 |
| Rust crates (`cargo tree`) | Various | Mostly MIT or Apache-2.0 |

The word lists are share-alike: if you change and distribute them, keep the same licence and credit.
Before a public release, list every crate licence with a tool such as `cargo-about`, and have the terms checked.
