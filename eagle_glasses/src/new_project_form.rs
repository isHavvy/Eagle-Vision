use bevy::feathers::controls::{FeathersButton, FeathersTextInput, FeathersTextInputContainer};
use bevy::input_focus::AutoFocus;
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::prelude::*;
use bevy::feathers::display::{caption, label};

use bevy_form::prelude::*;
use bevy_form::field::readers::ReadEditableText;
use eagle_squak::id_allocator::AspectIdAllocator;
use eagle_squak::protocol::ClientHello ;
use eagle_vision::engine::spawn_single_client_engine;
use eagle_vision::init::NewProjectSettings;

use crate::{ClientIdAllocator, EagleVisionClient, OpenProject};
use crate::layout::ReplaceMainContentExt as _;

const PROJECT_NAME_FIELD: &str = "project name field";
const LOCALE_FIELD: &str = "locale field";
const USERNAME_FIELD: &str = "username field";

pub fn new_project_form_scene() -> impl Scene {
    bsn! {
        #NewProjectForm
        TabGroup
        on(on_new_project_submit)
        Node {
            flex_direction: FlexDirection::Column,
        }

        Children [
            @caption("New Project")

            --
            
            Node {
                flex_direction: FlexDirection::Row,
                margin: { px(4).all() },
            }

            Children [
                @label("Project Name")

                --

                @FeathersTextInputContainer {}
                Children [
                    @FeathersTextInput{
                        @visible_width: { Some(20.0) }
                    }
                    AutoFocus
                    FieldOf { form: #NewProjectForm, name: PROJECT_NAME_FIELD }
                    field_reader(ReadEditableText { discard_empty: true, ..default() })
                ]
            ]

            --

            Node {
                flex_direction: FlexDirection::Row,
                margin: { px(4).all() },
            }

            Children [
                @label("Locale")

                --

                @FeathersTextInputContainer {}
                
                Children [
                    @FeathersTextInput {
                        @visible_width: { Some(10.0) },
                    }
                    // Text::new("en-US")
                    FieldOf { form: #NewProjectForm, name: LOCALE_FIELD }
                    field_reader(ReadEditableText { discard_empty: true, ..default() })
                ]
            ]

            --

            Node {
                flex_direction: FlexDirection::Row,
                margin: { px(4).all() },
            }

            Children [
                @label("Your name")

                --

                @FeathersTextInputContainer {}

                Children [
                    @FeathersTextInput {
                        @visible_width: { Some(20.0) },
                    }
                    FieldOf { form: #NewProjectForm, name: USERNAME_FIELD }
                    field_reader(ReadEditableText { discard_empty: true, ..default() })
                ]
            ]

            --

            @FeathersButton
            FormButton::Submit(#NewProjectForm)
            Text::new("Create Project")
        ]
    }
}

fn on_new_project_submit(
    form: On<Submit>,
    mut commands: Commands,
) {
    let mut init_settings = NewProjectSettings::new();

    if let Some(project_name) = form.value::<String>(PROJECT_NAME_FIELD) {
        init_settings.set_project_name(project_name);
    }

    if let Some(locale) = form.value::<String>(LOCALE_FIELD) {
        init_settings.set_base_locale(locale);
    }

    if let Some(username) = form.value::<String>(USERNAME_FIELD) {
        init_settings.set_creator(username);
    }

    let hello = ClientHello {
        username: form.value::<String>(USERNAME_FIELD),
        locales: form.value::<String>(LOCALE_FIELD).map(|code| vec![code]).unwrap_or(vec![]),
        ..Default::default()
    };

    commands.queue(|world: &mut World| {
        match spawn_single_client_engine(init_settings, hello) {
            Ok(connection) => {
                if let Some(allocator) = AspectIdAllocator::new_from_server_welcome(&connection.welcome) {
                    world.insert_resource(ClientIdAllocator(allocator));
                }
                world.insert_resource(EagleVisionClient::new(connection.welcome.clone()));
                world.insert_non_send(OpenProject(connection));
                world.trigger(EvStarted);

                world.commands().replace_main_content(crate::layout::open_project_content());
            },

            Err(err) => {
                warn!("Failed to create project: {:?}", err);
            },
        }
    });
}

#[derive(Debug, Event)]
pub struct EvStarted;