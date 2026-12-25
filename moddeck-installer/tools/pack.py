"""Builds everything in assets/ from the site and the recorded frames.
Usage: python3 pack.py <site-dir> <frames-dir> <assets-dir> film|look
Needs: pillow numpy fonttools brotli uharfbuzz (build-time only, the program itself has no dependencies)."""
import glob, io, os, struct, sys
from concurrent.futures import ProcessPoolExecutor
import numpy as np
from PIL import Image

site, frames_dir, out, what = sys.argv[1:5]
CLIPS = ['app', '0', '1', '2', '3', '4', '5', '6']
T, FPS = 16, 30


def rects(mask):
    """Greedy cover of a tile mask with rectangles."""
    m = mask.copy()
    found = []
    while m.any():
        y, x = np.argwhere(m)[0]
        w = 1
        while x + w < m.shape[1] and m[y, x + w]:
            w += 1
        h = 1
        while y + h < m.shape[0] and m[y + h, x:x + w].all():
            h += 1
        m[y:y + h, x:x + w] = False
        found.append([x, y, x + w, y + h])
    # A JPEG header costs about 600 bytes, so merge neighbours when little is wasted.
    merged = True
    while merged:
        merged = False
        for i in range(len(found)):
            for j in range(i + 1, len(found)):
                a, b = found[i], found[j]
                u = [min(a[0], b[0]), min(a[1], b[1]), max(a[2], b[2]), max(a[3], b[3])]
                area = lambda r: (r[2] - r[0]) * (r[3] - r[1])
                if area(u) <= area(a) + area(b) + 10:
                    found[i] = u
                    del found[j]
                    merged = True
                    break
            if merged:
                break
    return found


def jpeg(im, moving):
    b = io.BytesIO()
    im.save(b, 'JPEG', quality=68 if moving else 90, subsampling=2 if moving else 0, optimize=True)
    return b.getvalue()


