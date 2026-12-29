#!/usr/bin/env python3
"""Build TinyCJK v3 (TCJ3) JP and SC+TC+JP models. Same encoding as build_model_v3.py."""
import gzip
import json
import math
import os
import struct
import time
from fontTools.ttLib import TTCollection
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.cu2quPen import Cu2QuPen

ROOT = "/workspace/tiny-cjk-v3"
OUT = os.path.join(ROOT, "release")
HERE = os.path.join(ROOT, "models-jp-cjk")
TTC = "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"

GRID = 200
GRID_SCALE = 5
MAX_ERR = 3.0
COL_TOL = 2.5

ttc = TTCollection(TTC)
FACES = {
    "JP": ttc.fonts[0],  # NotoSansCJKjp-Regular
    "SC": ttc.fonts[2],  # NotoSansCJKsc-Regular
    "TC": ttc.fonts[3],  # NotoSansCJKtc-Regular
}
for k, f in FACES.items():
    assert f["name"].getDebugName(6) == {"JP": "NotoSansCJKjp-Regular", "SC": "NotoSansCJKsc-Regular", "TC": "NotoSansCJKtc-Regular"}[k]
    assert f["head"].unitsPerEm == 1000

CMAP = {k: f.getBestCmap() for k, f in FACES.items()}
HMTX = {k: f["hmtx"] for k, f in FACES.items()}
GSET = {k: f.getGlyphSet() for k, f in FACES.items()}


def decode_cps(path):
    d = open(path, "rb").read()
    h = struct.unpack("<4sHIIIIIIIII", d[:42])
    assert h[0] == b"TCJ3"
    n = h[2]
    prev = 0
    i = 42
    cps = []
    for _ in range(n):
        v = 0
        sh = 0
        while True:
            b = d[i]
            i += 1
            v |= (b & 0x7F) << sh
            if b < 0x80:
                break
            sh += 7
        prev += v
        cps.append(prev)
    return cps


def gb2312_set():
    s = set()
    for row in range(0xB0, 0xF8):
        for col in range(0xA1, 0xFF):
            try:
                ch = bytes([row, col]).decode("gb2312")
                if not (row == 0xD7 and col >= 0xFA):
                    s.add(ord(ch))
            except UnicodeDecodeError:
                pass
    return s


def big5_level1():
    s = set()
    for hi in range(0xA4, 0xC7):
        for lo in list(range(0x40, 0x7F)) + list(range(0xA1, 0xFF)):
            if hi == 0xC6 and lo > 0x7E:
                continue
            try:
                s.add(ord(bytes([hi, lo]).decode("big5")))
            except UnicodeDecodeError:
                pass
    return s


def jis_rows(kus):
    s = set()
    for ku in kus:
        for ten in range(1, 95):
            try:
                s.add(ord(bytes([ku + 0xA0, ten + 0xA0]).decode("euc_jp")))
            except UnicodeDecodeError:
                pass
    return s


def extract_contours(face, cp):
    cmap = CMAP[face]
    gname = cmap[cp]
    adv, _ = HMTX[face][gname]
    pen = TTGlyphPen(GSET[face])
    GSET[face][gname].draw(Cu2QuPen(pen, max_err=MAX_ERR, reverse_direction=True))
    g = pen.glyph()
    if g.numberOfContours <= 0:
        return (adv, [])
    coords = list(g.coordinates)
    flags = list(g.flags)
    contours = []
    start = 0
    for end in g.endPtsOfContours:
        contours.append([(coords[i][0], coords[i][1], flags[i] & 1) for i in range(start, end + 1)])
        start = end + 1
    return (adv, contours)


def simplify_and_quantize(contours):
    scale = GRID / 1000.0
    out = []
    for pts in contours:
        q = [(int(round(x * scale)), int(round(y * scale)), on) for (x, y, on) in pts]
        dedup = []
        for p in q:
            if not dedup or (dedup[-1][0] != p[0] or dedup[-1][1] != p[1]):
                dedup.append(p)
        if len(dedup) > 1 and dedup[0][0] == dedup[-1][0] and dedup[0][1] == dedup[-1][1]:
            dedup.pop()
        if len(dedup) < 2:
            continue
        n = len(dedup)
        keep = []
        for i in range(n):
            p0, p1, p2 = dedup[(i - 1) % n], dedup[i], dedup[(i + 1) % n]
            if p1[2] == 1 and p0[2] == 0 and p2[2] == 0:
                if abs(p1[0] - (p0[0] + p2[0]) / 2.0) <= 0.51 and abs(p1[1] - (p0[1] + p2[1]) / 2.0) <= 0.51:
                    continue
            keep.append(p1)
        if len(keep) < 2:
            continue
        tol_q = COL_TOL * scale
        changed = True
        while changed and len(keep) > 3:
            changed = False
            nk = []
            m = len(keep)
            for i in range(m):
                p0, p1, p2 = keep[(i - 1) % m], keep[i], keep[(i + 1) % m]
                if p0[2] == 1 and p1[2] == 1 and p2[2] == 1:
                    dx, dy = p2[0] - p0[0], p2[1] - p0[1]
                    seg = math.hypot(dx, dy)
                    if seg > 1e-6 and abs(dx * (p1[1] - p0[1]) - dy * (p1[0] - p0[0])) / seg <= tol_q:
                        changed = True
                        continue
                nk.append(p1)
            keep = nk
        if len(keep) >= 2:
            out.append(keep)
    return out


