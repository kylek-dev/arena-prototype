"""Per-body settings of the finished kit build. KIT_BODY picks the body (default human-male, the shipped kit).

Every body shares the male kit's mesh layout (ADR 0129): a second body does not choose topology from its
own measurements. Its build loads the male build's index choices (eye loops, regions, brow quads, ...)
from REF_KIT and measures positions only. Values here are positions, heights and paths.
Plain Python (no numpy), so the Blender scripts can import it too."""
import os

ART = os.environ.get('PITBORN_ART', os.path.expanduser('~/pitborn-art'))

BODIES = {
    'human-male': dict(
        kit_id='meshy-human-male', body='male', raw='character-sheets/human/male/', build='human-male-kit/',
        dense='Meshy_AI_male_human_detailed.glb', low='Meshy_AI_male_human.glb',
        height=1.81,                                   # to the scalp
        game_scale=1.81 / 1.70,                        # Meshy rigged export is 1.70 m; the kit male is 1.81 m
        dense_to_low=(0.8945951500322434, 0.8503527641296387),  # uniform scale, then +z (measured from bounds)
        layout_from=None,                              # chooses its own topology (it is the reference)
        palms='in',                                    # the sculpt's palms face the thighs
        repose=False,                                  # the fitted arms are the kit's rest pose already
        # prep: where the sculpt's clothing can be, and the upper hems that are smoothed away
        cloth_z=(0.6, 1.56), upper_hem_z=1.20,
        # fit_nicp: the box that holds the sculpt's left ear, and the skull above
        ear_box=(0.055, 1.65, 1.74, -0.02, 0.05), skull_z=1.6,
        # eye_outline.py: the front render of the eyes (qa/ref/eyes_dense.png, 1600 x 700: ref_renders.py "eyes" in the
        # 1.70 m space of the rigged export) and the lid margins read off it by eye (x from the image centre, row)
        eye_outline=dict(mm_px=0.07044 * (1.81 / 1.70), z0=1.589 * (1.81 / 1.70),
                         upper=[(240, 108), (300, 72), (350, 50), (400, 43), (450, 52), (500, 75), (540, 92), (560, 98)],
                         lower=[(240, 108), (270, 125), (320, 145), (380, 160), (430, 158), (480, 145), (530, 118), (560, 98)]),
        # eyes.py: the local face window around the left eye (x centre, x half, z centre, z half)
        eye_window=(0.03, 0.045, 1.711, 0.035),
        # mouth.py: the face window that holds the mouth (z from, z to)
        mouth_z=(1.61, 1.69),
        # skin_paint.py: old shirt hem / trunks waist, old shorts hem, hands, the skin sample window, brow zone
        trunks_paint_in=(0.035, 0.055),               # textures.py: Meshy's shorts paint is used from 3.5 cm in from the trunks' edges
        z_waist=1.092, z_hem=0.690, hands=(0.36, 1.08), skin_z=(0.12, 1.52, 0.64, 1.14),
        brow_zone=(1.712, 1.748, 0.006, 0.064, -0.045), keep_top=False,
        brow_stroke=None,                              # brows.py: the painted brow is used as it is
        # faces.py: global and head scales of the fit (fit_pose.py), copied by hand for this body
        head_scale=1.0085 * 0.906,
        # brows.py: left brow window on the face (x0, x1, z0, z1)
        brow_window=(0.004, 0.070, 1.706, 1.752),
        # build_kit.py: socket heights (back, chest, belt, hip, back sides x)
        sockets=dict(back=1.38, chest=1.36, belt=1.09, hip=1.02, hip_x=0.15, back_x=0.12),
        # ear_fold.py: the ears pressed flat under a helmet. Skin up to `rise` above the head without ears stays; the
        # rest of the ear is pressed in (leaning `back` mm back per mm in) until its highest point stands `height`
        # above it (metres); `smooth` rounds of smoothing over the ear
        ear_fold=dict(rise=0.001, height=0.003, back=0.4, smooth=3),
        hair=dict(
            busts='human-male-hair/', date='2026-11-24',       # raw Meshy busts: <busts><folder>/<date>_model_a.glb (+ _base_color.png)
            work='human-male-hair/work/',                      # run_hair.sh's intermediate files
            pieces=None,                                       # where work/<stem>.npz and tex/<stem>*.png live (None: this kit's build directory)
            # run_hair.sh, per piece: hair_fit.py flags, hair_cut.py flags ({paint}: the bust's base colour), hair_low.py flags,
            # triangles, chart centre, hair_tex.py edge (mm). build_kit.py: node suffix, label, file stem, and
            # hang (weighting, build_kit.py): None keeps the piece on the head (a ponytail stays rigid on Head); optional
            # scalp (build_kit.py): a hair-coloured layer on the scalp under the piece, dict(close=quad rings of gaps closed)
            styles=[
                dict(node='SweptBack', label='Swept back', stem='hair_swept', folder='swept-back', fit='', cut='', low='',
                     tris=7600, centre='0,0,1.70', edge=6, hang=None),
                dict(node='CloseCrop', label='Close crop', stem='hair_crop', folder='close-crop', fit='', cut='--zmin 1.58 --paint {paint}', low='',
                     tris=7600, centre='0,0,1.70', edge=2, hang=None),
                dict(node='TiedBack', label='Tied back', stem='hair_tied', folder='tied-back', fit='', cut='--zmin 1.45 --paint {paint}', low='',
                     tris=7600, centre='0,0,1.70', edge=2, hang=None),
            ],
            # the beards as the user preferred them: without the later ear carve, nose cut, extra smoothing or chart splits
            beards=[
                dict(node='Full', label='Full beard', stem='beard_full', folder='beard-full', fit='--beard',
                     cut='--zmin 1.45 --no-ears --paint {paint} --paint-smooth 3 --beard --no-nose', low='--no-split',
                     tris=7000, centre='0,-0.03,1.66', edge=2, hang=None),
                dict(node='Handlebar', label='Handlebar', stem='beard_goatee', folder='beard-goatee', fit='--beard',
                     cut='--zmin 1.45 --no-ears --paint {paint} --paint-smooth 3 --beard --no-nose', low='--no-split',
                     tris=5000, centre='0,-0.03,1.66', edge=2, hang=None),
            ],
            stubble='beard_full',                              # stubble.py: the footprint of this beard (None: no stubble)
        ),
    ),
    'human-female': dict(
        kit_id='meshy-human-female', body='female', raw='character-sheets/human/female/', build='human-female-kit/',
        dense='Meshy_AI_female_human_detailed.glb', low=None,          # no rigged export: joints are measured (meshy_joints.py)
        height=1.77,
        game_scale=1.0,
        dense_to_low=(1.77 / 1.902736, 0.951525 * 1.77 / 1.902736),    # raw sculpt is 1.902736 tall, soles at -0.951525
        layout_from='human-male',
        palms='forward',
        repose=True,                                   # repose.py turns the arms into the male kit's rest pose
        cloth_z=(0.6, 1.53), upper_hem_z=1.17,
        ear_box=(0.055, 1.61, 1.70, 0.0, 0.075), skull_z=1.55,
        # ref_dense.py -- qa/ref eyes_dense:0,0,1.664:0,-1,0:0.1127:1600,700  (work space)
        eye_outline=dict(mm_px=0.1127 * 1000 / 1600, z0=1.664,
                         upper=[(235, 402), (250, 385), (290, 355), (335, 332), (385, 317), (435, 312), (485, 312), (535, 325), (585, 340), (640, 362)],
                         lower=[(235, 402), (260, 407), (310, 407), (370, 417), (420, 425), (470, 422), (520, 407), (570, 392), (610, 377), (640, 362)],
                         iris=(442, 372, 70), qa_rows=(220, 500)),             # read by eye: the dark painted brow fools the automatic iris search
        eye_window=(0.03, 0.045, 1.664, 0.035),
        mouth_z=(1.56, 1.64),
        trunks_paint_in=(0.075, 0.095),               # her painted shorts end 4 cm below the kit's leg opening
        z_waist=1.04, z_hem=0.714, hands=(0.36, 1.06), skin_z=(0.12, 1.48, 0.66, 1.10),
        brow_zone=(1.668, 1.705, 0.006, 0.064, -0.045), keep_top=True,
        brow_stroke=(0.75, 0.35),                      # brows.py: her painted brow redrawn as a slimmer tapered stroke
        head_scale=None,                               # read from work/pose.npz
        brow_window=None,                              # from the male brow quads on this body
        sockets=dict(back=1.34, chest=1.32, belt=1.05, hip=0.98, hip_x=0.15, back_x=0.115),   # the male's, 4 cm lower (skeleton.py trunk shift)
        ear_fold=dict(rise=0.001, height=0.003, back=0.4, smooth=3),
        # hair: the same pieces as the male's (see there), cut from busts of her own bald head (head B). The hairline,
        # face and ear zones of hair_fit.py and hair_cut.py are the male's, carried to her head by the shared layout;
        # what is hers is below: heights in her space (her head sits about 5 cm lower), the cut that suits each style.
        # No beards or stubble (the user's choice).
        hair=dict(
            busts='human-female-hair/', date='2026-12-17', work='human-female-hair/build/work/', pieces='human-female-hair/build/',
            # tris: each piece, its scalp layer included, stays under the 8,000-triangle budget of a hair piece (ADR 0053,
            # build_kit.py checks it): the cut is reduced to about 7,900 less the scalp layer's triangles (494 to 606)
            styles=[
                # hangs down the upper back: kept where it stands 10 mm clear behind the neck and back; follows them (hang)
                dict(node='Braid', label='Braid', stem='hair_braid', folder='braid', fit='', cut='--zmin 1.50 --paint {paint} --hang 10 --feather 4',
                     low='--res 2048 --clean 0.1', tris=7280, centre='0,0,1.65', edge=2, hang=dict(blend=0.04), scalp=dict(close=2)),
                # covers her right ear (pushed out over it) and is tucked behind the left (--tuck); its ends by the jaw
                # follow the neck where they lie nearer it than the head, so a nod does not push them into the neck
                dict(node='Bob', label='Bob', stem='hair_bob', folder='bob', fit='',
                     cut='--zmin 1.50 --paint {paint} --union --cover-ears 3 --tuck --feather 4',
                     low='--res 2048 --clean 0.1', tris=7350, centre='0,0,1.65', edge=8, hang=dict(blend=0.04, tube=False), scalp=dict(close=2)),
                # paint finds the tapered sides and nape, the geometry the fringe over the brow
                dict(node='Pixie', label='Pixie', stem='hair_pixie', folder='pixie', fit='', cut='--zmin 1.50 --paint {paint} --union --feather 4',
                     low='--clean 0.1', tris=7240, centre='0,0,1.65', edge=2, hang=None, scalp=dict(close=2)),
                dict(node='Bun', label='Bun', stem='hair_bun', folder='bun', fit='', cut='--zmin 1.50 --feather 4',
                     low='--clean 0.1', tris=7270, centre='0,0,1.65', edge=6, hang=None, scalp=dict(close=2)),
            ],
            beards=[], stubble=None),
    ),
}

NAME = os.environ.get('KIT_BODY', 'human-male')
BODY = BODIES[NAME]
KIT = ART + '/' + BODY['build']
RAW = ART + '/' + BODY['raw']
# the body whose index choices (topology, regions, loops) this body reuses; its build directory
REF_KIT = ART + '/' + BODIES[BODY['layout_from']]['build'] if BODY['layout_from'] else None
