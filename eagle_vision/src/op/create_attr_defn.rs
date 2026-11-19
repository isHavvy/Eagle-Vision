use crate::bevy::prelude::*;
use eagle_squak::id::AttributeDefinitionId;

use crate::aspect::editor::LastEditedBy;
use crate::engine_plugin::{MayWrite, WhoEdits};
use super::{OpCompleted, op_item};

op_item! { CreateAttributeDefinition, CreateAttributeDefinitionMessage, on_create_attribute_definition {
    id: new AttributeDefinitionId,

    editor: client WhoEdits,
    may_write: gate_client MayWrite,
}}

pub(crate) fn on_create_attribute_definition(
    event: On<CreateAttributeDefinition>,
    mut commands: Commands,
) {
    commands.spawn_attribute_definition(event.id).insert((
        LastEditedBy(event.editor),
    ));
    commands.link_reference(event.id, event.editor);
    commands.trigger(OpCompleted { op: event.op });
}