def encode(clip):
    files = sorted(glob.glob(f'{frames_dir}/{clip}/*.png'))
    images = [Image.open(f).convert('RGB') for f in files]
    w, h = images[0].size
    tw, th = -(-w // T), -(-h // T)

    def changed(a, b):
        d = (np.abs(a.astype(np.int16) - b) > 1).any(axis=2)
        d = np.pad(d, ((0, th * T - h), (0, tw * T - w)))
        return d.reshape(th, T, tw, T).any(axis=(1, 3))

    arrays = [np.asarray(i) for i in images]
    # What the viewer has: the source each tile was last coded from, and whether that was a cheap copy.
    # Comparing with this rather than with the previous frame keeps slow fades from drifting.
    seen = np.full_like(arrays[0], 255) - arrays[0]
    cheap = np.zeros((th, tw), bool)
    data = b''
    for n, im in enumerate(images):
        # A tile that changes again on the next frame is only seen for 33 ms: code it cheaply,
        # then once more in full quality as soon as it settles.
        later = changed(arrays[n], arrays[n + 1]) if n + 1 < len(images) else np.zeros((th, tw), bool)
        now = np.ones((th, tw), bool) if n == 0 else changed(seen, arrays[n])
        low, high = now & later, (now | cheap) & ~later
        parts = [(r, True) for r in rects(low)] + [(r, False) for r in rects(high)]
        # The rectangles may cover a little more than asked, so track what they really paint.
        data += struct.pack('<H', len(parts))
        for (x0, y0, x1, y1), moving in parts:
            box = (x0 * T, y0 * T, min(x1 * T, w), min(y1 * T, h))
            j = jpeg(im.crop(box), moving)
            data += struct.pack('<HHHHI', box[0], box[1], box[2] - box[0], box[3] - box[1], len(j)) + j
            seen[box[1]:box[3], box[0]:box[2]] = arrays[n][box[1]:box[3], box[0]:box[2]]
            cheap[y0:y1, x0:x1] = moving
    return w, h, len(images), data


def film():
    with ProcessPoolExecutor(4) as pool:
        done = list(pool.map(encode, CLIPS))
    w, h = done[0][:2]
    with open(f'{out}/film.bin', 'wb') as f:
        f.write(struct.pack('<4sHHHH', b'MDF1', w, h, FPS, len(done)))
        for _, _, n, data in done:
            f.write(struct.pack('<II', n, len(data)))
        for *_, data in done:
            f.write(data)
    print('film', [(c, d[2], len(d[3]) // 1024) for c, d in zip(CLIPS, done)], os.path.getsize(f'{out}/film.bin') // 1024, 'KB')


def fonts():
    import uharfbuzz as hb
    from fontTools.ttLib import TTFont, newTable
    from fontTools.ttLib.tables._k_e_r_n import KernTable_format_0
    from fontTools.varLib.instancer import instantiateVariableFont
    for name, weight in (('regular', 430), ('medium', 540), ('bold', 620)):
        f = TTFont(f'{site}/assets/fonts/hanken.woff2')
        instantiateVariableFont(f, {'wght': weight}, inplace=True)
        f.flavor = None
        b = io.BytesIO()
        f.save(b)
        face = hb.Font(hb.Face(b.getvalue()))

        def advance(text):
            buf = hb.Buffer()
            buf.add_str(text)
            buf.guess_segment_properties()
            hb.shape(face, buf, {'liga': False, 'calt': False})
            return [p.x_advance for p in buf.glyph_positions]

        # Bake GPOS kerning into a flat 'kern' table, which is trivial to read at run time.
        cmap = f.getBestCmap()
        chars = [chr(c) for c in cmap if 32 <= c < 127 or c in (0x2019, 0x2026, 0xB7)]
        alone = {c: advance(c)[0] for c in chars}
        table = KernTable_format_0(True)
        table.coverage, table.version, table.tupleIndex, table.apple = 1, 0, None, False
        table.kernTable = {}
        for a in chars:
            for c in chars:
                got = advance(a + c)
                k = got[0] - alone[a] if len(got) == 2 else 0
                if k:
                    table.kernTable[(cmap[ord(a)], cmap[ord(c)])] = k
        f['kern'] = newTable('kern')
        f['kern'].version, f['kern'].kernTables = 0, [table]
        for t in ('GSUB', 'GPOS', 'GDEF', 'STAT', 'DSIG', 'gasp', 'prep', 'fpgm', 'cvt '):
            if t in f:
                del f[t]
        f.save(f'{out}/hanken-{name}.ttf')
        print(name, len(table.kernTable), 'pairs', os.path.getsize(f'{out}/hanken-{name}.ttf') // 1024, 'KB')


def background():
    """.sky from site.css: space.webp under two gradients, cropped to the window's 3:2."""
    w, h = 1920, 1280
    im = Image.open(f'{site}/assets/art/space.webp').convert('RGB')
    s = max(w / im.width, h / im.height)
    im = im.resize((round(im.width * s), round(im.height * s)), Image.LANCZOS)
    im = im.crop(((im.width - w) // 2, (im.height - h) // 2, (im.width - w) // 2 + w, (im.height - h) // 2 + h))
    a = np.asarray(im).astype(float)
    v = np.linspace(0, 1, h)[:, None, None]
    top = np.clip(1 - v / 0.24, 0, 1) * 0.62
    bottom = np.clip((v - 0.79) / 0.21, 0, 1) * 0.8
    ink = np.array([4, 4, 9.0])
    a = a * (1 - top) + ink * top
    a = a * (1 - bottom) + ink * bottom
    noise = np.random.default_rng(3).uniform(-0.5, 0.5, (h, w, 1))
    Image.fromarray(np.clip(a + noise + 0.5, 0, 255).astype('uint8')).save(f'{out}/space.jpg', quality=88, subsampling=0)
    print('space', os.path.getsize(f'{out}/space.jpg') // 1024, 'KB')


if __name__ == '__main__':
    if what == 'film':
        film()
    else:
        fonts()
        background()
