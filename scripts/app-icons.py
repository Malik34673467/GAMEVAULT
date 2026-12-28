#!/usr/bin/env python3
"""Draws the coloured vault logos for Settings -> Appearance -> App icon.

Needs rsvg-convert and Pillow. Writes src-tauri/icons/colors/<name>.ico (window, taskbar,
shortcuts) and <name>.png (tray). The same colours are in src/lib/logo.ts.
"""
import io
import pathlib
import struct
import subprocess

from PIL import Image

OUT = pathlib.Path(__file__).resolve().parent.parent / "src-tauri" / "icons" / "colors"
# name: ring light, ring dark, ticks, background top, background bottom, dial, inner ring, spokes
DARK = ("#22232c", "#111217", "#1b1a24", "#2c2a3b", "#ffffff")
COLORS = {
    "violet": ("#B8A2FF", "#6A47F0", "#8B6CFF", *DARK),
    "blue": ("#A6CBFF", "#2C66F5", "#5B8CFF", *DARK),
    "cyan": ("#9AF3EC", "#0FA39C", "#2EC4B6", *DARK),
    "green": ("#A5F2CB", "#159F63", "#3ECF8E", *DARK),
    "gold": ("#FFE7A8", "#D68F08", "#F5B547", *DARK),
    "orange": ("#FFC9AE", "#EE5A24", "#FF7A59", *DARK),
    "red": ("#FFB0B2", "#CF2229", "#F2555A", *DARK),
    "pink": ("#FFC3EE", "#CC36AB", "#E86BD0", *DARK),
    "dark": ("#C3C7D3", "#565B69", "#8A90A0", "#1b1c21", "#08080a", "#101115", "#26282f", "#ffffff"),
    "light": ("#B8A2FF", "#6A47F0", "#8B6CFF", "#ffffff", "#dfe1ea", "#ffffff", "#e3e0f2", "#2a2838"),
}


def svg(c, small):
    light, dark, tick, top, bottom, dial, inner, spoke = c
    # Tiny sizes: thicker lines and no details, so the logo stays readable.
    ring, spokes, knob, hub = (40, 34, 0, 46) if small else (28, 22, 18, 34)
    ticks = "" if small else f'''<g fill="{tick}">
    <rect x="248" y="70" width="16" height="30" rx="6"/><rect x="248" y="412" width="16" height="30" rx="6"/>
    <rect x="70" y="248" width="30" height="16" rx="6"/><rect x="412" y="248" width="30" height="16" rx="6"/></g>
    <circle cx="256" cy="256" r="112" fill="none" stroke="{inner}" stroke-width="10"/>'''
    r = 178 if small else 168
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient>
    <linearGradient id="ring" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{light}"/><stop offset="1" stop-color="{dark}"/></linearGradient></defs>
    <rect width="512" height="512" rx="116" fill="url(#bg)"/>
    <circle cx="256" cy="256" r="{r}" fill="{dial}" stroke="url(#ring)" stroke-width="{ring}"/>{ticks}
    <g stroke="{spoke}" stroke-width="{spokes}" stroke-linecap="round"><line x1="256" y1="256" x2="256.01" y2="160"/>
    <line x1="256" y1="256" x2="339" y2="304"/><line x1="256" y1="256" x2="173" y2="304"/></g>
    {f'<g fill="{spoke}"><circle cx="256" cy="160" r="{knob}"/><circle cx="339" cy="304" r="{knob}"/><circle cx="173" cy="304" r="{knob}"/></g>' if knob else ""}
    <circle cx="256" cy="256" r="{hub}" fill="url(#ring)" stroke="{spoke}" stroke-width="8"/></svg>'''


def render(c, size):
    data = svg(c, size <= 24).encode()
    png = subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size)], input=data, stdout=subprocess.PIPE, check=True).stdout
    return png, Image.open(io.BytesIO(png)).convert("RGBA")


def bmp_entry(img):
    """32-bit bitmap the way .ico wants it: double height, bottom-up, empty mask."""
    w, h = img.size
    px = img.tobytes("raw", "BGRA", 0, -1)
    mask = b"\0" * (((w + 31) // 32) * 4 * h)
    return struct.pack("<IiiHHIIiiII", 40, w, h * 2, 1, 32, 0, len(px) + len(mask), 0, 0, 0, 0) + px + mask


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name, c in COLORS.items():
        parts = []
        for size in (16, 20, 24, 32, 40, 48, 64, 256):
            png, img = render(c, size)
            parts.append((size, png if size >= 64 else bmp_entry(img)))
        head = struct.pack("<HHH", 0, 1, len(parts))
        offset = len(head) + 16 * len(parts)
        entries = b""
        for size, data in parts:
            entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
            offset += len(data)
        (OUT / f"{name}.ico").write_bytes(head + entries + b"".join(d for _, d in parts))
        (OUT / f"{name}.png").write_bytes(render(c, 32)[0])
        print(name, (OUT / f"{name}.ico").stat().st_size)


if __name__ == "__main__":
    main()
