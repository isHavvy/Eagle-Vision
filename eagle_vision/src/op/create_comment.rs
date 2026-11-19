use crate::bevy::prelude::*;
use eagle_squak::id::{EagleVisionId, CommentId, TextId};

use crate::engine_plugin::{MayWrite, WhoEdits};
use crate::aspect::editor::LastEditedBy;
use super::{OpCompleted, op_item};

op_item!(CreateComment, CreateCommentMessage, on_create_comment {
    comment: new CommentId,
    body: claim TextId,
    on: existing EagleVisionId,
    editor: client WhoEdits,
    may_write: gate_client MayWrite,
});

pub(crate) fn on_create_comment(
    event: On<CreateComment>,
    mut commands: Commands,
) {
    commands
    .spawn_comment(event.comment, event.body.as_aspected(), event.on)
    .insert(LastEditedBy(event.editor));

    commands.link_reference(event.comment, event.editor);
    commands.trigger(OpCompleted { op: event.op });
}

#[cfg(test)]
mod tests {
    use super::*;
    use eagle_squak::aspect::AspectId;
    use eagle_squak::link::OwnedLink;
    use crate::aspect::comment::{Comment, CommentOn};
    use crate::engine_plugin::AspectEntityMap;
    use crate::op::test_util::*;

    fn spawn_target(world: &mut World) -> EagleVisionId {
        let id = EagleVisionId::new(CLIENT, AspectId::Function, 0);
        spawn_mapped(world, id, ());
        id
    }

    #[test]
    fn on_create_comment_spawns_comment_and_completes() {
        let mut world = world_with_ids();
        world.add_observer(on_create_comment);

        let c = client();
        let body = c.next_text();
        let comment = c.next_comment();
        spawn_text(&mut world, body, "why");
        let on = spawn_target(&mut world);

        let op_entity = world.spawn_empty().id();
        let tracker = EventTracker::new();
        tracker.attach(&mut world, op_entity);

        world.trigger(CreateComment {
            op: op_entity,
            comment,
            body: OwnedLink(body),
            on,
            editor: EDITOR,
            may_write: (),
        });
        world.flush();

        // Verify spawned components
        let mut q = world.query::<(&Comment, &CommentOn, &LastEditedBy)>();
        let (data, attached, edited) = q.single(&world).unwrap();
        assert_eq!(data.body, body);
        assert_eq!(attached.0, on);
        assert_eq!(edited.0, EDITOR);

        // Verify IdEntityMap registration
        assert!(world.resource::<AspectEntityMap>().get(comment).is_some());

        tracker.assert_completed();
    }
}