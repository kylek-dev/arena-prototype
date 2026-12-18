"""Step 3: 2D landmarks on every render. MediaPipe Face Landmarker (478 points) on the head views and
MediaPipe Pose Landmarker (33 keypoints, heavy model) on the body views. Both models are Apache-2.0
(face_landmarker.task 3.8 MB, pose_landmarker_heavy.task 30.7 MB; MODELS dir, default ~/dev/bodyfit-models).
python detect.py VIEWS_DIR  -> VIEWS_DIR/detections.json {image: {"face": [[x_px, y_px], ...]} or {"pose": [[x_px, y_px, visibility], ...]}}"""
import glob, json, os, sys
import mediapipe as mp
from mediapipe.tasks.python import BaseOptions, vision

views = sys.argv[1]
models = os.environ.get('BODYFIT_MODELS', os.path.expanduser('~/dev/bodyfit-models'))
face = vision.FaceLandmarker.create_from_options(vision.FaceLandmarkerOptions(
    base_options=BaseOptions(model_asset_path=os.path.join(models, 'face_landmarker.task')), num_faces=1,
    min_face_detection_confidence=0.3, min_face_presence_confidence=0.3))
pose = vision.PoseLandmarker.create_from_options(vision.PoseLandmarkerOptions(
    base_options=BaseOptions(model_asset_path=os.path.join(models, 'pose_landmarker_heavy.task')), num_poses=1,
    min_pose_detection_confidence=0.3, min_pose_presence_confidence=0.3))
out = {}
for f in sorted(glob.glob(os.path.join(views, '*.png'))):
    name = os.path.basename(f)[:-4]; img = mp.Image.create_from_file(f); w, h = img.width, img.height
    if name.startswith('head'):
        r = face.detect(img)
        out[name] = {'face': [[p.x * w, p.y * h] for p in r.face_landmarks[0]] if r.face_landmarks else None}
    else:
        r = pose.detect(img)
        out[name] = {'pose': [[p.x * w, p.y * h, p.visibility] for p in r.pose_landmarks[0]] if r.pose_landmarks else None}
    print('%-26s %s' % (name, 'found' if list(out[name].values())[0] else 'NOT FOUND'))
json.dump(out, open(os.path.join(views, 'detections.json'), 'w'))
face.close(); pose.close()
