"""Gera icons/icon.png e icons/icon.ico a partir de icons/origem.png (o ícone escolhido pelo dono em 07/12).

O icon.ico vai no executável e no instalador, e o tray.rs usa o mesmo ícone na bandeja.

Uso: python -I apps/desktop/icons/gen_icon.py   (requer Pillow)
"""
from pathlib import Path

from PIL import Image

ICO_SIZES = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]


def square(img: Image.Image) -> Image.Image:
    """Centraliza a imagem num quadrado transparente, sem cortar nada."""
    side = max(img.size)
    out = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    out.paste(img, ((side - img.width) // 2, (side - img.height) // 2), img)
    return out


def main() -> None:
    here = Path(__file__).resolve().parent
    src = square(Image.open(here / "origem.png").convert("RGBA"))
    big = src.resize((256, 256), Image.LANCZOS)
    big.save(here / "icon.png", optimize=True)
    # Cada tamanho sai direto da origem, para os pequenos não perderem nitidez num redimensionamento em cadeia.
    frames = [src.resize((s, s), Image.LANCZOS) for s in ICO_SIZES]
    frames[-1].save(
        here / "icon.ico",
        sizes=[(s, s) for s in ICO_SIZES],
        append_images=frames[:-1],
    )


if __name__ == "__main__":
    main()
