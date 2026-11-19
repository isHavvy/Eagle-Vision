use bevy::feathers::controls::{
    FeathersButton, FeathersTextInput, FeathersTextInputContainer,
};
use bevy::feathers::display::label;
use bevy::prelude::*;
use bevy_form::prelude::*;
use bevy_form::field::readers::ReadEditableText;

use eagle_squak::protocol::{
    ClientRequest, ClientRequestBody,
};

use crate::{EagleVisionClient, SendEvCommand};

const PROJECT_NAME_FIELD: &str = "project name";

pub fn change_project_name_pane() -> impl Scene {
    bsn! {
        #ProjectNameForm
        on(on_project_name_submit)

        Node {
            align_self: AlignSelf::FlexStart,
            flex_direction: FlexDirection::Column,
        }

        Children [
            Node {
                flex_direction: FlexDirection::Row,
                margin: { px(4).all() },
            }

            Children [
                @label("Project Name")

                --

                @FeathersTextInputContainer {}
                Children [
                    @FeathersTextInput {
                        @visible_width: { Some(30.0) }
                    }

                    FieldOf { form: #ProjectNameForm, name: PROJECT_NAME_FIELD }
                    field_reader(ReadEditableText { discard_empty: true, ..default() })
                ]
            ]

            --

            @FeathersButton
            FormButton::Submit(#ProjectNameForm)
            Text::new("Rename Project")
        ]
    }
}

fn on_project_name_submit(
    form: On<Submit>,
    mut commands: Commands,
    mut client: ResMut<EagleVisionClient>,
) {
    let Some(name) = form.value::<String>(PROJECT_NAME_FIELD) else {
        return;
    };

    commands.queue(SendEvCommand(ClientRequest {
        id: client.next_request_id(),
        body: ClientRequestBody::SetProjectName { locale: None, name },
    }));
}