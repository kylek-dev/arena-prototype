"""Bends the captured motions into the Ghoul's clips."""

import os
import bpy
import math
import json
import numpy as np
from mathutils import Matrix, Vector, Quaternion

W = os.environ['GHOUL_ART'] + '/work/'
bpy.ops.wm.open_mainfile(filepath=W + 'low.blend')
s = bpy.context.scene
s.render.fps = 30
s.render.fps_base = 1.0
high = bpy.data.objects.get('High')
if high:
    bpy.data.objects.remove(high)
low = bpy.data.objects['Low']
rig = low.parent
MW = rig.matrix_world.copy()
MI = MW.inverted()
order = []


def walk(b):
    order.append(b.name)
    [walk(c) for c in b.children]


[walk(b) for b in rig.data.bones if b.parent is None]
B = rig.data.bones
REST = {n: B[n].matrix_local.copy() for n in order}
PAR = {n: B[n].parent.name if B[n].parent else None for n in order}


def ups(m):
    while m:
        yield m
        m = PAR[m]


DESC = {n: [m for m in order if n in ups(m)] for n in order}
FPS = 30


# ---- sources: per frame, per bone: basis quaternion; hips basis location
def load(name):
    before = set(bpy.data.objects)
    acts = set(bpy.data.actions)
    bpy.ops.import_scene.gltf(filepath=W + f'mv_{name}.glb')
    new = [o for o in bpy.data.objects if o not in before]
    r = [o for o in new if o.type == 'ARMATURE'][0]
    act = r.animation_data.action or [a for a in bpy.data.actions if a not in acts][0]
    f0, f1 = act.frame_range
    n = int(round((f1 - f0))) + 1
    out = []
    for i in range(n):
        f = f0 + i * (f1 - f0) / (n - 1)
        s.frame_set(int(math.floor(f)), subframe=f - math.floor(f))
        out.append(
            (
                {p.name: p.matrix_basis.to_quaternion() for p in r.pose.bones},
                r.pose.bones[order[0]].matrix_basis.to_translation(),
            )
        )
    print(name, 'frames', n, 'secs', (f1 - f0) / FPS, flush=True)
    for o in new:
        bpy.data.objects.remove(o)
    return out


def at(src, t):
    x = max(0, min(len(src) - 1, t * FPS))
    i = int(x)
    j = min(i + 1, len(src) - 1)
    u = x - i
    return ({n: src[i][0][n].slerp(src[j][0][n], u) for n in order}, src[i][1].lerp(src[j][1], u))


def fk(q):
    r, loc = q
    M = {}
    for n in order:
        b = Matrix.LocRotScale(loc if PAR[n] is None else Vector(), r[n], None)
        M[n] = (M[PAR[n]] @ REST[PAR[n]].inverted() if PAR[n] else Matrix()) @ REST[n] @ b
    return {n: MW @ m for n, m in M.items()}


def basis(M):
    r = {}
    loc = Vector()
    A = {n: MI @ m for n, m in M.items()}
    for n in order:
        p = PAR[n]
        b = ((A[p] @ REST[p].inverted() if p else Matrix()) @ REST[n]).inverted() @ A[n]
        r[n] = b.to_quaternion().normalized()
        if p is None:
            loc = b.to_translation()
    return r, loc


def mix(a, b, u):
    return ({n: a[0][n].slerp(b[0][n], u) for n in order}, a[1].lerp(b[1], u))


def smooth(x, a, b):
    x = max(0, min(1, (x - a) / (b - a)))
    return x * x * (3 - 2 * x)


# ---- bends, on world matrices
X, Y, Z = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1))


def head(M, n):
    return M[n].to_translation()


def turn(M, n, R):
    p = head(M, n)
    T = Matrix.Translation(p) @ R.to_4x4() @ Matrix.Translation(-p)
    for m in DESC[n]:
        M[m] = T @ M[m]


def rot(ax, deg):
    return Quaternion(ax, math.radians(deg)).to_matrix()


