"""Prepare static Arabic labels for egui. Never process user content here."""
import json
from pathlib import Path

import arabic_reshaper
from bidi.algorithm import get_display

folder = Path(__file__).resolve().parent
source = json.loads((folder / "ar.json").read_text(encoding="utf8"))
labels = {key: get_display(arabic_reshaper.reshape(value), base_dir="R") for key, value in source.items()}
(folder / "ar.display.json").write_text(
    json.dumps(labels, indent=2, ensure_ascii=False) + "\n", encoding="utf8", newline="\n"
)