def put_s8(buf, v):
    if -127 <= v <= 127:
        buf.append(v & 0xFF)
    else:
        buf.append(0x80)
        buf.extend(struct.pack("<h", v))


def encode_model(items):
    """items: list of (cp, face) sorted by cp ascending, unique."""
    cps = bytearray()
    advs = bytearray()
    meta = bytearray()
    sx_s = bytearray()
    sy_s = bytearray()
    fl_s = bytearray()
    dx_s = bytearray()
    dy_s = bytearray()
    prev_cp = 0
    total_contours = 0
    total_pts = 0
    max_contours = 0
    max_pts_contour = 0
    max_adv = 0
    coord_extreme = 0
    empty = []

    for cp, face in items:
        adv, raw_cs = extract_contours(face, cp)
        cs = simplify_and_quantize(raw_cs)
        if not cs and cp != 0x20:
            empty.append(cp)
        dcp = cp - prev_cp
        assert dcp > 0 or (prev_cp == 0 and cp == 0)
        prev_cp = cp
        while dcp >= 0x80:
            cps.append((dcp & 0x7F) | 0x80)
            dcp >>= 7
        cps.append(dcp)

        adv_q = int(round(adv / GRID_SCALE))
        if adv_q > 255 or adv_q < 0:
            raise RuntimeError(f"advance out of u8 range for U+{cp:04X}: {adv}")
        advs.append(adv_q)
        max_adv = max(max_adv, adv)

        assert len(cs) < 256, f"Too many contours for U+{cp:04X}: {len(cs)}"
        meta.append(len(cs))
        total_contours += len(cs)
        max_contours = max(max_contours, len(cs))

        prev_x, prev_y = 0, 0
        for pts in cs:
            n = len(pts)
            total_pts += n
            max_pts_contour = max(max_pts_contour, n)
            if n < 255:
                meta.append(n)
            else:
                meta.append(255)
                meta.extend(struct.pack("<H", n))
            x0, y0, on0 = pts[0]
            coord_extreme = max(coord_extreme, abs(x0), abs(y0))
            put_s8(sx_s, x0 - prev_x)
            put_s8(sy_s, y0 - prev_y)
            prev_x, prev_y = x0, y0
            fl_s.append(1 if on0 else 0)
            px, py = x0, y0
            for x, y, on in pts[1:]:
                dx = x - px
                dy = y - py
                px, py = x, y
                coord_extreme = max(coord_extreme, abs(x), abs(y))
                fl_s.append((1 if on else 0) | (2 if dx != 0 else 0) | (4 if dy != 0 else 0))
                if dx != 0:
                    put_s8(dx_s, dx)
                if dy != 0:
                    put_s8(dy_s, dy)

    # i16 coordinate after * grid_scale must fit
    assert coord_extreme * GRID_SCALE <= 32767, coord_extreme

    header = struct.pack(
        "<4sHIIIIIIIII",
        b"TCJ3",
        GRID_SCALE,
        len(items),
        len(cps),
        len(advs),
        len(meta),
        len(sx_s),
        len(sy_s),
        len(fl_s),
        len(dx_s),
        len(dy_s),
    )
    assert len(header) == 42
    raw = header + bytes(cps) + bytes(advs) + bytes(meta) + bytes(sx_s) + bytes(sy_s) + bytes(fl_s) + bytes(dx_s) + bytes(dy_s)
    gz = gzip.compress(raw, compresslevel=9, mtime=0)
    stats = {
        "glyphs": len(items),
        "contours": total_contours,
        "points": total_pts,
        "max_contours": max_contours,
        "max_pts_contour": max_pts_contour,
        "max_adv": max_adv,
        "coord_extreme_grid": coord_extreme,
        "empty_nonspace": [f"U+{c:04X}" for c in empty],
        "raw": len(raw),
        "gz": len(gz),
    }
    return raw, gz, stats


def is_kana(cp):
    return (0x3040 <= cp <= 0x30FF) or (0xFF61 <= cp <= 0xFF9F)