LEGS = ('Left', 'Right')


def feet(M):
    return {k: (M[k + 'Foot'].copy(), M[k + 'ToeBase'].copy()) for k in LEGS}


def ik(M, k, F):
    a, b, c = (head(M, k + x) for x in ('UpLeg', 'Leg', 'Foot'))
    t = F[0].to_translation()
    l1, l2 = (b - a).length, (c - b).length
    d = t - a
    L = min(d.length, (l1 + l2) * 0.999)
    d.normalize()
    pole = (b - a) - d * ((b - a) @ d)
    if pole.length < 1e-4:
        pole = -Y
    pole = pole.normalized() * 0.6 - Y * 0.4
    pole -= d * (pole @ d)
    pole.normalize()
    x = (l1 * l1 - l2 * l2 + L * L) / (2 * L)
    h = math.sqrt(max(0, l1 * l1 - x * x))
    kn = a + d * x + pole * h
    turn(M, k + 'UpLeg', (b - a).rotation_difference(kn - a).to_matrix())
    b, c = head(M, k + 'Leg'), head(M, k + 'Foot')
    turn(M, k + 'Leg', (c - b).rotation_difference(a + d * L - b).to_matrix())
    q = head(M, k + 'Foot')
    M[k + 'Foot'], M[k + 'ToeBase'] = F[0].copy(), F[1].copy()
    off = q - t
    for m in (k + 'Foot', k + 'ToeBase'):
        M[m] = Matrix.Translation(off) @ M[m]


def shift(M, v, roll=0, yaw=0, pitch=0):
    F = feet(M)
    for n in order:
        M[n] = Matrix.Translation(v) @ M[n]
    R = rot(X, pitch) @ rot(Y, roll) @ rot(Z, yaw)
    turn(M, 'Hips', R)
    for k in LEGS:
        ik(M, k, F[k])


def hunch(M, deg, face=0.9, arms=0.85):
    for n in ('Spine02', 'Spine01', 'Spine'):
        turn(M, n, rot(X, deg / 3))
    turn(M, 'neck', rot(X, deg * 0.22))
    turn(M, 'Head', rot(X, -deg * face - deg * 0.22))
    for k in LEGS:
        turn(M, k + 'Arm', rot(X, -deg * arms))


def aim(M, n, child, d, k):
    v = head(M, child) - head(M, n)
    q = v.rotation_difference(Vector(d))
    turn(M, n, Quaternion().slerp(q, k).to_matrix())


def low_arms(M, k, fwd=0.18, elbow=0.5, only=LEGS):
    for side, sx in (('Left', 1), ('Right', -1)):
        if side not in only:
            continue
        aim(M, side + 'Arm', side + 'ForeArm', (sx * 0.2, -fwd, -1), k)
        aim(M, side + 'ForeArm', side + 'Hand', (-sx * 0.04, -elbow, -1), k)


def crook(M, deg=18):  # the head hangs to one side
    turn(M, 'Head', rot(Y, deg))


MIR = lambda n: n.replace('Left', '@').replace('Right', 'Left').replace('@', 'Right')


def mirror(M):
    S = Matrix.Diagonal((-1, 1, 1))
    out = {}
    R0 = {n: (MW @ REST[n]).to_3x3().normalized() for n in order}
    q = {}
    A = fk(({n: Quaternion() for n in order}, Vector()))
    for n in order:  # world turn from rest, mirrored, on the other side's rest
        D = M[n].to_3x3().normalized() @ R0[n].inverted()
        q[MIR(n)] = S @ D @ S @ R0[MIR(n)]
    pos = {}
    for n in order:
        p = PAR[n]
        if p is None:
            v = head(M, n)
            a = head(A, n)
            pos[n] = Vector((-(v.x - a.x) + a.x, v.y, v.z))
        else:
            pos[n] = out[p] @ ((MW @ REST[p]).inverted() @ (MW @ REST[n]).to_translation())
        sc = M[n].to_scale()
        out[n] = Matrix.LocRotScale(pos[n], q[n].to_quaternion(), sc)
    return out


