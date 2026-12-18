"""Encodes the VFX lab's numbered frames as H.264 in Blender's Video
Sequencer (run by film_to_mp4.sh): DIR FPS OUT LOOPS [SOUND] after `--`."""

from fractions import Fraction
from pathlib import Path
import sys

import bpy

folder, fps, out, loops, *sound = sys.argv[sys.argv.index('--') + 1:]
frames = sorted(Path(folder).glob('frame_*.png'))
if not frames:
    raise SystemExit(f'no frame_*.png in {folder}')

scene = bpy.context.scene
scene.sequence_editor_clear()
editor = scene.sequence_editor_create()
first = bpy.data.images.load(str(frames[0]))
width, height = first.size

rate = Fraction(fps).limit_denominator(1000)
render = scene.render
render.fps = round(rate) or 1
render.fps_base = render.fps / float(rate)
# H.264 halves the colour's resolution: the size must be even.
render.resolution_x, render.resolution_y = width - width % 2, height - height % 2
render.resolution_percentage = 100
render.use_sequencer = True
# The frames are finished pictures: no view transform over them.
scene.view_settings.view_transform = 'Standard'

start = 1
for turn in range(int(loops)):
    strip = editor.strips.new_image(
        f'film {turn}', str(frames[0]), 1, start, fit_method='ORIGINAL')
    for frame in frames[1:]:
        strip.elements.append(frame.name)
    start += len(frames)
scene.frame_start, scene.frame_end = 1, start - 1

render.image_settings.media_type = 'VIDEO'
render.image_settings.file_format = 'FFMPEG'
render.ffmpeg.format = 'MPEG4'
render.ffmpeg.codec = 'H264'
render.ffmpeg.constant_rate_factor = 'HIGH'
render.ffmpeg.gopsize = 12
render.ffmpeg.audio_codec = 'NONE'
if sound:
    editor.strips.new_sound('sound', sound[0], 2, 1)
    render.ffmpeg.audio_codec = 'AAC'
    render.ffmpeg.audio_bitrate = 192
    render.ffmpeg.audio_mixrate = 44100
render.use_file_extension = False
render.filepath = out
bpy.ops.render.render(animation=True)
