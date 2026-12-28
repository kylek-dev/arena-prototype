## 2026-12-20 — The left hand, and helper joints in the shoulders
- **Branch / Commit:** `auto/power-slash`
- **Base / PR:** `main`; no PR until the user has judged it in the game
- **Lane:** B (movement worked out with the user in a live Blender)
- **Task:** the user: a left-hand attack from a different angle; then "is our skeleton/rig/weights messed up?" and yes to repairing it on the real female.
- **Changes:** ADR 0145: a helper joint in each shoulder that the game turns, weights handed to it; a left cut from the side, hands in turn while blow follows blow; upper-body moves share the arms without letting the run through. No rule, server or wire change.
- **Checks Observed:** see the commit's gates; filmed natively from the game's camera; no browser was run by the agent.
- **Fresh-Eyes Review:** the user, live, in Blender.
- **Learnings:** Skin between two joints alone collapses when they turn far apart, however good its weights: measure the determinant of the blended matrix. Added joints at the end of a skin break no clip. Clips that part ways late (0.6 s) give a combo and a way home from one set of cuts.
- **Next Recommended Slice:** the user's verdict in the game; then level hips on the run.
