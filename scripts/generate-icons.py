"""Generate crisp Pattu-Orbit app icons (PNG, multi-res ICO, and NSIS BMPs) without external dependencies."""

import math
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ICONS_DIR = os.path.join(ROOT, "src-tauri", "icons")
NSIS_DIR = os.path.join(ROOT, "src-tauri", "nsis")


def _png_chunk(tag: bytes, data: bytes) -> bytes:
    crc = zlib.crc32(tag + data) & 0xFFFFFFFF
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)


def encode_png(width: int, height: int, rgba: bytearray) -> bytes:
    raw = bytearray()
    stride = width * 4
    for y in range(height):
        raw.append(0)  # filter type 0
        start = y * stride
        raw.extend(rgba[start : start + stride])
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    idat = zlib.compress(bytes(raw), level=9)
    return (
        b"\x89PNG\r\n\x1a\n"
        + _png_chunk(b"IHDR", ihdr)
        + _png_chunk(b"IDAT", idat)
        + _png_chunk(b"IEND", b"")
    )


def encode_bmp_24(width: int, height: int, rgba: bytearray) -> bytes:
    # Top-down 24-bit BMP (negative height) or bottom-up 24-bit BMP (NSIS expects standard bottom-up 24-bit BMP)
    row_bytes = (width * 3 + 3) & ~3
    pixel_size = row_bytes * height
    file_size = 54 + pixel_size
    header = struct.pack("<2sIHHI", b"BM", file_size, 0, 0, 54)
    dib = struct.pack("<IIIHHIIIIII", 40, width, height, 1, 24, 0, pixel_size, 2835, 2835, 0, 0)
    pixels = bytearray()
    for y in range(height - 1, -1, -1):
        row = bytearray()
        for x in range(width):
            idx = (y * width + x) * 4
            r, g, b, a = rgba[idx], rgba[idx + 1], rgba[idx + 2], rgba[idx + 3]
            # Blend onto dark slate #0f172a
            bg_r, bg_g, bg_b = 15, 23, 42
            alpha = a / 255.0
            or_r = int(r * alpha + bg_r * (1.0 - alpha))
            or_g = int(g * alpha + bg_g * (1.0 - alpha))
            or_b = int(b * alpha + bg_b * (1.0 - alpha))
            row.extend((or_b, or_g, or_r))
        while len(row) < row_bytes:
            row.append(0)
        pixels.extend(row)
    return header + dib + bytes(pixels)


def encode_ico(images: list[tuple[int, bytes]]) -> bytes:
    count = len(images)
    out = bytearray(struct.pack("<HHH", 0, 1, count))
    offset = 6 + count * 16
    blobs = bytearray()
    for size, png_bytes in images:
        dim = 0 if size >= 256 else size
        out.extend(struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png_bytes), offset))
        blobs.extend(png_bytes)
        offset += len(png_bytes)
    return bytes(out) + bytes(blobs)


def _blend(buf: bytearray, width: int, x: int, y: int, r: int, g: int, b: int, a: float) -> None:
    if x < 0 or y < 0 or x >= width or a <= 0.0:
        return
    idx = (y * width + x) * 4
    if idx + 3 >= len(buf):
        return
    src_a = min(1.0, max(0.0, a))
    dst_a = buf[idx + 3] / 255.0
    out_a = src_a + dst_a * (1.0 - src_a)
    if out_a <= 1e-6:
        return
    buf[idx] = int((r * src_a + buf[idx] * dst_a * (1.0 - src_a)) / out_a)
    buf[idx + 1] = int((g * src_a + buf[idx + 1] * dst_a * (1.0 - src_a)) / out_a)
    buf[idx + 2] = int((b * src_a + buf[idx + 2] * dst_a * (1.0 - src_a)) / out_a)
    buf[idx + 3] = int(out_a * 255)


