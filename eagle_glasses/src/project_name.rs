use bevy::prelude::*;
use eagle_squak::id::{EagleVisionId, LocaleId};
use eagle_squak::protocol::subscription::{AspectData, AspectWithId, TextSnapshot};
use eagle_squak::query::SquakQuery;

use crate::new_project_form::EvStarted;
use crate::subscriptions::{DiffEvent, SnapshotEvent, Watches};

pub struct ProjectNamePlugin;

impl Plugin for ProjectNamePlugin {
    fn build(&self, app: &mut App) {
        app
        .init_resource::<ProjectNameCache>()
        .add_observer(on_ev_started)
        ;
    }
}

#[derive(Debug)]
struct ProjectName {
    id: EagleVisionId,
    locale: LocaleId,
    // #[TODO(Havvy): code: String,
    value: String,
}

#[derive(Debug, Default, Resource)]
pub struct ProjectNameCache {
    name: Option<ProjectName>,
}

impl ProjectNameCache {
    pub fn contains_name(&self) -> bool {
        self.name.is_some()
    }

    pub fn display_name(&self) -> &str {
        match self.name {
            Some(ProjectName { ref value, .. }) => value,
            None => "Untitled Project",
        }
    }

    fn set(&mut self, id: EagleVisionId, locale: LocaleId, value: String) {
        if let Some(_) = self.name {
            error!("Rewriting project name with entirely new id. This shouldn't happen!");
        }

        self.name = Some(ProjectName { id, locale, value });
    }

    fn update(&mut self, locale: LocaleId, value: String) {
        let Some(ref mut name) = self.name else {
            error!("Updating project name before it exists.");
            return;
        };

        name.locale = locale;
        name.value = value;
    }

    fn id(&self) -> Option<EagleVisionId> {
        self.name.as_ref().map(|name| name.id)
    }
}


pub fn on_ev_started(
    _event: On<EvStarted>,
    mut commands: Commands,
) {
    commands.spawn_scene(bsn! {
        ~{ Watches(SquakQuery::ProjectName) }
        on(on_project_name_snapshot)
        on(on_project_name_diff)
    });
}

fn handle_added(added: &[AspectWithId], cache: &mut ResMut<ProjectNameCache>) {
    match added {
        [] => {
            // No project name found.
        },

        [AspectWithId { id, aspect: AspectData::Text(TextSnapshot { locale, value }) }] => {
            cache.set(*id, *locale, value.clone());
        },

        [_] => {
            error!("Subscription to project name returned non-text aspect.");
        }

        _ => {
            error!("Subscription to project name returned more than one item.");
        }
    }
}

pub fn on_project_name_snapshot(
    event: On<SnapshotEvent>,
    mut cache: ResMut<ProjectNameCache>,
) {
    info!("Snapshot received");
    handle_added(&event.snapshot[..], &mut cache);
}

pub fn on_project_name_diff(
    event: On<DiffEvent>,
    mut cache: ResMut<ProjectNameCache>,
) {
    info!("Diff received");
    handle_added(&event.added[..], &mut cache);

    for AspectWithId { id, aspect } in event.modified.iter() {
        if let Some(cache_id) = cache.id() && *id == cache_id {
            let AspectData::Text(TextSnapshot { locale, value }) = aspect else { continue; };
            cache.update(*locale, value.clone());
        }
    }
}