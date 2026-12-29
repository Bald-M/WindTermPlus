#!/usr/bin/env python3
"""Build a self-contained pixel comparison from a JSON list of screenshot pairs.

Each row has group, name, original and current. Sources are paths relative to the
manifest or {"file": "...", "crop": [x, y, width, height]}. Optional fields are
theme, scale, note, valid, rim [top, side and bottom, corner] and hide (a list
of rectangles in cropped device pixels). Use opaque RGB captures in the same
color space, or set match_profile to "original" or "current" for ICC matching.
Only the final cropped and redacted pixels enter the report.
"""
import argparse
import base64
import hashlib
import io
import json
import tempfile
from pathlib import Path


def summary(rows):
    """Aggregate counts before dividing. Invalid states never enter either total."""
    valid = [row for row in rows if row['valid']]
    totals = dict(count=len(valid), excluded=len(rows) - len(valid))
    for region in ('raw', 'inside'):
        entries = [row[region] for row in valid]
        totals[region] = dict(pixels=sum(e['pixels'] for e in entries),
                              diff=sum(e['diff'] for e in entries),
                              exact=sum(e['diff'] == 0 for e in entries))
    return totals


def box(rect, size):
    if len(rect) != 4 or not all(type(v) is int for v in rect):
        raise ValueError('expected [x, y, width, height] in device pixels')
    x, y, width, height = rect
    if x < 0 or y < 0 or width < 1 or height < 1 or x + width > size[0] or y + height > size[1]:
        raise ValueError(f'out of bounds: {rect} in {size}')
    return x, y, x + width, y + height


def measure(left, right, rim, hide):
    from PIL import Image, ImageChops

    if left.size != right.size:
        raise ValueError(f'different sizes: {left.size} and {right.size}')
    if len(rim) != 3 or not all(type(v) is int and v >= 0 for v in rim):
        raise ValueError('expected three nonnegative rim dimensions')
    width, height = left.size
    top, side, corner = rim
    if max(top, side, corner) > min(width, height):
        raise ValueError('rim exceeds image')
    mask = Image.new('L', left.size, 255)
    for rect in hide:
        mask.paste(0, box(rect, left.size))
    channels = ImageChops.difference(left, right).split()
    peak = ImageChops.lighter(ImageChops.lighter(channels[0], channels[1]), channels[2])

    def counts():
        histogram = peak.histogram(mask)
        area = sum(histogram)
        if not area:
            raise ValueError('empty comparison area')
        error = sum(i * count for channel in channels
                    for i, count in enumerate(channel.histogram(mask)))
        return dict(pixels=area, diff=area - histogram[0], mae=error / (3 * area),
                    max=max(i for i, count in enumerate(histogram) if count))

    raw = counts()
    if not any(rim):
        return dict(raw=raw, inside=raw)
    # Clear a union on the same mask, so intersecting exclusions count only once.
    for region in [(0, 0, width, top), (0, 0, side, height),
                   (width - side, 0, width, height), (0, height - side, width, height)]:
        mask.paste(0, region)
    if corner:
        for x in (0, width - corner):
            for y in (0, height - corner):
                mask.paste(0, (x, y, x + corner, y + corner))
    return dict(raw=raw, inside=counts())


def capture(root, source):
    from PIL import Image

    if isinstance(source, str):
        source = dict(file=source)
    with Image.open(root / source['file']) as original:
        if 'crop' in source:
            original = original.crop(box(source['crop'], original.size))
        if original.mode == 'RGBA' and original.getchannel('A').getextrema()[0] < 255:
            raise ValueError('composite the window on the test background before measuring')
        if original.mode not in ('RGB', 'RGBA'):
            raise ValueError('expected RGB or opaque RGBA')
        image = original.convert('RGB')
    if 'assume_icc' in source:
        if image.info.get('icc_profile'):
            raise ValueError('cannot replace an embedded ICC profile')
        image.info['icc_profile'] = (root / source['assume_icc']).read_bytes()
    return image


