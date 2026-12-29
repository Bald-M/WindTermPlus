"""Check that the offline viewer measures the same pixels it displays."""
import base64
import io
import json
import re
import tempfile
import unittest
from pathlib import Path

from tools import visual_compare as comparison

try:
    from PIL import Image, features
except ImportError:
    Image = None


class SummaryTests(unittest.TestCase):
    def test_weight_by_retained_area_and_exclude_invalid_pairs(self):
        def row(total, mismatches, usable, interior_diff, valid=True):
            return dict(valid=valid, raw=dict(pixels=total, diff=mismatches),
                        inside=dict(pixels=usable, diff=interior_diff))

        stats = comparison.summary([
            row(100, 10, 90, 3), row(50, 1, 10, 0), row(20, 0, 20, 0),
            row(800, 0, 800, 0, False),
        ])
        self.assertEqual(stats['count'], 3)
        self.assertEqual(stats['excluded'], 1)
        self.assertEqual(stats['raw'], dict(pixels=170, diff=11, exact=1))
        self.assertEqual(stats['inside'], dict(pixels=120, diff=3, exact=2))


@unittest.skipUnless(Image, 'Pillow is required only for image comparisons')
class ImageTests(unittest.TestCase):
    def test_mac_button_blue_matches_in_either_profile(self):
        profiles = Path('/System/Library/ColorSync/Profiles')
        srgb, p3 = profiles / 'sRGB Profile.icc', profiles / 'Display P3.icc'
        if not srgb.is_file() or not p3.is_file():
            self.skipTest('requires the macOS sRGB and Display P3 profiles')
        if not features.check('littlecms2'):
            self.skipTest('Pillow needs LittleCMS for ICC conversion')
        original = Image.new('RGB', (1, 1), (62, 160, 236))
        current = Image.new('RGB', (1, 1), (90, 158, 230))
        original.info['icc_profile'] = srgb.read_bytes()
        current.info['icc_profile'] = p3.read_bytes()
        for target, expected in [('original', (62, 160, 236)), ('current', (90, 158, 230))]:
            for image in comparison.match_profiles(original, current, target):
                self.assertEqual(image.getpixel((0, 0)), expected)

    def test_matching_profiles_requires_an_explicit_source_for_untagged_rgb(self):
        if not features.check('littlecms2'):
            self.skipTest('Pillow needs LittleCMS for ICC conversion')
        from PIL import ImageCms

        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            rgb = Image.new('RGB', (4, 5), (90, 158, 230))
            profile = ImageCms.ImageCmsProfile(ImageCms.createProfile('sRGB')).tobytes()
            rgb.save(root / 'reference.png')
            rgb.save(root / 'screen.png', icc_profile=profile)
            (root / 'source.icc').write_bytes(profile)
            source = dict(file='reference.png')
            pair = dict(group='icon', name='color', original=source, current='screen.png',
                        match_profile='current', hide=[[0, 0, 1, 1]])
            manifest, dest = root / 'frames.json', root / 'report.html'

            def build():
                manifest.write_text(json.dumps([pair]))
                return comparison.build(manifest, dest)

            with self.assertRaisesRegex(ValueError, 'ICC'):
                build()
            source['assume_icc'] = 'source.icc'
            del pair['match_profile']
            with self.assertRaisesRegex(ValueError, 'match_profile'):
                build()
            for side in ('original', 'current'):
                pair['match_profile'] = side
                self.assertEqual(build()['raw'], dict(pixels=19, diff=0, exact=1))
            report = dest.read_text()
            self.assertNotIn('source.icc', report)
            self.assertIn('按当前图的 ICC 配置比较', report)
            payload = re.search(r'<script id="i0" type="text/plain">([^<]+)</script>', report)
            with Image.open(io.BytesIO(base64.b64decode(payload[1]))) as embedded:
                self.assertNotIn('icc_profile', embedded.info)
                self.assertEqual(embedded.getpixel((0, 0)), (55, 62, 71))
            source['file'] = 'screen.png'
            with self.assertRaisesRegex(ValueError, 'embedded'):
                build()
            source['file'] = 'reference.png'
            (root / 'source.icc').write_bytes(b'bad')
            with self.assertRaisesRegex(ValueError, 'ICC'):
                build()

    def test_overlapping_edges_and_redaction_count_once(self):
        left = Image.new('RGB', (12, 10))
        right = left.copy()
        right.putpixel((0, 0), (100, 100, 100))  # removed by both masks
        right.putpixel((11, 7), (37, 90, 15))   # removed only by the rim
        right.putpixel((5, 6), (1, 2, 3))
        measured = comparison.measure(left, right, [2, 1, 3], [[0, 0, 2, 3]])
        self.assertEqual(measured['raw']['pixels'], 114)
        self.assertEqual(measured['raw']['diff'], 2)
        self.assertEqual(measured['raw']['max'], 90)
        # 10 x 7 after the three strips, minus four 2 x (1 or 2) corners.
        inside = measured['inside']
        self.assertEqual(inside['pixels'], 58)
        self.assertEqual(inside['diff'], 1)
        self.assertEqual(inside['max'], 3)
        self.assertAlmostEqual(inside['mae'], 6 / (58 * 3))

    def test_reject_out_of_bounds_or_incomparable_images(self):
        image = Image.new('RGB', (3, 3))
        for other, rim, hide in [
            (image.resize((4, 3)), [0, 0, 0], []),
            (image, [-1, 0, 0], []), (image, [0, 2, 0], []),
            (image, [0, 0, 0], [[2, 2, 2, 2]]),
        ]:
            with self.subTest(rim=rim, hide=hide), self.assertRaises(ValueError):
                comparison.measure(image, other, rim, hide)

    def test_only_cropped_redacted_pixels_and_safe_metadata_are_embedded(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            left = Image.new('RGB', (8, 6), 'navy')
            left.putpixel((2, 2), (233, 122, 13))
            left.save(root / 'secret-location.png')
            source = dict(file='secret-location.png', crop=[1, 1, 5, 4])
            manifest = root / 'frames.json'
            manifest.write_text(json.dumps([dict(group='test', name='</script> &',
                original=source, current=source, hide=[[1, 1, 1, 1]])]))
            dest = root / 'viewer.html'
            comparison.build(manifest, dest)
            report = dest.read_text()
            self.assertNotIn('secret-location', report)
            self.assertNotIn('</script> &', report)
            pictures = re.findall(r'<script id="i\d+" type="text/plain">([^<]+)</script>', report)
            self.assertEqual(len(pictures), 1)
            with Image.open(io.BytesIO(base64.b64decode(pictures[0]))) as image:
                self.assertEqual(image.size, (5, 4))
                self.assertNotEqual(image.getpixel((1, 1)), (233, 122, 13))
            source['crop'] = [6, 3, 4, 4]
            manifest.write_text(json.dumps([dict(group='test', name='crop',
                original=source, current=source)]))
            with self.assertRaises(ValueError):
                comparison.build(manifest, dest)
            self.assertEqual(dest.read_text(), report)