SRC = {k: load(k) for k in ('idle', 'walk', 'run', 'claw', 'rise', 'dead')}
clips = {}
info = {}


def bake(name, secs, fn, loop=False):
    n = int(round(secs * FPS))
    fr = [fn(i / FPS) for i in range(n + 1)]
    if loop:
        fr[-1] = (dict(fr[0][0]), fr[0][1].copy())
    clips[name] = fr


# idle: his weight shift and looking about, small, over bent knees
I = SRC['idle']
Isec = (len(I) - 1) / FPS
q0 = at(I, 0)
F0 = feet(fk(q0))


def idle(t, k=0.38):
    q = mix(q0, at(I, t % Isec), k)
    q[0]['Head'] = q0[0]['Head'].slerp(at(I, t % Isec)[0]['Head'], 0.75)
    M = fk(q)
    for l in LEGS:
        ik(M, l, F0[l])
    br = math.sin(2 * math.pi * t / Isec * 2)
    shift(M, Vector((0, 0.03, -0.085 - 0.006 * br)), roll=3)
    hunch(M, 46 + 2.5 * br)
    low_arms(M, 0.72, 0.22, 0.45)
    crook(M, 9)
    return basis(M)


bake('Idle', Isec, idle, True)
STAND = clips['Idle'][0]
# walk
Wk = SRC['walk']
Wsec = (len(Wk) - 1) / FPS


def wlk(t):
    M = fk(at(Wk, t))
    shift(M, Vector((0, 0, -0.03)))
    hunch(M, 16)
    low_arms(M, 0.5, 0.25, 0.5)
    crook(M, 7)
    return basis(M)


bake('Walk', Wsec, wlk, True)
# run: two rounds of the charge, one leg lame, the arms low and one then the other reaching
R = SRC['run']
for l in LEGS:  # longer strides: he covers 7.2 m a second
    qs = [f[0][l + 'UpLeg'] for f in R]
    m = qs[0].copy()
    for i, q in enumerate(qs):
        m = m.slerp(q if m.dot(q) > 0 else -q, 1 / (i + 1))
    for f in R:
        d = m.inverted() @ f[0][l + 'UpLeg']
        d = d if d.w > 0 else -d
        ax, an = d.to_axis_angle()
        f[0][l + 'UpLeg'] = m @ Quaternion(ax, an * 1.28)
up = (MW @ REST[order[0]]).to_3x3().inverted() @ Vector((0, 0, 1))
trend = R[-1][1] - R[0][1]
trend -= up * (trend.dot(up) / up.dot(up))
R = [(f[0], f[1] - trend * (i / (len(R) - 1))) for i, f in enumerate(R)]
R.append(R[0])  # the capture stops a frame short of its own beginning
Rsec = (len(R) - 1) / FPS


def rn(t):
    c = t / Rsec
    k = int(c + 1e-6) % 2
    p = (c % 1.0) if c < 2 else 0.0
    lame = 0.075
    ph = p + lame * (1 - math.cos(2 * math.pi * p)) / 2
    q = at(R, ph * Rsec)
    M = fk(q)
    dip = 0.5 - 0.5 * math.cos(2 * math.pi * (p + 0.05))
    shift(M, Vector((0, 0, -0.07 - 0.05 * dip)), roll=5 * dip - 2, pitch=6)
    hunch(M, 24, face=1.0, arms=0.6)
    w = 0.5 - 0.5 * math.cos(math.pi * c)  # 0 → 1 → 0 over the two rounds
    low_arms(M, 0.45, 0.35, 0.7, ('Left',))
    low_arms(M, 0.62 - 0.25 * w, 0.45, 0.8, ('Right',))
    turn(M, 'LeftArm', rot(X, -26 * w))
    crook(M, 6 + 6 * w)
    return basis(M)


