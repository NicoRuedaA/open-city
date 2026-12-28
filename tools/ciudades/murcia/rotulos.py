"""Rótulos en castellano de los bajos comerciales: sustituyen en Murcia a los del juego, que son de Palma.

    python3 rotulos.py <carpeta de salida>

Dibujo propio con Noto (OFL) y ffmpeg, como `tools/materials/import_polyhaven.py`; nombres genéricos de
comercio, sin marcas. El orden es el del juego: detrás de cada cristal está la tienda que dice el rótulo.
Deja `rotulo_N.srgb.png`; texturas.py los pasa a KTX2.
"""
import subprocess, sys
from pathlib import Path

FONTS = "/usr/share/fonts/noto/"
SERIF, SANS, ITALIC = FONTS + "NotoSerif-Bold.ttf", FONTS + "NotoSans-Bold.ttf", FONTS + "NotoSerifDisplay-BoldItalic.ttf"
CREAM, GOLD, WHITE = "0xF1E7CF", "0xD9B66A", "0xF5F5F2"
SHOPS = [("Café de la Plaza", ITALIC, "0x2A1B14", GOLD), ("FARMACIA", SANS, "0x0E5A3A", WHITE), ("Horno y Pastelería", SERIF, "0x6B2A1C", CREAM), ("LIBRERÍA", SERIF, "0x1E3A2C", CREAM),
         ("Óptica", SANS, "0x18324E", WHITE), ("Flores", ITALIC, "0x3C1E3A", CREAM), ("ZAPATERÍA", SANS, "0x22211F", GOLD), ("Ultramarinos", SERIF, "0x7A1F1F", CREAM)]
W, H, T = 1024, 128, 4
out = Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)
for i, (text, font, back, ink) in enumerate(SHOPS):
    draw = (f"drawbox=x={2 * T}:y={2 * T}:w={W - 4 * T}:h={H - 4 * T}:color={ink}@0.75:t={T // 2},"
            f"drawtext=fontfile={font}:text='{text}':fontcolor={ink}:fontsize={int(H * 0.56)}:x=(w-text_w)/2:y=(h-max_glyph_a+max_glyph_d)/2-{H // 40}")
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", f"color={back}:s={W}x{H}", "-frames:v", "1", "-vf", draw, str(out / f"rotulo_{i}.srgb.png")], check=True)
