use bevy::feathers::containers::{pane_body, pane_header};
use bevy::feathers::controls::{FeathersButton, FeathersTextInput, FeathersTextInputContainer};
use bevy::feathers::display::{caption, label};
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::prelude::*;

use bevy_form::button::FormButton;
use bevy_form::event::Submit;
use bevy_form::field::readers::ReadEditableText;
use bevy_form::field::{FieldOf, field_reader};
use eagle_squak::aspect::AspectId;
use eagle_squak::id::New;
use eagle_squak::protocol::{ClientRequest, ClientRequestBody};
use eagle_squak::protocol::subscription::{AspectData, AspectWithId, LocaleSnapshot};
use eagle_squak::query::SquakQuery as SquakQuery;

use crate::{Aspect, ClientIdAllocator, EagleVisionClient, SendEvCommand};
use crate::subscriptions::{DiffEvent, SnapshotEvent, Watches};

pub struct LocalesEditorPlugin;

impl Plugin for LocalesEditorPlugin {
    fn build(&self, _app: &mut App) {}
}

#[derive(Debug, Clone, Copy, Default, Component)]
struct LocalesPaneBody;

/// The editor pane for viewing project locales.
/// 
/// Simply spawning this entity (or adding it to a tab) automatically
/// subscribes to all locales. Despawning it ends the subscription.
pub fn locales_editor_scene() -> impl Scene {
    bsn! {
        // The magic: declares the query. The hook handles the rest.
        ~{Watches(SquakQuery::AllOfAspect(AspectId::Locale))}
        on(on_snapshot)
        on(on_diff)
        
        Node {
            flex_grow: 1.0,
            flex_direction: FlexDirection::Column,
        }

        Children [
            @pane_header()
            Children [
                @caption("Locales")
            ]

            --

            @pane_body()
            LocalesPaneBody
            Children [
                @caption("Loading locales...")
            ]

            --

            @new_locale_form()
        ]
    }
}

fn on_snapshot(
    event: On<SnapshotEvent>,
    mut commands: Commands,
    pane_entity_query: Query<Entity, With<LocalesPaneBody>>,
) {
    let pane_entity = pane_entity_query.single().unwrap();

    commands.entity(pane_entity).despawn_children();

    for AspectWithId { id, aspect } in &event.snapshot {
        let id = *id;

        if let AspectData::Locale(LocaleSnapshot { code }) = aspect {
            let code = code.clone();
            commands.spawn_scene(bsn! {
                ~ { Aspect { id } }
                Text::new(format!("* {code}"))
                ChildOf(pane_entity)
            });
        }
    }
}

fn on_diff(
    _event: On<DiffEvent>,
) {
    trace!("Locale diff occurred");
}

const LOCALE_CODE_FIELD: &str = "New Locale Code";

fn new_locale_form() -> impl Scene {
    bsn! {
        #NewLocaleForm
        TabGroup
        on(on_new_locale_submit)
        Node {
            flex_direction: FlexDirection::Column,
        }

        Children [
            @caption("New Locale")

            --

            Node {
                flex_direction: FlexDirection::Row,
                margin: { px(4).all() },
            }

            Children [
                @label("Code")

                --

                @FeathersTextInputContainer {}
                Children [
                    @FeathersTextInput{
                        @visible_width: { Some(20.0) }
                    }
                    FieldOf { form: #NewLocaleForm, name: LOCALE_CODE_FIELD }
                    field_reader(ReadEditableText { discard_empty: true, ..default() })
                ]
            ]

            --

            @FeathersButton
            FormButton::Submit(#NewLocaleForm)
            Text::new("Create Locale")
        ]
    }
}

fn on_new_locale_submit(
    event: On<Submit>,
    mut commands: Commands,
    mut client: ResMut<EagleVisionClient>,
    ids: Res<ClientIdAllocator>,
) {
    let code = match event.try_value::<String>(LOCALE_CODE_FIELD) {
        Ok(code) => code,
        Err(err) => {
            debug!("Couldn't get Code because {err:?}");
            return;
        },
    };

    let req_id = client.next_request_id();
    let locale_id = New(ids.0.next_locale());
    commands.queue(SendEvCommand(ClientRequest {
        id: req_id, body: ClientRequestBody::CreateLocale {
            id: locale_id,
            code,
        }
    }));
}