bake('Run', 2 * Rsec, rn, True)
# each foot that bears him goes straight back at one speed, so that it stays where it is on the ground
RUN = float(os.environ.get('GHOUL_RUN', 6.0))  # m/s, `run` in the look
HOLDS, EASES, UNDER = 2.0, 3.0, -0.04  # frames before and after the middle, frames in and out, m before the hips


def plant(fr):
    n = len(fr) - 1
    rest = head(fk(({b: Quaternion() for b in order}, Vector())), 'LeftToeBase').z
    P = [{l: head(fk(f), l + 'ToeBase') - Vector((0, head(fk(f), 'Hips').y, 0)) for l in LEGS} for f in fr[:n]]
    out = [fk(f) for f in fr[:n]]
    for l in LEGS:
        for i in range(n):
            y0, y1 = P[i][l].y - UNDER, P[(i + 1) % n][l].y - UNDER
            low_ = min(p[l].z for p in P) + 0.12
            if not (y0 < 0 <= y1 and P[i][l].z < low_):
                continue
            mid = i - y0 / (y1 - y0)
            print('plant', l, 'middle', round(mid, 2))
            for j in range(int(mid - HOLDS - EASES), int(mid + HOLDS + EASES) + 2):
                w = 1 - smooth(abs(j - mid), HOLDS, HOLDS + EASES)
                if w <= 0:
                    continue
                M = out[j % n]
                now = head(M, l + 'ToeBase')
                to = Vector((now.x, head(M, 'Hips').y + UNDER + RUN * (j - mid) / FPS, rest))
                F = feet(M)[l]
                by = Matrix.Translation((to - now) * w)
                ik(M, l, (by @ F[0], by @ F[1]))
    out = [basis(M) for M in out]
    return out + [(dict(out[0][0]), out[0][1].copy())]


clips['Run'] = plant(clips['Run'])
# claw
C = SRC['claw']
Csec = (len(C) - 1) / FPS
hand = [head(fk(C[i]), 'RightHand') for i in range(len(C))]
spd = [(hand[i + 1] - hand[i]).length * FPS for i in range(len(C) - 1)]
pk = int(np.argmax(spd))
print('claw fastest frame', pk, 'speed', max(spd), 'fwd', [round(-h.y, 2) for h in hand])
reach = max(range(pk, min(pk + 7, len(C))), key=lambda i: -hand[i].y)
info['claw_reach'] = reach / FPS


def clw(t, rake=0.0):  # `rake`: from the side, lower and further round, at the belly
    q = at(C, t)
    u = smooth(t, 0, 0.12) * (1 - smooth(t, Csec - 0.3, Csec))
    M = fk(q)
    hit = smooth(t, pk / FPS - 0.12, reach / FPS + 0.02) * (1 - smooth(t, reach / FPS + 0.18, reach / FPS + 0.6))
    back = rake * smooth(t, 0.05, pk / FPS - 0.1) * (1 - smooth(t, pk / FPS - 0.1, reach / FPS))
    shift(M, Vector((0, -0.10 * hit, -0.03 - 0.09 * hit - 0.07 * rake * hit)), pitch=8 * hit)
    hunch(M, 20 + 16 * hit + 14 * rake * hit - 12 * back, face=0.95, arms=0.35)
    turn(M, 'Spine02', rot(Z, 16 * rake * hit - 20 * back))
    turn(M, 'RightArm', rot(X, 26 * rake * hit))
    aim(M, 'RightArm', 'RightForeArm', (-1, 0.2, -0.35), 0.8 * back)  # from the side, not from above
    aim(M, 'RightForeArm', 'RightHand', (-0.9, -0.3, -0.5), 0.6 * back)
    low_arms(M, 0.45, 0.3, 0.6, ('Left',))
    crook(M, 7)
    return M


def ends(t, sec, M, a=0.14, b=0.34):  # out of and back into his stand
    return mix(mix(STAND, basis(M), smooth(t, 0, a)), STAND, smooth(t, sec - b, sec))


