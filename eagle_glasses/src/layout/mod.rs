use bevy::prelude::*;
use bevy::feathers::containers::{pane_body, pane_header};
use bevy::feathers::display::caption;
use bevy::feathers::theme::{ThemeBackgroundColor, ThemeBorderColor};
use bevy::feathers::tokens;
use bevy::ui_widgets::Activate;
use bevy::scene::SpawnSceneError;
use bevy::feathers::controls::{FeathersButton, FeathersMenu, FeathersMenuButton, FeathersMenuDivider, FeathersMenuItem, FeathersMenuPopup};

use crate::new_project_form::new_project_form_scene;

mod tabs;
use tabs::{editor_tabs, info_tabs};

pub struct LayoutPlugin;

impl Plugin for LayoutPlugin {
    fn build(&self, app: &mut App) {
        app
        .add_systems(Update, (
            tabs::update_tab_styles,
            update_project_explorer_name,
        ))
        ;
    }
}

#[derive(Debug, Clone, Copy, Default, Component)]
struct MainContent;

#[derive(Component, Clone, Copy, Default)]
pub struct ProjectExplorer;

/// Marks the text span in the Project Explorer body that shows the project name.
#[derive(Component, Clone, Copy, Default)]
pub struct ProjectExplorerName;

struct ReplaceMainContentCommand {
    contents: Box<dyn Scene>,
}

impl Command for ReplaceMainContentCommand {
    type Out = Result<(), SpawnSceneError>;

    fn apply(self, world: &mut World) -> Self::Out {
        let main_content = world
            .query_filtered::<Entity, With<MainContent>>()
            .single(world)
            .expect("Replace main content command called when there is no main content.");

        let new_contents = world.spawn_scene(self.contents)?.id();
        world.commands().entity(main_content).despawn_children().add_child(new_contents);

        Ok(())
    }
}

pub trait ReplaceMainContentExt {
    fn replace_main_content(&mut self, contents: impl Scene);
}

impl ReplaceMainContentExt for Commands<'_, '_> {
    fn replace_main_content(&mut self, contents: impl Scene) {
        self.queue(ReplaceMainContentCommand {
            contents: Box::new(contents) as Box<dyn Scene>
        });
    }
}

pub fn app_layout_scene() -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
        }

        Children [
            #MainMenu
            @menu_bar()

            --

            #MainContent
            MainContent
            Node {
                width: percent(100),
                align_items: AlignItems::CenterSafe,
                justify_content: JustifyContent::CenterSafe,
                flex_grow: 1.0,
            }
            Children [
                @splash_scene()
            ]

            --

            #StatusBar
            Node {
                height: px(20),
            }
        ]
    }
}

