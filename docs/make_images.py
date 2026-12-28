"""Draws the README images. usage: python docs/make_images.py <folder with the output of the `shots` example>"""
import pathlib, shutil, sys, base64
import cairosvg
OUT = pathlib.Path(__file__).parent / "images"
SHOTS = pathlib.Path(sys.argv[1])
SKIN, LINE, GO, WARN = "#f0c9a4", "#7a5236", "#22b57a", "#f59e0b"
BASE = {"i": (78, 102), "m": (97, 97), "r": (115, 99), "p": (131, 107)}
TIP = {"i": (68, 40), "m": (96, 28), "r": (122, 36), "p": (148, 60)}

def line(pts, w=17):
    d = "M" + " L".join(f"{x},{y}" for x, y in pts)
    return "".join(f'<path d="{d}" fill="none" stroke="{c}" stroke-width="{k}" stroke-linecap="round" stroke-linejoin="round"/>' for c, k in ((LINE, w + 5), (SKIN, w)))
def straight(f, tip=None): return line([BASE[f], tip or TIP[f]])
def folded(f):
    x, y = BASE[f]; return line([(x, y + 2), (x + 1, y + 24)])
PALM = f'<path d="M78,100 Q104,88 131,106 L136,140 Q132,172 104,174 Q78,172 72,146 Z" fill="{SKIN}" stroke="{LINE}" stroke-width="22" stroke-linejoin="round"/><path d="M78,100 Q104,88 131,106 L136,140 Q132,172 104,174 Q78,172 72,146 Z" fill="{SKIN}" stroke="{SKIN}" stroke-width="17" stroke-linejoin="round"/>'
def hand(back="", front=""): return back + PALM + front
def arrow(x1, y1, x2, y2, c=GO):
    return f'<path d="M{x1},{y1} L{x2},{y2}" stroke="{c}" stroke-width="7" stroke-linecap="round" fill="none" marker-end="url(#a)" marker-start="url(#a)"/>'
def dot(x, y, c=GO): return f'<circle cx="{x}" cy="{y}" r="19" fill="none" stroke="{c}" stroke-width="6"/>'
def save(name, body):
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200" width="200" height="200"><defs><marker id="a" viewBox="0 0 10 10" refX="5" refY="5" markerWidth="3.4" markerHeight="3.4" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" fill="{GO}"/></marker></defs>{body}</svg>'
    (OUT / f"{name}.svg").write_text(svg)
thumb_open = line([(74, 146), (48, 122), (32, 98)], 19)
across = line([(74, 146), (90, 136), (114, 134)], 19)
rest = straight("m") + straight("r") + straight("p")
pinch = hand(rest, line([BASE["i"], (66, 66), (46, 80)]) + line([(74, 146), (46, 122), (42, 90)], 19))
save("palm", hand("".join(map(straight, "imrp")) + thumb_open))
save("move", hand("".join(map(straight, "imrp")) + thumb_open) + arrow(62, 186, 142, 186))
save("click", pinch + dot(44, 84))
save("drag", pinch + dot(44, 84) + arrow(62, 186, 142, 186))
save("right-click", hand(straight("i", (34, 48)) + straight("r") + straight("p"), line([BASE["m"], (100, 54), (82, 58)]) + line([(74, 146), (58, 112), (76, 72)], 19)) + dot(79, 64, WARN))
save("scroll", hand(straight("i") + straight("m", (106, 28)), folded("r") + folded("p") + across) + arrow(176, 60, 176, 140))
save("fist", hand("", "".join(map(folded, "imrp")) + across))

for n in ("kb_en", "kb_ar"): shutil.copy(SHOTS / f"{n}.png", OUT / f"{n.replace('kb_', 'keyboard-')}.png")
kb = base64.b64encode((SHOTS / "kb_en.png").read_bytes()).decode()
inner = (OUT / "click.svg").read_text().split("</defs>")[1].replace("</svg>", "")
banner = f'''<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 1280 420" width="1280" height="420">
<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#101820"/><stop offset="1" stop-color="#12352b"/></linearGradient><clipPath id="c"><rect width="1280" height="420" rx="24"/></clipPath></defs>
<g clip-path="url(#c)"><rect width="1280" height="420" fill="url(#g)"/>
<image xlink:href="data:image/png;base64,{kb}" x="720" y="62" width="500" height="297"/>
<g transform="translate(478,200) scale(1.08)">{inner}</g></g>
<g font-family="DejaVu Sans" fill="#ffffff"><text x="64" y="172" font-size="68" font-weight="bold">AirControl</text>
<text x="66" y="226" font-size="26" fill="#b9c7c3">Your hand is the mouse.</text><text x="66" y="262" font-size="26" fill="#b9c7c3">The air is the keyboard.</text></g>
<rect x="66" y="290" width="90" height="6" rx="3" fill="#3ddc97"/></svg>'''
cairosvg.svg2png(bytestring=banner.encode(), write_to=str(OUT / "banner.png"), output_width=1280)