bake('Strike', Csec, lambda t: ends(t, Csec, clw(t)))
bake('Strike_2', Csec, lambda t: ends(t, Csec, mirror(clw(t))))
bake('Strike_3', Csec, lambda t: ends(t, Csec, clw(t, 1.0)))
bake('Strike_4', Csec, lambda t: ends(t, Csec, mirror(clw(t, 1.0))))
# hit: the recoil that opens the captured death, small, on his own stand
D = SRC['dead']
d0 = at(D, 0)


def hit(t):
    d = at(D, min(t * 1.5, 0.33))
    w = 0.55 * smooth(t, 0, 0.07) * (1 - smooth(t, 0.16, 0.5))
    q = ({n: STAND[0][n] @ Quaternion().slerp(d0[0][n].inverted() @ d[0][n], w) for n in order}, STAND[1].copy())
    M = fk(q)
    F = feet(fk(STAND))
    for l in LEGS:
        ik(M, l, F[l])
    return basis(M)


bake('Hit', 0.5, hit)
# rise: from under the floor, an arm first, onto his hands, then up
S_ = SRC['rise']
rsec = (len(S_) - 1) / FPS
RISE = 1.15


def rise(t, other=False):
    src = 0.55 + smooth(t, 0.0, 0.45) * 0.25 + (max(0, t - 0.4) / 0.75) * 1.0
    M = fk(at(S_, min(src, rsec)))
    up = 1 - smooth(t, 0.06, 0.40)
    for k, a in (('Right', 1.0), ('Left', 1 - smooth(t, 0.02, 0.26))):
        aim(M, k + 'Arm', k + 'ForeArm', ((-0.25 if k == 'Right' else 0.3), -0.35, 1), up * a)
        aim(M, k + 'ForeArm', k + 'Hand', (0, -0.25, 1), up * a)
    z = -1.25 * (1 - smooth(t, -0.12, 0.52))
    sway = 0.05 * math.sin(t * 23) * (1 - smooth(t, 0.3, 0.8))
    for n in order:
        M[n] = Matrix.Translation((sway, 0, z)) @ M[n]
    hunch(M, 26 * smooth(t, 0.55, 0.85), face=0.8, arms=0.7)
    M = mirror(M) if other else M
    return mix(basis(M), STAND, smooth(t, 0.62, RISE - 0.03))


bake('Rise', RISE, rise)
bake('Rise_2', RISE, lambda t: rise(t, True))
# death: to the knees and onto the face
DIE = 1.05
a, b = 1.42, 2.62


def die(t):
    q = at(D, a + (b - a) * min(1, t / 0.95) ** 1.15)
    q = (q[0], q[1] - (at(D, a)[1] - STAND[1]) * 1.0 if False else q[1])
    return mix(STAND, q, smooth(t, 0, 0.2))


bake('Death', DIE, die)
# ---- no foot under the floor (the rise comes from there)
rig.animation_data_clear()
rig.animation_data_create()
for p in rig.pose.bones:
    p.rotation_mode = 'QUATERNION'


def lowest(r, loc):
    for n in order:
        rig.pose.bones[n].rotation_quaternion = r[n]
    rig.pose.bones[order[0]].location = loc
    bpy.context.view_layer.update()
    e = low.evaluated_get(bpy.context.evaluated_depsgraph_get())
    co = np.empty(len(e.data.vertices) * 3)
    e.data.vertices.foreach_get('co', co)
    co = co.reshape(-1, 3)
    return float((np.array(e.matrix_world)[:3, :3] @ co.T)[2].min() + e.matrix_world.translation.z)


for name, fr in clips.items():
    if name in ('Rise', 'Rise_2'):
        continue
    z = [lowest(*f) for f in fr]
    n = len(fr)
    need = [max(0, -v) if name not in ('Walk', 'Death') else -v for v in z]
    if name == 'Death':
        need = [v * smooth(i, 3, 12) for i, v in enumerate(need)]
    if name in ('Walk', 'Run'):
        soft = [(need[(i - 1) % (n - 1)] + 2 * need[i % (n - 1)] + need[(i + 1) % (n - 1)]) / 4 for i in range(n)]
    else:
        soft = need
    clips[name] = [(f[0], f[1] + up * k) for f, k in zip(fr, soft)]


