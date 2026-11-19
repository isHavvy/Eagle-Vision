use crate::{aspect::Aspect, bevy::prelude::*, engine_plugin::AspectEntityMap};
use bevy::{ecs::system::Command, log::error};
use smallvec::SmallVec;

use eagle_squak::id::EagleVisionId;

/// List of aspects this aspect references.
#[derive(Debug, Component, Default)]
pub(crate) struct References(pub SmallVec<[EagleVisionId; 2]>);

/// List of aspects that reference this aspect.
#[derive(Debug, Component, Default)]
pub(crate) struct Referrers(pub SmallVec<[EagleVisionId; 4]>);

impl<'w, 's> Commands<'w, 's> {
    pub fn link_reference(&mut self, referrer: impl Into<EagleVisionId>, references: impl Into<EagleVisionId>) {
        self.queue(AddReferenceLink { referrer: referrer.into(), referred: references.into() });
    }

    pub fn unlink_reference(&mut self, referrer: impl Into<EagleVisionId>, references: impl Into<EagleVisionId>) {
        self.queue(RemoveReferenceLink { referrer: referrer.into(), referred: references.into() });
    }
}

#[must_use]
#[derive(Debug)]
pub(crate) struct NewReference(pub EagleVisionId);

impl Into<EagleVisionId> for NewReference {
    fn into(self) -> EagleVisionId {
        self.0
    }
}

struct AddReferenceLink {
    /// The aspect that owns the reference.
    pub referrer: EagleVisionId,

    /// The aspect that the reference refers to.
    pub referred: EagleVisionId,
}

impl Command for AddReferenceLink {
    type Out = ();

    fn apply(self, world: &mut World) {
        let map = world.resource::<AspectEntityMap>();
        
        let Some(referrer_eid) = map.get(self.referrer) else {
            error!("Tried to add reference to non-existent aspect.");
            return;
        };

        let Some(referred_eid) = map.get(self.referred) else {
            error!("Tried to add a reference to a non-existent aspect.");
            return;
        };

        if let Some(mut refs) = world.get_mut::<References>(referrer_eid) {
            refs.0.push(self.referred);
        } else {
            // This should never happen.
        }

        if let Some(mut referrers) = world.get_mut::<Referrers>(referred_eid) {
            referrers.0.push(self.referrer);
        } else {
            // This should never happen.
        }
    }
}

struct RemoveReferenceLink {
    pub referrer: EagleVisionId,
    pub referred: EagleVisionId,
}

impl Command for RemoveReferenceLink {
    type Out = ();

    fn apply(self, world: &mut World) {
        let map = world.resource::<AspectEntityMap>();
        
        let Some(referrer_eid) = map.get(self.referrer) else {
            error!("Tried to add reference to non-existent aspect.");
            return;
        };

        let Some(referred_eid) = map.get(self.referred) else {
            error!("Tried to add a reference to a non-existent aspect.");
            return;
        };

        if let Some(mut refs) = world.get_mut::<References>(referrer_eid) {
            refs.0.retain(|&mut id| id != self.referred);
        }

        if let Some(mut referrers) = world.get_mut::<Referrers>(referred_eid) {
            referrers.0.retain(|&mut id| id != self.referrer);
        }
    }
}