fn menu_bar() -> impl Scene {
    bsn! {
        Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            padding: { px(4).all() },
            column_gap: px(8),
        }
        ThemeBackgroundColor(tokens::PANE_HEADER_BG)
        Children [
            @FeathersMenu
            Children [
                @FeathersMenuButton {
                    @caption: bsn! { @caption("File") }
                }
                --
                @FeathersMenuPopup
                Children [
                    @FeathersMenuItem {
                        @caption: bsn! { @caption("New Project...") }
                    }
                    on(|_: On<bevy::ui_widgets::Activate>| {
                        info!("New Project clicked");
                    })
                    --
                    @FeathersMenuItem {
                        @caption: bsn! { @caption("Open Project...") }
                    }
                    on(|_: On<bevy::ui_widgets::Activate>| {
                        info!("Open Project clicked");
                    })
                    --
                    @FeathersMenuDivider
                    --
                    @FeathersMenuItem {
                        @caption: bsn! { @caption("Close Project") }
                    }
                    on(|_: On<bevy::ui_widgets::Activate>| {
                        info!("Close Project clicked");
                    })
                    --
                    @FeathersMenuDivider
                    --
                    @FeathersMenuItem {
                        @caption: bsn! { @caption("Exit") }
                    }
                    on(|_: On<bevy::ui_widgets::Activate>| {
                        info!("Exit clicked");
                    })
                ]
            ]
            --
            @FeathersMenu
            Children [
                @FeathersMenuButton {
                    @caption: bsn! { @caption("Edit") }
                }
                --
                @FeathersMenuPopup
                Children [
                    @FeathersMenuItem {
                        @caption: bsn! { @caption("Undo") }
                    }
                    on(|_: On<bevy::ui_widgets::Activate>| {
                        info!("Undo clicked");
                    })
                    --
                    @FeathersMenuItem {
                        @caption: bsn! { @caption("Redo") }
                    }
                    on(|_: On<bevy::ui_widgets::Activate>| {
                        info!("Redo clicked");
                    })
                ]
            ]
            --
            @FeathersMenu
            Children [
                @FeathersMenuButton {
                    @caption: bsn! { @caption("View") }
                }
                --
                @FeathersMenuPopup
                Children [
                    @FeathersMenuItem {
                        @caption: bsn! { @caption("All Locales") }
                    }
                    on(|_: On<bevy::ui_widgets::Activate>| {
                        info!("All Locales clicked");
                    })
                    --
                    @FeathersMenuItem {
                        @caption: bsn! { @caption("Toggle Sidebar") }
                    }
                    on(|_: On<bevy::ui_widgets::Activate>| {
                        info!("Toggle Sidebar clicked");
                    })
                ]
            ]
            --
            @FeathersMenu
            Children [
                @FeathersMenuButton {
                    @caption: bsn! { @caption("Project") }
                }
                --
                @FeathersMenuPopup
                Children [
                    @FeathersMenuItem {
                        @caption: bsn! { @caption("Metadata") }
                    }
                    on(|_: On<bevy::ui_widgets::Activate>| {
                        info!("Project Metadata clicked");
                    })
                    --
                    @FeathersMenuItem {
                        @caption: bsn! { @caption("Settings") }
                    }
                    on(|_: On<bevy::ui_widgets::Activate>| {
                        info!("Project Settings clicked");
                    })
                ]
            ]
        ]
    }
}

fn splash_scene() -> impl Scene {
    bsn! {
        Node {
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
        }

        Children [
            Node {
                margin: UiRect::new(px(0), px(0), px(0), px(20))
                align_self: AlignSelf::Center,
            }
            Text::new("No open project? Create a new project?")

            --

            Node {
                align_self: AlignSelf::Center,
            }
            @FeathersButton {}
            Text::new("New project")
            on(on_new_project_activate)
        ]
    }
}

pub fn open_project_content() -> impl Scene {
    bsn! {
        Node {
            align_self: AlignSelf::Stretch,
            flex_grow: 1.0,
            flex_direction: FlexDirection::Row,
        }
        
        Children [
            @sidebar()
            --
            @content_pane()
        ]
    }
}

fn sidebar() -> impl Scene {
    bsn! {
        Node {
            width: px(250),
            min_width: px(200),
            max_width: px(400),
            flex_direction: FlexDirection::Column,
            border: { px(1).right() },
        }
        ThemeBorderColor(tokens::PANE_HEADER_BORDER)
        ProjectExplorer
        Children [
            @pane_header() Children [
                ProjectExplorerName
                @caption("Project Explorer")
            ]
            --
            @pane_body()
            Children [
                @caption("Todo")
            ]
        ]
    }
}

pub fn update_project_explorer_name(
    project_name: Res<crate::project_name::ProjectNameCache>,
    mut names: Query<&mut Text, With<ProjectExplorerName>>,
) {
    if !project_name.is_changed() {
        return;
    }

    for mut text in &mut names {
        **text = project_name.display_name().to_string();
    }
}

fn content_pane() -> impl Scene {
    bsn! {
        Node {
            flex_grow: 1.0,
            flex_direction: FlexDirection::Column,
        }
        Children [
            @editor_tabs()
            --
            @info_tabs()
        ]
    }
}

fn on_new_project_activate(
    _event: On<Activate>,
    mut commands: Commands,
) {
    commands.replace_main_content(new_project_form_scene());
}