# ---- gaits' own speed over the ground: the planted foot's, backwards
def pace(fr):
    v = []
    n = len(fr) - 1
    P = [{l: head(fk(f), l + 'ToeBase') for l in LEGS} for f in fr]
    for i in range(n):
        l = min(LEGS, key=lambda l: P[i][l].z + P[i + 1][l].z)
        v.append((P[i + 1][l].y - P[i][l].y) * FPS)
    return float(np.median(v)), float(np.mean(v))


for g in ('Walk', 'Run'):
    info[g] = pace(clips[g])
    print(g, 'm/s median, mean', info[g], 'secs', (len(clips[g]) - 1) / FPS)
# how far a foot that bears him slips along the ground in a step, played for 7.2 m/s
def slips(fr, over=7.2, sub=4):
    n = (len(fr) - 1) * sub
    rate = max(0.6, min(1.35, over / RUN))
    out = {l: [] for l in LEGS}
    P = []
    for i in range(n + 1):
        a, u = divmod(i, sub)
        M = fk(mix(fr[a], fr[min(a + 1, len(fr) - 1)], u / sub))
        P.append({l: head(M, l + 'ToeBase') for l in LEGS})
    for l in LEGS:
        low_ = min(p[l].z for p in P) + 0.03
        run_ = []
        for i in range(2 * n):
            p = P[i % n][l]
            if p.z <= low_:
                run_.append(p.y - over * i / (FPS * sub * rate))
            elif run_:
                out[l].append((round(100 * (max(run_) - min(run_)), 1), round(1000 * len(run_) / (FPS * sub * rate))))
                run_ = []
    return out


info['slips'] = slips(clips['Run'])
print('slip a step (cm, ms on the ground)', info['slips'])
# ---- write
rig.animation_data_clear()
ad = rig.animation_data_create()
for p in rig.pose.bones:
    p.rotation_mode = 'QUATERNION'
floor = {}
for name, fr in clips.items():
    act = bpy.data.actions.new(name)
    ad.action = act
    last = {}
    for i, (r, loc) in enumerate(fr):
        for n in order:
            p = rig.pose.bones[n]
            q = r[n].copy()
            if n in last and last[n].dot(q) < 0:
                q.negate()
            last[n] = q
            p.rotation_quaternion = q
            p.keyframe_insert('rotation_quaternion', frame=i)
        p = rig.pose.bones[order[0]]
        p.location = loc
        p.keyframe_insert('location', frame=i)
    from bpy_extras import anim_utils

    for c in anim_utils.action_get_channelbag_for_slot(act, ad.action_slot).fcurves:
        for k in c.keyframe_points:
            k.interpolation = 'LINEAR'
    lowz = []
    for i in range(len(fr)):
        s.frame_set(i)
        e = low.evaluated_get(bpy.context.evaluated_depsgraph_get())
        m = e.data
        co = np.empty(len(m.vertices) * 3)
        m.vertices.foreach_get('co', co)
        co = co.reshape(-1, 3)
        lowz.append(float((np.array(e.matrix_world)[:3, :3] @ co.T)[2].min() + e.matrix_world.translation.z))
    floor[name] = (round(min(lowz), 3), round(max(lowz), 3))
    tr = ad.nla_tracks.new()
    tr.name = name
    st = tr.strips.new(name, 0, act)
    st.name = name
    tr.mute = True
    ad.action = None
print('floor', floor)
info['floor'] = floor
for p in rig.pose.bones:
    p.matrix_basis.identity()
json.dump(info, open(W + 'clips.json', 'w'), indent=1)
rig.name = 'Ghoul'
low.name = 'Body_Chest'
low.data.name = 'Ghoul'
bpy.ops.wm.save_as_mainfile(filepath=W + 'ghoul.blend')