def render_orbit_icon(size: int) -> bytearray:
    buf = bytearray(size * size * 4)
    cx = (size - 1) / 2.0
    cy = (size - 1) / 2.0
    radius = size * 0.44
    corner_r = size * 0.22

    # Rounded dark-glass badge background
    half = size * 0.46
    for y in range(size):
        for x in range(size):
            dx = max(0.0, abs(x - cx) - (half - corner_r))
            dy = max(0.0, abs(y - cy) - (half - corner_r))
            dist = math.hypot(dx, dy) - corner_r
            if dist <= 1.0:
                aa = max(0.0, min(1.0, 0.8 - dist))
                t = ((x / size) + (y / size)) * 0.5
                r = int(15 + 16 * t)
                g = int(23 + 28 * t)
                b = int(42 + 44 * t)
                _blend(buf, size, x, y, r, g, b, aa * 0.98)

    # Subtle glass border
    for y in range(size):
        for x in range(size):
            dx = max(0.0, abs(x - cx) - (half - corner_r))
            dy = max(0.0, abs(y - cy) - (half - corner_r))
            dist = abs(math.hypot(dx, dy) - corner_r)
            if dist <= 1.2:
                aa = max(0.0, 1.0 - dist / 1.2) * 0.35
                _blend(buf, size, x, y, 148, 210, 255, aa)

    # Tilted orbital ring
    rx = radius * 0.86
    ry = radius * 0.38
    angle = -0.52
    ca, sa = math.cos(angle), math.sin(angle)
    ring_thick = max(1.2, size * 0.042)
    for y in range(size):
        for x in range(size):
            px = x - cx
            py = y - cy
            ux = px * ca + py * sa
            uy = -px * sa + py * ca
            norm = math.hypot(ux / rx, uy / ry)
            dist = abs(norm - 1.0) * min(rx, ry)
            if dist <= ring_thick:
                aa = max(0.0, 1.0 - dist / ring_thick)
                _blend(buf, size, x, y, 56, 189, 248, aa * 0.92)

    # Central floating core sphere
    core_r = radius * 0.34
    for y in range(size):
        for x in range(size):
            d = math.hypot(x - cx, y - cy)
            if d <= core_r + 1.0:
                aa = max(0.0, min(1.0, core_r + 0.5 - d))
                hl = max(0.0, 1.0 - math.hypot(x - (cx - core_r * 0.3), y - (cy - core_r * 0.3)) / (core_r * 1.4))
                r = int(59 + 130 * hl)
                g = int(130 + 95 * hl)
                b = int(246 + 9 * hl)
                _blend(buf, size, x, y, r, g, b, aa)

    # Orbiting satellite window node
    sat_x = cx + rx * 0.82 * ca - (-ry * 0.3) * sa
    sat_y = cy + rx * 0.82 * sa + (-ry * 0.3) * ca
    sat_r = max(2.0, radius * 0.14)
    for y in range(size):
        for x in range(size):
            d = math.hypot(x - sat_x, y - sat_y)
            if d <= sat_r + 1.0:
                aa = max(0.0, min(1.0, sat_r + 0.5 - d))
                _blend(buf, size, x, y, 165, 243, 252, aa)

    return buf


def render_banner_bmp(width: int, height: int) -> bytearray:
    buf = bytearray(width * height * 4)
    for y in range(height):
        for x in range(width):
            idx = (y * width + x) * 4
            tx = x / max(1, width - 1)
            ty = y / max(1, height - 1)
            buf[idx] = int(14 + 18 * tx)
            buf[idx + 1] = int(22 + 32 * ty)
            buf[idx + 2] = int(42 + 48 * tx)
            buf[idx + 3] = 255
    icon_sz = min(width, height) - 12
    if icon_sz >= 24:
        icon = render_orbit_icon(icon_sz)
        ox = 10 if width > height else (width - icon_sz) // 2
        oy = (height - icon_sz) // 2
        for iy in range(icon_sz):
            for ix in range(icon_sz):
                sidx = (iy * icon_sz + ix) * 4
                _blend(buf, width, ox + ix, oy + iy, icon[sidx], icon[sidx + 1], icon[sidx + 2], icon[sidx + 3] / 255.0)
    return buf


def main() -> None:
    os.makedirs(ICONS_DIR, exist_ok=True)
    os.makedirs(NSIS_DIR, exist_ok=True)

    sizes = [32, 64, 128, 256, 512]
    png_map: dict[int, bytes] = {}
    for s in sizes:
        rgba = render_orbit_icon(s)
        png_map[s] = encode_png(s, s, rgba)

    with open(os.path.join(ICONS_DIR, "32x32.png"), "wb") as f:
        f.write(png_map[32])
    with open(os.path.join(ICONS_DIR, "128x128.png"), "wb") as f:
        f.write(png_map[128])
    with open(os.path.join(ICONS_DIR, "128x128@2x.png"), "wb") as f:
        f.write(png_map[256])
    with open(os.path.join(ICONS_DIR, "icon.png"), "wb") as f:
        f.write(png_map[512])

    ico_bytes = encode_ico([(s, png_map[s]) for s in [32, 64, 128, 256]])
    with open(os.path.join(ICONS_DIR, "icon.ico"), "wb") as f:
        f.write(ico_bytes)

    header_bmp = encode_bmp_24(150, 57, render_banner_bmp(150, 57))
    with open(os.path.join(NSIS_DIR, "header.bmp"), "wb") as f:
        f.write(header_bmp)

    sidebar_bmp = encode_bmp_24(164, 314, render_banner_bmp(164, 314))
    with open(os.path.join(NSIS_DIR, "sidebar.bmp"), "wb") as f:
        f.write(sidebar_bmp)

    print("Generated icons and NSIS BMPs successfully.")


if __name__ == "__main__":
    main()
