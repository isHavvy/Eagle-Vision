use bevy::feathers::dark_theme::create_dark_theme;
use bevy::feathers::theme::UiTheme;
use bevy::log::{Level, LogPlugin};
use bevy::prelude::*;
use bevy::feathers::FeathersPlugins;

use bevy_form::FormPlugin;
use eagle_squak::id::EagleVisionId;
use eagle_squak::id_allocator::AspectIdAllocator;
use eagle_squak::protocol::{ClientRequest, RequestId, ServerMessage, ServerWelcome, Snapshot, subscription::Diff};
use eagle_vision::engine::SingleStartupChannelsClientConnection as EvConnection;

use crate::subscriptions::{DiffEvent, SubscriberRegistry};
use crate::{panel::squak::SquakLog};

pub mod layout;
pub mod new_project_form;
pub mod panel;
pub mod project_editor;
pub mod project_name;
pub mod subscriptions;

fn main() {
    let default_plugins = DefaultPlugins
    .set(LogPlugin {
        level: Level::WARN,
        filter: "wgpu=error,eagle_glasses=debug,eagle_vision=debug,eagle_squak=debug".to_string(),
        custom_layer: |_| None,
        fmt_layer: |_| None,
    })
    .set(WindowPlugin {
        primary_window: Some(Window {
            title: "My Game Title".into(),
            ..default()
        }),
        ..default()
    })
    ;

    App::new()
    .add_plugins(default_plugins)
    .add_plugins(FeathersPlugins)
    .add_plugins(FormPlugin)
    .add_plugins(subscriptions::SubscriptionsPlugin)
    .add_plugins(layout::LayoutPlugin)
    .add_plugins(project_name::ProjectNamePlugin)
    .add_plugins(panel::squak::SquakLogPlugin)
    .insert_resource(UiTheme(create_dark_theme()))
    .add_systems(Startup, spawn_layout_and_camera.spawn())
    .add_systems(Update, (
        drain_eagle_vision_messages,
        update_window_title,
    ))
    .configure_sets(Update, panel::squak::SquakTrafficSet.after(drain_eagle_vision_messages))
    .run();
}

fn spawn_layout_and_camera() -> impl SceneList {
    bsn_list! {
        Camera2d
        --
        @layout::app_layout_scene()
    }
}

#[derive(Debug)]
pub struct OpenProject(EvConnection);

impl std::ops::Deref for OpenProject {
    type Target = EvConnection;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for OpenProject {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

#[derive(Resource)]
pub struct EagleVisionClient {
    pub welcome: ServerWelcome,
    next_request: u64,
    subscribers: SubscriberRegistry,
}

impl EagleVisionClient {
    pub fn new(welcome: ServerWelcome) -> Self {
        Self {
            welcome,
            next_request: 1,
            subscribers: SubscriberRegistry::new(),
        }
    }

    pub fn next_request_id(&mut self) -> RequestId {
        let id = RequestId(self.next_request);
        self.next_request += 1;
        id
    }
}

#[derive(Debug, Clone, Copy, Component)]
pub(crate) struct Aspect {
    #[expect(unused)] id: EagleVisionId,
}

fn drain_eagle_vision_messages(
    mut commands: Commands,
    project: If<NonSend<OpenProject>>,
    client: If<Res<EagleVisionClient>>,
    mut squak_log: ResMut<SquakLog>,
) {
    while let Ok(message) = project.0.channels.messages.try_recv() {
        squak_log.record_incoming(&message);

        match message {
            ServerMessage::Snapshot { id: _id, snapshot: Snapshot {sub_id, items }} => {
                // #TODO(Havvy): This code should be in subscriptions.rs
                if let Some(sub_id) = sub_id {
                    if let Some(subscriber) = client.subscribers.get(sub_id) {
                        commands.trigger(subscriptions::SnapshotEvent {
                            subscriber,
                            snapshot: items,
                        });
                    }
                }

                // #TODO(Havvy): Send snapshot information to requestor as well, somehow.
            }

            ServerMessage::SubscriptionDiff { sub_id, diff: Diff { added, modified, removed } } => {
                // #[TODO(Havvy)]: This code should be in subscriptions.rs
                if let Some(subscriber) = client.subscribers.get(sub_id) {
                    commands.trigger(DiffEvent { subscriber, added, modified, removed });
                }
            }

            ServerMessage::CommandComplete { id } => {
                info!("EagleVision request complete: {:?}", id);
            }

            ServerMessage::RequestRejected { rejection } => {
                warn!("EagleVision request rejected: {:?}", rejection);
            }
        }
    }
}

fn update_window_title(
    project_name: Res<project_name::ProjectNameCache>,
    mut windows: Query<&mut Window>,
) {
    if !project_name.is_changed() {
        // return;
    }

    let Ok(mut window) = windows.single_mut() else {
        return;
    };

    window.title = if project_name.contains_name() {
        format!("Eagle Glasses - {}", project_name.display_name())
    } else {
        "Eagle Glasses".to_string()
    };
}

/// Sends a request to the currently open engine
///
/// This is the only way this client should reach `channels.requests`.
pub struct SendEvCommand(pub ClientRequest);

impl Command for SendEvCommand {
    type Out = Result<(), std::sync::mpsc::SendError<ClientRequest>>;

    fn apply(self, world: &mut World) -> Self::Out {
        world.resource_mut::<SquakLog>().record_outgoing(&self.0);
        world.non_send::<OpenProject>().channels.requests.send(self.0)
    }
}

#[derive(Debug, Resource)]
pub struct ClientIdAllocator(AspectIdAllocator);