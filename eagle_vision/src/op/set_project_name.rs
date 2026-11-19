use bevy::ecs::query::QuerySingleError;

use crate::aspect::Aspect;
use crate::aspect::editor::LastEditedBy;
use crate::aspect::text::Text;
use crate::aspect::metadata::ProjectName;
use crate::bevy::prelude::*;
use crate::engine_plugin::{EngineIdGen, MayWrite, PreferredLocale, WhoEdits};
use crate::op::{OpCompleted, op_item};

op_item!{SetProjectName, SetProjectNameMessage, on_set_project_name {
    name: valid String,
    editor: client WhoEdits,
    preferred_locale: client PreferredLocale,
    may_write: try_client MayWrite,
}}

pub(crate) fn on_set_project_name(
    event: On<SetProjectName>,
    mut commands: Commands,
    mut project_name_query: BevyQuery<(&Aspect, &mut Text, &mut LastEditedBy), With<ProjectName>>,
    ids: Res<EngineIdGen>,
) {
    match project_name_query.single_mut() {
        Ok((aspect, mut text, mut last_edited_by)) => {
            if let Some(added_locale) = text.upsert_value(event.preferred_locale, event.name.clone()) {
                commands.link_reference(aspect.id, added_locale);
            }
            let prev_editor = std::mem::replace(&mut last_edited_by.0, event.editor);
            commands.unlink_reference(aspect.id, prev_editor);
            commands.link_reference(aspect.id, event.editor);
        },
        Err(QuerySingleError::NoEntities(..)) => {
            let text_id = ids.next();
            commands
            .spawn_text(text_id, (event.preferred_locale, event.name.clone()))
            .insert((
                ProjectName,
                LastEditedBy(event.editor)
            ));

            commands.link_reference(text_id, event.editor);
            commands.link_reference(text_id, event.preferred_locale);
        },

        Err(QuerySingleError::MultipleEntities(..)) => unreachable!()
    }

    commands.trigger(OpCompleted { op: event.op });
}

#[cfg(test)]
mod tests {
    use super::*;
    use eagle_squak::id::{LocaleId, SourceId};
    use crate::aspect::Aspect;
    use crate::aspect::metadata::{BaseLocale, ProjectName};
    use crate::aspect::text::Text;
    use crate::engine_plugin::{EngineIdGen, AspectEntityMap};
    use crate::op::test_util::*;

    fn setup() -> World {
        let mut world = World::new();
        world.init_resource::<EngineIdGen>();
        world.init_resource::<AspectEntityMap>();

        let locale_id = LocaleId::new(SourceId(1), 0);
        let locale_eid = world.spawn((Aspect::new(locale_id), BaseLocale)).id();
        world.resource_mut::<AspectEntityMap>().insert(locale_id, locale_eid);

        world.add_observer(on_set_project_name);
        world
    }

    #[test]
    fn creates_name_when_missing_and_completes() {
        let mut world = setup();
        let op_entity = world.spawn_empty().id();
        let tracker = EventTracker::new();
        tracker.attach(&mut world, op_entity);

        world.trigger(SetProjectName {
            op: op_entity,
            name: "New Project".into(),
            editor: EDITOR,
            preferred_locale: LocaleId::new(SourceId(1), 0),
            may_write: (),
        });
        world.flush();

        let mut query = world.query_filtered::<(&Text, &LastEditedBy), With<ProjectName>>();
        let (text, edited_by) = query.single(&world).unwrap();
        assert_eq!(text.get_value(LocaleId::new(SourceId(1), 0)), Some("New Project"));
        assert_eq!(edited_by.0, EDITOR);

        tracker.assert_completed();
    }

    #[test]
    fn updates_existing_name_and_completes() {
        let mut world = setup();
        let locale = LocaleId::new(SourceId(1), 0);
        let text_id = world.resource::<EngineIdGen>().next_text();
        world.spawn((
            Aspect::new(text_id),
            Text::new(locale.as_ref_link(), "Old"),
            ProjectName,
        ));

        let op_entity = world.spawn_empty().id();
        let tracker = EventTracker::new();
        tracker.attach(&mut world, op_entity);

        world.trigger(SetProjectName {
            op: op_entity,
            name: "Updated".into(),
            editor: EDITOR,
            preferred_locale: locale,
            may_write: (),
        });
        world.flush();

        let mut q = world.query_filtered::<&Text, With<ProjectName>>();
        assert_eq!(q.single(&world).unwrap().get_value(locale), Some("Updated"));

        tracker.assert_completed();
    }
}