def main():
    t0 = time.time()
    sc_model = set(decode_cps(os.path.join(ROOT, "tiny_cjk_model.bin")))
    assert len(sc_model) == 7062
    gb = gb2312_set()
    b5 = big5_level1()
    jis_kanji = jis_rows(range(16, 85))
    jis_sym = jis_rows([1, 2, 3])
    joyo = set(ord(c) for c in open(os.path.join(HERE, "joyo2010.txt"), encoding="utf-8").read())
    assert len(joyo) == 2136, len(joyo)
    assert len(gb) == 6763
    assert len(b5) == 5401
    assert len(jis_kanji) == 6355

    ascii_cps = set(range(0x20, 0x7F))
    hira = set(range(0x3041, 0x3097)) | set(range(0x3099, 0x30A0))
    kata = set(range(0x30A0, 0x3100))
    half = set(range(0xFF61, 0xFFA0))
    fullwidth_ascii = set(range(0xFF01, 0xFF5F))
    jp_punct_extra = set(ord(c) for c in "、。・「」『』【】（）〔〕《》〈〉！？：；～—…ー々〆〇￥〜‐―∥※〒〃゛゜ゝゞヽヾ")

    # Taiwan / Hong Kong high-frequency punctuation not necessarily in the SC model
    tw_punct = set(ord(c) for c in "︰‥﹐､﹒﹔﹕﹖﹗︱﹏〝〞‵′〃–—")

    jp_cmap = set(CMAP["JP"])
    jp_wanted = ascii_cps | jis_sym | jp_punct_extra | hira | kata | half | fullwidth_ascii | jis_kanji | joyo
    jp_missing = sorted(cp for cp in jp_wanted if cp not in jp_cmap)
    jp_set = sorted(cp for cp in jp_wanted if cp in jp_cmap)
    jp_items = [(cp, "JP") for cp in jp_set]

    # Merged union
    union = set(sc_model) | b5 | tw_punct | set(jp_set)
    # face selection
    assign = {}
    reasons = {"JP": 0, "TC": 0, "SC": 0, "fallback": 0}
    fallback_log = []
    for cp in sorted(union):
        chosen = None
        if is_kana(cp):
            chosen = "JP"
        elif cp in b5 and cp not in gb:
            chosen = "TC"
        elif cp in sc_model or cp in gb or cp in ascii_cps:
            chosen = "SC"
        elif cp in jp_set and cp not in sc_model and cp not in b5:
            # JP-specific (not in SC model, not in Big5 L1)
            chosen = "JP"
        else:
            # remaining shared punctuation / symbols: prefer SC
            chosen = "SC"
        order = [chosen] + [f for f in ("SC", "TC", "JP") if f != chosen]
        picked = None
        for f in order:
            if cp in CMAP[f]:
                picked = f
                break
        if picked is None:
            fallback_log.append(cp)
            continue
        if picked != chosen:
            reasons["fallback"] += 1
            fallback_log.append((cp, chosen, picked))
        assign[cp] = picked
        reasons[picked] += 1

    cjk_items = [(cp, assign[cp]) for cp in sorted(assign)]
    assert [cp for cp, _ in cjk_items] == sorted(set(cp for cp, _ in cjk_items))

    print("JP wanted", len(jp_wanted), "in cmap", len(jp_set), "missing from JP cmap", [hex(c) for c in jp_missing])
    print("joyo missing from JIS kanji", [f"U+{c:04X} {chr(c)}" for c in sorted(joyo - jis_kanji)])
    print("joyo covered by JP set", len(joyo & set(jp_set)), "/", len(joyo))
    print("JIS kanji covered by JP set", len(jis_kanji & set(jp_set)), "/", len(jis_kanji))
    print("merged union", len(union), "assigned", len(cjk_items))
    print("SC model subset of merged", sc_model <= set(assign))
    print("Big5 L1 subset of merged", b5 <= set(assign), "missing", len(b5 - set(assign)))
    print("JP set subset of merged", set(jp_set) <= set(assign))
    print("face counts", reasons, "dropped", fallback_log[:20], "n_dropped_or_fallback", len(fallback_log))
    print("tw punct added beyond SC", "".join(chr(c) for c in sorted(tw_punct - sc_model)))

    os.makedirs(OUT, exist_ok=True)
    results = {}
    for name, items, stem in (
        ("JP", jp_items, "tiny_cjk_model_jp"),
        ("CJK", cjk_items, "tiny_cjk_model_cjk"),
    ):
        t1 = time.time()
        raw, gz, stats = encode_model(items)
        with open(os.path.join(OUT, stem + ".bin"), "wb") as f:
            f.write(raw)
        with open(os.path.join(OUT, stem + ".gz"), "wb") as f:
            f.write(gz)
        stats["build_s"] = round(time.time() - t1, 2)
        results[name] = stats
        print(name, json.dumps(stats, ensure_ascii=False))

    # face assignment dump for audit
    with open(os.path.join(HERE, "cjk_face_assignment.tsv"), "w", encoding="utf-8") as f:
        for cp, face in cjk_items:
            f.write(f"U+{cp:04X}\t{chr(cp)}\t{face}\n")
    meta = {
        "jp_missing_cmap": jp_missing,
        "face_counts": reasons,
        "results": results,
        "elapsed_s": round(time.time() - t0, 2),
    }
    with open(os.path.join(HERE, "build_stats.json"), "w") as f:
        json.dump(meta, f, ensure_ascii=False, indent=2)
    print("done", round(time.time() - t0, 2), "s")


if __name__ == "__main__":
    main()
