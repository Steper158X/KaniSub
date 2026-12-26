"""What Windows finds in KaniSub.exe: its version details, and its icon in every
size, read out of the program and put in pictures.

    python tools/win/icon.py [dist/KaniSub/KaniSub.exe] [--beside OTHER.ico]

Writes to target/look/icon: `sizes.png` with every size on light and on dark,
`explorer.png` as Windows itself draws it for the file, and with --beside
`small.png`, the small sizes of the program and of another .ico side by side.
"""
import argparse
import ctypes
import io
import pathlib
import struct

import win32api
import win32gui
import win32ui
from PIL import Image, ImageDraw, ImageFont, IcoImagePlugin

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "target" / "look" / "icon"
LIGHT, DARK = (243, 243, 243), (32, 32, 32)
FONT = ImageFont.truetype("segoeui.ttf", 15)


def group(exe):
    """The .ico the program carries as resource 1, put together again."""
    module = win32api.LoadLibraryEx(str(exe), 0, 2)
    try:
        names = win32api.EnumResourceNames(module, 14)
        assert names == [1], f"icons {names}"
        head = win32api.LoadResource(module, 14, 1)
        count = struct.unpack_from("<HHH", head)[2]
        entries, data = b"", b""
        for n in range(count):
            entry, of = struct.unpack_from("<12sH", head, 6 + 14 * n)
            one = win32api.LoadResource(module, 3, of)
            entries += entry + struct.pack("<I", 6 + 16 * count + len(data))
            data += one
        assert len(win32api.EnumResourceNames(module, 3)) == count, "pictures of another icon"
        return head[:6] + entries + data
    finally:
        win32api.FreeLibrary(module)


def pictures(ico):
    """Each as it is stored: Pillow alone would leave the choice to itself."""
    image = IcoImagePlugin.IcoFile(io.BytesIO(ico))
    return {size[0]: image.getimage(size).convert("RGBA") for size in sorted(image.sizes())}


def details(exe):
    language, page = win32api.GetFileVersionInfo(str(exe), "\\VarFileInfo\\Translation")[0]
    fixed = win32api.GetFileVersionInfo(str(exe), "\\")
    out = {name: win32api.GetFileVersionInfo(str(exe), f"\\StringFileInfo\\{language:04X}{page:04X}\\{name}")
           for name in ("ProductName", "FileDescription", "FileVersion", "ProductVersion", "LegalCopyright", "InternalName", "OriginalFilename", "CompanyName")}
    high, low = fixed["FileVersionMS"], fixed["FileVersionLS"]
    return out | {"numbers": f"{high >> 16}.{high & 0xFFFF}.{low >> 16}.{low & 0xFFFF}"}


def drawn(handle, side, ground):
    """The icon, drawn by Windows."""
    screen = win32gui.GetDC(0)
    source = win32ui.CreateDCFromHandle(screen)
    memory, bitmap = source.CreateCompatibleDC(), win32ui.CreateBitmap()
    bitmap.CreateCompatibleBitmap(source, side, side)
    memory.SelectObject(bitmap)
    memory.FillSolidRect((0, 0, side, side), win32api.RGB(*ground))
    win32gui.DrawIconEx(memory.GetSafeHdc(), 0, 0, handle, side, side, 0, 0, 3)
    image = Image.frombuffer("RGB", (side, side), bitmap.GetBitmapBits(True), "raw", "BGRX", 0, 1)
    win32gui.DeleteObject(bitmap.GetHandle())
    memory.DeleteDC(), source.DeleteDC(), win32gui.ReleaseDC(0, screen)
    return image


def extracted(exe, side, ground):
    """As Explorer asks for the icon of a file."""
    handle = ctypes.c_void_p()
    got = ctypes.windll.user32.PrivateExtractIconsW(str(exe), 0, side, side, ctypes.byref(handle), None, 1, 0)
    assert got == 1 and handle.value, f"no icon of {side}"
    image = drawn(handle.value, side, ground)
    win32gui.DestroyIcon(handle.value)
    return image


def sheet(rows, name):
    """Rows of (label, pictures): each at its own size, and enlarged when it is small, on light and on dark."""
    def cells(images):
        for image, label in images:
            zoom = max(1, 160 // image.width)
            yield image, zoom, label
    wide = max(sum(max(i.width * z, 60) + 24 for i, z, _ in cells(images)) for _, images in rows) + 24
    high = [max(i.height * z for i, z, _ in cells(images)) + 80 for _, images in rows]
    whole = Image.new("RGB", (wide, 2 * sum(high)))
    draw, y = ImageDraw.Draw(whole), 0
    for ground, ink in ((LIGHT, (20, 20, 20)), (DARK, (235, 235, 235))):
        for (label, images), tall in zip(rows, high):
            draw.rectangle((0, y, wide, y + tall), fill=ground)
            draw.text((24, y + 8), label, ink, FONT)
            x = 24
            for image, zoom, words in cells(images):
                big = image.resize((image.width * zoom, image.height * zoom), Image.NEAREST)
                whole.paste(big, (x, y + 34), big)
                draw.text((x, y + 38 + big.height), words + (f" x{zoom}" if zoom > 1 else ""), ink, FONT)
                x += max(big.width, 60) + 24
            y += tall
    whole.save(OUT / name)
    print(OUT / name)


def main():
    ask = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ask.add_argument("exe", nargs="?", type=pathlib.Path, default=ROOT / "dist/KaniSub/KaniSub.exe")
    ask.add_argument("--beside", type=pathlib.Path)
    args = ask.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    exe = args.exe.resolve()
    for name, value in details(exe).items():
        print(f"{name}: {value}")
    ico = group(exe)
    same = ico == (ROOT / "crates/kanisub-ui/assets/logo/kanisub.ico").read_bytes()
    all_of_them = pictures(ico)
    print(f"icon: {list(all_of_them)}, {'the one' if same else 'NOT the one'} of the repository")
    for side, image in all_of_them.items():
        corners = [image.getpixel(at)[3] for at in ((0, 0), (side - 1, 0), (0, side - 1), (side - 1, side - 1))]
        assert corners == [0] * 4, f"corners of {side}: {corners}"
    small = [(image, f"{side}") for side, image in all_of_them.items() if side <= 64]
    large = [(image, f"{side}") for side, image in all_of_them.items() if side > 64]
    plain = [(image, f"{side}, as it is") for side, image in all_of_them.items() if side <= 64]
    sheet([("KaniSub.exe, enlarged", small), ("As they are", large)], "sizes.png")
    # Both at their own size, in one strip.
    strip = Image.new("RGB", (560, 160), LIGHT)
    strip.paste(DARK, (0, 80, 560, 160))
    for y in (8, 88):
        x = 16
        for image, _ in plain:
            strip.paste(image, (x, y), image)
            x += image.width + 24
    strip.save(OUT / "sizes-1x.png")
    by_windows = Image.new("RGB", (900, 560), LIGHT)
    by_windows.paste(DARK, (0, 280, 900, 560))
    for y, ground in ((12, LIGHT), (292, DARK)):
        x = 16
        for side in (16, 20, 24, 32, 40, 48, 64, 96, 256):
            by_windows.paste(extracted(exe, side, ground), (x, y))
            x += side + 20
    by_windows.save(OUT / "explorer.png")
    if args.beside:
        other = pictures(args.beside.read_bytes())
        sheet([(label, [(of[side], f"{side}") for side in (16, 20, 24, 32)]) for label, of in
               (("Now: the whole drawing at every size", all_of_them), ("The plain K up to 24, the whole drawing from 32", other))], "small.png")


if __name__ == "__main__":
    main()
