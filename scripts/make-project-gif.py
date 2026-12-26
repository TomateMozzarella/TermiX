"""Encode project walkthrough frames captured from the built UI."""

import json
from pathlib import Path

from PIL import Image

directory = Path("docs/media/frames/walkthrough")
capture = json.loads((directory / "frames.json").read_text(encoding="utf-8"))
frames = []
for frame in capture:
    with Image.open(directory / frame["file"]) as image:
        frames.append(image.convert("RGB").resize((1000, 625), Image.Resampling.LANCZOS).quantize(colors=128))
if not frames:
    raise RuntimeError("Capture the project walkthrough first")

frames[0].save(
    "docs/media/walkthrough.gif",
    save_all=True,
    append_images=frames[1:],
    duration=[frame["duration"] for frame in capture],
    loop=0,
    optimize=True,
)