def match_profiles(left, right, target):
    from PIL import ImageCms

    if target not in ('original', 'current'):
        raise ValueError('match_profile must be original or current')
    source, destination = (left, right) if target == 'current' else (right, left)
    profiles = [image.info.get('icc_profile') for image in (source, destination)]
    if not all(profiles):
        raise ValueError('ICC matching needs both profiles. Specify assume_icc for untagged RGB')
    try:
        src, dst = (ImageCms.ImageCmsProfile(io.BytesIO(data)) for data in profiles)
        converted = ImageCms.profileToProfile(source, src, dst, outputMode='RGB')
    except (OSError, ImageCms.PyCMSError) as error:
        raise ValueError(f'ICC conversion failed: {error}') from error
    return (converted, right) if target == 'current' else (left, converted)


def build(manifest, destination):
    pairs = json.loads(manifest.read_text(encoding='utf-8'))
    if not isinstance(pairs, list) or not pairs:
        raise ValueError('expected a nonempty list of pairs')
    template = Path(__file__).with_suffix('.html').read_text(encoding='utf-8')
    images, frames = {}, []

    def embed(image):
        digest = (image.size, hashlib.sha256(image.tobytes()).digest())
        if digest not in images:
            encoded = io.BytesIO()
            image.save(encoded, format='WEBP', lossless=True, method=2)
            images[digest] = len(images), base64.b64encode(encoded.getvalue()).decode('ascii')
        return images[digest][0]

    for i, pair in enumerate(pairs):
        hide, rim = pair.get('hide', []), pair.get('rim', [0, 0, 0])
        valid = pair.get('valid', True)
        note = pair.get('note', '')
        if type(valid) is not bool or (not valid and not note):
            raise ValueError(f'pair {i}: invalid states require an explanation')
        try:
            sources = (pair['original'], pair['current'])
            if 'match_profile' not in pair and any(
                    isinstance(source, dict) and 'assume_icc' in source for source in sources):
                raise ValueError('assume_icc requires match_profile')
            left, right = (capture(manifest.parent, source) for source in sources)
            if 'match_profile' in pair:
                left, right = match_profiles(left, right, pair['match_profile'])
                target = '当前图' if pair['match_profile'] == 'current' else '原图'
                note = f'按{target}的 ICC 配置比较。{note}'
            # The viewer reads numeric RGB via canvas. An embedded profile would
            # cause a second conversion in the browser and change the readout.
            for image in (left, right):
                image.info.clear()
                for rect in hide:
                    image.paste((55, 62, 71), box(rect, image.size))
            stats = measure(left, right, rim, hide)
        except (KeyError, ValueError, OSError) as error:
            raise ValueError(f'pair {i}: {error}') from error
        frames.append(dict(id=i, group=pair['group'], name=pair['name'],
                           theme=pair.get('theme', ''), scale=pair.get('scale', 1),
                           note=note, valid=valid, rim=rim, hide=hide,
                           w=left.width, h=left.height, a=embed(left), b=embed(right), **stats))

    report = dict(summary=summary(frames), frames=frames)
    data = json.dumps(report, ensure_ascii=False, separators=(',', ':')).replace('<', '\\u003c')
    # Generate beside the destination. A bad crop or failed encoder leaves the last report intact.
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=destination.parent, delete=False) as handle:
        temporary = Path(handle.name)
    try:
        with temporary.open('w', encoding='utf-8') as out:
            before, after = template.split('<!-- CAPTURES -->')
            out.write(before)
            out.write(f'<script id="meta" type="application/json">{data}</script>\n')
            for index, payload in images.values():
                out.write(f'<script id="i{index}" type="text/plain">{payload}</script>\n')
            out.write(after)
        temporary.replace(destination)
    finally:
        temporary.unlink(missing_ok=True)
    return report['summary']


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('manifest', type=Path)
    parser.add_argument('destination', type=Path)
    args = parser.parse_args()
    print(json.dumps(build(args.manifest, args.destination), indent=2))
