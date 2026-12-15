import os
import sys
from PIL import Image


def build_ico(src_png: str, out_ico: str) -> None:
    if not os.path.exists(src_png):
        if os.path.exists(out_ico):
            print(f"Source icon '{src_png}' not found; keeping existing '{out_ico}'.")
            return
        raise FileNotFoundError(f"Source icon not found: {src_png}")
    os.makedirs(os.path.dirname(out_ico), exist_ok=True)
    img = Image.open(src_png).convert("RGBA")
    img.save(
        out_ico,
        format="ICO",
        sizes=[(16, 16), (32, 32), (48, 48), (256, 256)],
    )


if __name__ == "__main__":
    src = sys.argv[1] if len(sys.argv) > 2 else r"F:\Frame 158.png"
    out = sys.argv[2] if len(sys.argv) > 2 else sys.argv[1]
    build_ico(src, out)
