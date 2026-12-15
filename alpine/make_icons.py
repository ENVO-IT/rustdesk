#!/usr/bin/env python3
"""Alpine Remote: draws the app icon (viewBox 64x64, ENVO IT green palette) with
Pillow and writes every icon file the Windows and macOS builds use. Run from the repo root in CI
before the build:  pip install pillow && python alpine/make_icons.py
(Drawn in code so the repository holds no binary icon files.)"""
import os, shutil, subprocess, sys, tempfile
from PIL import Image, ImageDraw

S = 1024  # master size
K = S / 64  # viewBox -> pixels
SS = 4  # supersampling for smooth edges


def px(v):
    return v * K * SS


def draw_master():
    W = S * SS
    img = Image.new("RGBA", (W, W), (0, 0, 0, 0))
    # Background: rounded square with a diagonal gradient in ENVO green #63897b -> #365e49.
    grad = Image.new("RGBA", (W, W))
    a, b = (0x63, 0x89, 0x7B), (0x36, 0x5E, 0x49)
    gd = ImageDraw.Draw(grad)
    for i in range(2 * W):
        t = i / (2 * W - 1)
        c = tuple(round(a[j] + (b[j] - a[j]) * t) for j in range(3)) + (255,)
        gd.line([(i, 0), (0, i)], fill=c)  # anti-diagonal lines: colour by x+y
    mask = Image.new("L", (W, W), 0)
    ImageDraw.Draw(mask).rounded_rectangle([px(2), px(2), px(62), px(62)], radius=px(14), fill=255)
    img.paste(grad, (0, 0), mask)
    d = ImageDraw.Draw(img)
    # Screen: dark fill, white mountains, light snow caps (clipped to the screen).
    screen = Image.new("RGBA", (W, W), (0, 0, 0, 0))
    sd = ImageDraw.Draw(screen)
    sd.rectangle([px(12), px(15), px(52), px(40)], fill=(0x24, 0x37, 0x2F, 255))
    sd.polygon([(px(10), px(41)), (px(23), px(24)), (px(30), px(32)), (px(37), px(22)), (px(54), px(41))], fill=(255, 255, 255, 255))
    snow = (0xCF, 0xE5, 0xD4, 255)
    sd.polygon([(px(37), px(22)), (px(41.5), px(28)), (px(39), px(27)), (px(37), px(29.5)), (px(34.6), px(26.6))], fill=snow)
    sd.polygon([(px(23), px(24)), (px(26.4), px(28.4)), (px(24.6), px(27.6)), (px(23), px(29.4)), (px(21.2), px(27.4))], fill=snow)
    smask = Image.new("L", (W, W), 0)
    ImageDraw.Draw(smask).rounded_rectangle([px(12), px(15), px(52), px(40)], radius=px(2.5), fill=255)
    img.paste(screen, (0, 0), smask)
    # Monitor frame and stand.
    d.rounded_rectangle([px(9.5 - 1.5), px(12.5 - 1.5), px(54.5 + 1.5), px(42.5 + 1.5)], radius=px(6), outline=(255, 255, 255, 255), width=round(px(3)))
    w3 = round(px(3))
    d.line([(px(26), px(47.5)), (px(38), px(47.5))], fill="white", width=w3)
    d.line([(px(32), px(43)), (px(32), px(47.5))], fill="white", width=w3)
    for x, y in ((px(26), px(47.5)), (px(38), px(47.5))):
        d.ellipse([x - w3 / 2, y - w3 / 2, x + w3 / 2, y + w3 / 2], fill="white")
    # Online dot.
    r, rr = px(5.5), px(6.5)
    d.ellipse([px(49) - rr, px(15) - rr, px(49) + rr, px(15) + rr], fill=(0x36, 0x5E, 0x49, 255))
    d.ellipse([px(49) - r, px(15) - r, px(49) + r, px(15) + r], fill=(0xA0, 0xCC, 0xAF, 255))
    return img.resize((S, S), Image.LANCZOS)


def save_png(img, path, size):
    os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
    img.resize((size, size), Image.LANCZOS).save(path)
    print("wrote", path)


def save_ico(img, path):
    os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
    img.save(path, sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
    print("wrote", path)


def save_icns(img, path):
    if sys.platform != "darwin" or not shutil.which("iconutil"):
        print("skip", path, "(needs macOS iconutil)")
        return
    with tempfile.TemporaryDirectory() as t:
        iconset = os.path.join(t, "AppIcon.iconset")
        os.makedirs(iconset)
        for s in (16, 32, 128, 256, 512):
            img.resize((s, s), Image.LANCZOS).save(os.path.join(iconset, f"icon_{s}x{s}.png"))
            img.resize((s * 2, s * 2), Image.LANCZOS).save(os.path.join(iconset, f"icon_{s}x{s}@2x.png"))
        subprocess.run(["iconutil", "-c", "icns", iconset, "-o", path], check=True)
    print("wrote", path)


def main():
    img = draw_master()
    save_png(img, "res/icon.png", 512)
    save_png(img, "res/mac-icon.png", 1024)
    save_png(img, "res/32x32.png", 32)
    save_png(img, "res/64x64.png", 64)
    save_png(img, "res/128x128.png", 128)
    save_png(img, "res/128x128@2x.png", 256)
    save_png(img, "flutter/assets/icon.png", 256)
    save_ico(img, "res/icon.ico")
    save_ico(img, "res/tray-icon.ico")
    save_ico(img, "flutter/windows/runner/resources/app_icon.ico")
    save_icns(img, "flutter/macos/Runner/AppIcon.icns")


if __name__ == "__main__":
    main()
