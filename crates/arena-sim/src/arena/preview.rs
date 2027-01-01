//! What a cast would reach as the arena stands (ADR 0194), for drawing a
//! spell's true shape: the placement and the units come from the functions
//! that resolve casts, never from a second reading of the rules.

use super::{Arena, Position, SpellId, area_anchor, area_units, cast_placement, found_anchors};
use crate::area::{Placement, Shape};
use crate::casting::PreparedCast;

/// `actor`'s spell as it would land now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    /// The farthest and nearest its target or ground point may be, in mm.
    /// Both 0 for a spell cast on or around the caster.
    pub range: u32,
    pub min_range: u32,
    /// Its area and each place it acts; no place for a single-target spell.
    pub shape: Option<Shape>,
    pub places: Vec<Placement>,
    /// Who it would reach, in the order its effects apply.
    pub units: Vec<usize>,
}

impl Arena {
    /// What `actor`'s `spell` at `target` or `point` would reach if it
    /// landed now, whether or not the cast would be allowed
    /// ([`Self::can_cast`] says that). `None` for a missing actor or
    /// target.
    pub fn preview(
        &self,
        actor: usize,
        spell: SpellId,
        target: Option<usize>,
        point: Option<Position>,
    ) -> Option<Preview> {
        let fighter = self.fighters.get(actor)?;
        if target.is_some_and(|target| target >= self.fighters.len()) {
            return None;
        }
        let def = fighter.spell(spell);
        let mut preview = Preview {
            range: u32::from(def.range),
            min_range: u32::from(def.min_range),
            shape: def.area.as_ref().map(|area| area.shape),
            places: Vec::new(),
            units: Vec::new(),
        };
        let Some(area) = def.area.clone() else {
            preview.units.extend(target);
            return Some(preview);
        };
        let anchor = area_anchor(&self.fighters, actor, spell, target);
        let prepared = PreparedCast {
            spell: def,
            caster_id: actor,
            target_id: target,
            point,
            turn: 0,
            spent: 0,
            consumed: 0,
        };
        let place = cast_placement(actor, &prepared, &self.fighters, anchor)?;
        if area.around_anchors() {
            preview.places.extend(
                found_anchors(&self.fighters, actor, spell, target, &[])
                    .into_iter()
                    .map(|index| Placement {
                        centre: fighter.anchors[index].centre,
                        ..place
                    }),
            );
        } else {
            preview.places.push(place);
        }
        for at in &preview.places {
            for unit in area_units(
                actor,
                &area,
                at,
                usize::from(area.max_targets),
                &self.fighters,
                (&self.slots, &self.layout),
            ) {
                if !preview.units.contains(&unit) {
                    preview.units.push(unit);
                }
            }
        }
        Some(preview)
    }
}
