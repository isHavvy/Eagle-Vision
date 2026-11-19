//! Applies whatever the graph can represent; the diagnostics set
//! after ExecuteOps judges validity. An unresolved TagId is inserted
//! anyway (dangling refs are representable, like ExpressionKind::Missing,
//! and may resolve later in the batch). An unknown *target* is a no-op:
//! no entity means nowhere to put the component.
use crate::{bevy::prelude::*, engine_plugin::{MayWrite, WhoEdits}};

use eagle_squak::id::{AttributeDefinitionId, AttributeId, EagleVisionId};

use crate::aspect::editor::LastEditedBy;
use super::{OpCompleted, op_item};

op_item!(CreateAttribute, CreateAttributeMessage, on_create_attr {
    id: new AttributeId,
    definition: existing AttributeDefinitionId,
    on: existing EagleVisionId,
    editor: client WhoEdits,
    may_write: gate_client MayWrite,
});

pub(crate) fn on_create_attr(
    event: On<CreateAttribute>,
    mut commands: Commands,
) {
    commands.spawn_attribute(event.id, event.definition, event.on).insert(LastEditedBy(event.editor));
    commands.link_reference(event.id, event.definition);
    commands.link_reference(event.id, event.editor);
    commands.trigger(OpCompleted { op: event.op });
}

#[cfg(test)]
mod tests {
    use super::*;
    use eagle_squak::aspect::AspectId;
    use crate::aspect::attribute::Attribute;
    use crate::engine_plugin::AspectEntityMap;
use crate::op::test_util::*;

    #[test]
    fn on_apply_tag_spawns_attribute_and_completes() {
        let mut world = world_with_ids();
        world.add_observer(on_create_attr);

        let c = client();
        let attr_id = c.next_attribute();
        let def_id = c.next_attribute_definition();
        let target_id = EagleVisionId::new(CLIENT, AspectId::Function, 0);

        // Pre-spawn the definition and target so `existing` checks would pass
        // (but we're testing the handler, not validation, so just register them)
        spawn_mapped(&mut world, def_id, ());
        spawn_mapped(&mut world, target_id, ());

        let op_entity = world.spawn_empty().id();
        let tracker = EventTracker::new();
        tracker.attach(&mut world, op_entity);

        world.trigger(CreateAttribute {
            op: op_entity,
            id: attr_id,
            definition: def_id,
            on: target_id,
            editor: EDITOR,
            may_write: (),
        });
        world.flush();

        // Verify Attribute was spawned with correct fields
        let entity = world.resource::<AspectEntityMap>().get(attr_id).unwrap();
        let attr = world.get::<Attribute>(entity).unwrap();
        assert_eq!(attr.kind, def_id);
        assert_eq!(attr.on.0, target_id);

        // Verify LastEditedBy
        let edited = world.get::<LastEditedBy>(entity).unwrap();
        assert_eq!(edited.0, EDITOR);

        tracker.assert_completed();
    }
}