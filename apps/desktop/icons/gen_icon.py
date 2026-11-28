"""Gera icons/icon.png e icons/icon.ico (marca do Pergaminho: moldura, cruz e diagonais em tinta sobre pergaminho).

Uso: python icons/gen_icon.py   (requer Pillow)
"""
from pathlib import Path

from PIL import Image, ImageDraw

PARCHMENT = (0xFA, 0xF8, 0xF5, 255)
INK = (0x27, 0x25, 0x1E, 255)
SCALE = 4  # supersampling para suavizar as diagonais


def render(size: int) -> Image.Image:
    big = size * SCALE
    img = Image.new("RGBA", (big, big), PARCHMENT)
    d = ImageDraw.Draw(img)
    lo, hi = round(big * 0.19), round(big * 0.81)
    mid = big // 2
    w = max(SCALE, round(big * 0.055))
    d.rectangle([lo, lo, hi, hi], outline=INK, width=w)
    d.line([lo, mid, hi, mid], fill=INK, width=w)
    d.line([mid, lo, mid, hi], fill=INK, width=w)
    d.line([lo, lo, hi, hi], fill=INK, width=w)
    d.line([hi, lo, lo, hi], fill=INK, width=w)
    return img.resize((size, size), Image.LANCZOS)


def main() -> None:
    here = Path(__file__).resolve().parent
    render(256).save(here / "icon.png")
    sizes = [16, 24, 32, 48, 64, 128, 256]
    render(256).save(here / "icon.ico", sizes=[(s, s) for s in sizes])


if __name__ == "__main__":
    main()
