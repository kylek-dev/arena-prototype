# ADR 0074: Cherry maples in the planters

Date: 2026-12-07. **Status: proposed (implemented on `feat/hub-buildings`, pending the user's browser review)**. Builds on [ADR 0071](0071-clear-the-hub-for-new-art.md), which kept the four planters as placeholders until the trees.

## Context

The hub's four planters stand on the rules' columns 1–4, at (±16, ±16) m round the fountain. They are low kerbed rings of grass, kept so the columns that stop bodies are visible (art rule 7), and were meant to hold trees.

The user first asked for their Azure Night Tree there, reduced first. It went in at 5 m tall. Seen in game, the user found it too small and did not like its blue. They replaced it with their Realistic Cherry Maple: a red Japanese maple with a round canopy, made in the Meshy app from an image (7.6M triangles, 4K colour).

Both trees resisted the usual reduction (`decimate`, edge collapse to a triangle budget, keeping the source's UVs):

- **Tangled foliage.** Each tree is one connected surface, but its leaves knot into tens of thousands of loops. Blender's collapse keeps topology, so on the Azure tree it stopped at about 250k triangles. What it could collapse it took from the trunk, which went to a few flat shards.
- **Shattered UVs.** Meshy cut the trees' UVs into tiny charts, nearly one per triangle. meshoptimizer, told to keep UVs, stopped at about 550k. Told to ignore them, it reached the budget, but the trunk then sampled the leaves' colour.

## Decision

**Reduce the shape alone and bake the look back on (`rebake` in a recipe).** The build script exports the source's positions and lets meshoptimizer (`gltfpack -sa`, pinned and fetched through npx) reduce them freely to the budget. It then:

1. gives the reduced mesh its own UVs (smart projection);
2. bakes its colour and tangent-space normal maps from the full source in Cycles (selected to active, 4 cm reach);
3. carries on like any model: fit, materials, baked ambient occlusion, export.

**The tree (`maple-tree`).**

| Property | Value |
| --- | --- |
| Height | 8.5 m |
| Canopy | 8.7 × 7.4 m |
| Triangles | 64k (80k asked; meshoptimizer stops a little short) |
| Colour | 2048 px |
| Normal map | 1024 px |
| Occlusion | 1024 px |
| GLB | 8.0 MB |

- **Centred on its trunk.** The build puts the model's origin under the middle of its trunk, not under its canopy.
- **Base reach recorded.** The build records how far the trunk and roots reach below 0.6 m (`base` in `models.json`, 1.23 m).
- **Clearance.** The lowest leaves hang about 2.3 m above the paving.

**Placement.** The client stands one tree on each planter's soil, turned toward the fountain. A test checks:

- the base stays within the planter's soil (1.38 m), so the kerb, not the roots, shows where bodies stop;
- each tree faces the fountain;
- the tree is the size of a tree.

The rules do not change: the columns were already there.

## Consequences

- **Look.** The baked colour is the source's albedo. Fine relief beyond what a 64k mesh holds lives in the 1K normal map. Up close the leaves are faceted and a little of their red bleeds onto the branches next to them.
- **Overhang.** The canopies reach about 4.4 m from each planter: over the paving and the corner of the training yard's sand, never over the fountain.
- **Build dependency.** The build needs Node and npx. gltfpack is fetched once, then cached. Only recipes with `rebake` use it.
- **Download.** The tree adds one 8.0 MB GLB. It is loaded once and drawn four times, about 255k triangles in all.
- **For the user.** Other foliage from Meshy should go the same way: add `"rebake": True` to its recipe. The Azure Night Tree's recipe is gone and its GLB with it; its source stays under `assets/hub/source/new/meshy/`.
