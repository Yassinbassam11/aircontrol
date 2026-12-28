"""Compare the Rust tracker with the reference MediaPipe Hands build.

usage: python compare_mediapipe.py <track_raw binary> <onnxruntime lib> <models dir> <image/video>...
Needs Python 3.12 with mediapipe==0.10.21 and opencv-python.
Error is the mean landmark distance divided by the hand's wrist-to-knuckle length.
"""
import subprocess, sys, tempfile
import cv2, numpy as np, mediapipe as mp

binary, lib, models, *files = sys.argv[1:]
allerr, miss, extra, total = [], 0, 0, 0
for f in files:
    still = f.lower().endswith((".jpg", ".jpeg", ".png"))
    if still:
        frames = [cv2.imread(f)]
    else:
        cap, frames = cv2.VideoCapture(f), []
        while True:
            ok, im = cap.read()
            if not ok: break
            frames.append(im)
    rgb = [cv2.cvtColor(im, cv2.COLOR_BGR2RGB) for im in frames]
    h, w = rgb[0].shape[:2]
    n = 1 if not still else 2
    ref = mp.solutions.hands.Hands(static_image_mode=still, max_num_hands=n, model_complexity=1)
    want = []
    for im in rgb:
        r = ref.process(im)
        want.append([np.array([[p.x * w, p.y * h] for p in m.landmark]) for m in (r.multi_hand_landmarks or [])])
    with tempfile.NamedTemporaryFile(suffix=".rgb") as t:
        for im in rgb: t.write(im.tobytes())
        t.flush()
        p = subprocess.run([binary, lib, models, t.name, str(w), str(h), str(n)] + (["still"] if still else []), capture_output=True, text=True, check=True)
    got = [[] for _ in rgb]
    for line in p.stdout.splitlines():
        v = line.split(); got[int(v[0])].append(np.array(v[3:], float).reshape(21, 2))
    errs = []
    for a, b in zip(want, got):
        total += len(a); used = set()
        for x in a:
            size = np.linalg.norm(x[0] - x[9])
            c = [(np.linalg.norm(x - y, axis=1).mean() / size, i) for i, y in enumerate(b) if i not in used]
            if c and min(c)[0] < 0.5:
                e, i = min(c); used.add(i); errs.append(e)
            else: miss += 1
        extra += len(b) - len(used)
    allerr += errs
    print(f"{f.split('/')[-1]:28s} frames={len(rgb)} matched={len(errs)}/{sum(map(len, want))} mean err={100*np.mean(errs) if errs else float('nan'):.1f}% of hand", p.stderr.strip().replace("\n", " | "))
print(f"TOTAL reference hands={total} missed={miss} extra={extra} mean={100*np.mean(allerr):.2f}% p95={100*np.percentile(allerr,95):.2f}%")
