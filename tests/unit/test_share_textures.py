"""The hub's GLBs share their textures as files instead of embedding copies."""

import importlib.util
from pathlib import Path
import struct
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('share_textures', ROOT / 'scripts/hub/share_textures.py')
share_textures = importlib.util.module_from_spec(spec)
spec.loader.exec_module(share_textures)

JPEG = b'\xff\xd8\xff\xe0fake jpeg bytes\xff\xd9'
PNG = b'\x89PNG\r\n\x1a\nfake png'


def model(image_blobs):
    """A GLB whose binary chunk interleaves vertex data with images: positions,
    then each image, then indices; an accessor on each geometry view."""
    positions = struct.pack('<9f', 0, 0, 0, 1, 0, 0, 0, 1, 0)
    indices = struct.pack('<3H', 0, 1, 2) + b'\0\0'
    binary, views, images = bytearray(), [], []

    def add(blob):
        binary.extend(b'\0' * (-len(binary) % 4))
        views.append({'buffer': 0, 'byteOffset': len(binary), 'byteLength': len(blob)})
        binary.extend(blob)
        return len(views) - 1

    position_view = add(positions)
    for blob, mime in image_blobs:
        images.append({'name': f'image-{len(images)}', 'mimeType': mime, 'bufferView': add(blob)})
    index_view = add(indices)
    doc = {
        'asset': {'version': '2.0'},
        'buffers': [{'byteLength': len(binary)}],
        'bufferViews': views,
        'accessors': [
            {'bufferView': position_view, 'componentType': 5126, 'count': 3, 'type': 'VEC3'},
            {'bufferView': index_view, 'componentType': 5123, 'count': 3, 'type': 'SCALAR'},
        ],
        'images': images,
    }
    return share_textures.write_glb(doc, bytes(binary))


class ShareTexturesTests(unittest.TestCase):
    def test_equal_images_in_two_models_become_one_file_and_geometry_survives(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            a, b = folder / 'a.glb', folder / 'b.glb'
            a.write_bytes(model([(JPEG, 'image/jpeg'), (PNG, 'image/png')]))
            b.write_bytes(model([(JPEG, 'image/jpeg')]))
            self.assertEqual(len(share_textures.share(a)), 2)
            self.assertEqual(len(share_textures.share(b)), 1)
            files = sorted(p.name for p in (folder / 'textures').iterdir())
            self.assertEqual(len(files), 2, 'the shared JPEG is written once')
            self.assertEqual({(folder / 'textures' / f).read_bytes() for f in files}, {JPEG, PNG})

            doc, binary = share_textures.read_glb(a.read_bytes())
            self.assertEqual([i['uri'].split('/')[0] for i in doc['images']], ['textures', 'textures'])
            self.assertTrue(all('bufferView' not in i and 'mimeType' not in i for i in doc['images']))
            # The image bytes are gone and both accessors still read their data.
            self.assertEqual(len(doc['bufferViews']), 2)
            self.assertNotIn(JPEG, binary)
            positions, indices = (doc['bufferViews'][acc['bufferView']] for acc in doc['accessors'])
            self.assertEqual(struct.unpack_from('<9f', binary, positions['byteOffset'])[3], 1.0)
            self.assertEqual(struct.unpack_from('<3H', binary, indices['byteOffset']), (0, 1, 2))
            self.assertTrue(all(v['byteOffset'] % 4 == 0 for v in doc['bufferViews']))
            self.assertEqual(doc['buffers'][0]['byteLength'], len(binary))

    def test_sharing_twice_changes_nothing(self):
        with tempfile.TemporaryDirectory() as tmp:
            glb = Path(tmp) / 'a.glb'
            glb.write_bytes(model([(JPEG, 'image/jpeg')]))
            share_textures.share(glb)
            once = glb.read_bytes()
            self.assertEqual(share_textures.share(glb), [])
            self.assertEqual(glb.read_bytes(), once)


if __name__ == '__main__':
    unittest.main()
