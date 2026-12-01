"""Draws the app icon from the mockup's title-bar glyph (a rounded square with
four level bars, App.dc.html) and writes app/ui/icons/app-*.png and
app/windows/app.ico. Run: python3 app/windows/make-icon.py (needs Pillow).

The glyph is defined on a 16 x 16 grid: square (1,1)-(15,15) with radius 2,
bars at x = 4.5, 7, 9.5, 12 from y = 6..10, 4.5..11.5, 6.5..9.5, 5.5..10.5,
stroke 1.4 with round caps."""

from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
FILL = (0x1B, 0x1B, 0x1B, 255)
BARS = (0xF3, 0xF3, 0xF3, 255)
BAR_LINES = [(4.5, 6, 10), (7, 4.5, 11.5), (9.5, 6.5, 9.5), (12, 5.5, 10.5)]


def draw(size: int) -> Image.Image:
    ss = 16  # supersampling
    big = size * ss
    unit = big / 16
    img = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([1 * unit, 1 * unit, 15 * unit, 15 * unit], radius=2 * unit, fill=FILL)
    w = 1.4 * unit
    for x, y0, y1 in BAR_LINES:
        d.rectangle([x * unit - w / 2, y0 * unit, x * unit + w / 2, y1 * unit], fill=BARS)
        for y in (y0, y1):
            d.ellipse([x * unit - w / 2, y * unit - w / 2, x * unit + w / 2, y * unit + w / 2], fill=BARS)
    return img.resize((size, size), Image.LANCZOS)


def main() -> None:
    icons = HERE.parent / "ui" / "icons"
    icons.mkdir(parents=True, exist_ok=True)
    for s in (32, 256):
        draw(s).save(icons / f"app-{s}.png")
    sizes = [16, 20, 24, 32, 40, 48, 64, 256]
    imgs = [draw(s) for s in sizes]
    imgs[-1].save(HERE / "app.ico", sizes=[(s, s) for s in sizes], append_images=imgs[:-1])


if __name__ == "__main__":
    main()
