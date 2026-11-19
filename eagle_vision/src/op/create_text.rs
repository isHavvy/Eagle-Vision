use eagle_squak::id::TextId;

use crate::aspect::editor::LastEditedBy;
use crate::bevy::prelude::*;
use crate::engine_plugin::{MayWrite, PreferredLocale, WhoEdits};
use super::{OpCompleted, op_item};

op_item!(CreateText, CreateTextMessage, on_create_text {
    id: new TextId,
    may_write: try_client MayWrite,
    locale: client PreferredLocale,
    editor: client WhoEdits,
    text: valid String,
});

pub(crate) fn on_create_text(event: On<CreateText>, mut commands: Commands) {
    commands.spawn_text(event.id, (event.locale, event.text.clone()))
    .insert(LastEditedBy(event.editor));
    commands.link_reference(event.id, event.editor);
    commands.link_reference(event.id, event.locale);
    commands.trigger(OpCompleted { op: event.op });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aspect::Aspect;
    use crate::aspect::text::Text;
    use crate::aspect::editor::LastEditedBy;
    use crate::op::{OpCompleted, OpRejected};
    use crate::op::test_util::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    #[test]
    fn on_create_text_spawns_text_and_completes() {
        let mut world = world_with_ids();
        world.add_observer(on_create_text);

        let id = client().next_text();
        let op_entity = world.spawn_empty().id();

        // Track terminal events via shared flags
        let completed = Arc::new(AtomicBool::new(false));
        let rejected = Arc::new(AtomicBool::new(false));

        let completed_flag = completed.clone();
        world.entity_mut(op_entity).observe(move |_: On<OpCompleted>| {
            completed_flag.store(true, Ordering::SeqCst);
        });

        let rejected_flag = rejected.clone();
        world.entity_mut(op_entity).observe(move |_: On<OpRejected>| {
            rejected_flag.store(true, Ordering::SeqCst);
        });

        world.trigger(CreateText {
            op: op_entity,
            id,
            locale: EN,
            editor: EDITOR,
            text: "hello".into(),
            may_write: (),
        });
        world.flush();

        // Assert the text entity was actually created.
        let mut q = world.query::<(&Text, &LastEditedBy, &Aspect)>();
        let (text, edited_by, aspect) = q.single(&world).unwrap();
        assert_eq!(text.get_value(EN), Some("hello"));
        assert_eq!(edited_by.0, EDITOR);
        assert_eq!(aspect.id, id.as_untyped());

        // Assert events.
        assert!(completed.load(Ordering::SeqCst), "OpCompleted was not triggered");
        assert!(!rejected.load(Ordering::SeqCst), "OpRejected should not have been triggered");
    }
}