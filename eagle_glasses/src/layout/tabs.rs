use bevy::ecs::template::EntityTemplate;
use bevy::prelude::*;
use bevy::feathers::display::caption;
use bevy::feathers::theme::{ThemeBackgroundColor, ThemeBorderColor};
use bevy::feathers::tokens;
use bevy::picking::cursor::EntityCursor;
use bevy::picking::hover::Hovered;
use bevy::ui::Selected;
use bevy::ui_widgets::{SelectedTab, Tab, TabList, ValueChange};

use crate::panel::locales_editor::locales_editor_scene;
use crate::panel::squak::squak_panel;
use crate::project_editor::change_project_name_pane;

fn tab_strip() -> impl Scene {
    bsn! {
        Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Stretch,
            flex_shrink: 0.0,
            min_height: px(28),
        }
        TabList
        ThemeBackgroundColor(tokens::PANE_HEADER_BG)
    }
}

fn tab_header(label: &'static str) -> impl Scene {
    bsn! {
        Tab
        Hovered
        Node {
            min_height: px(28),
            padding: UiRect::axes(px(12), px(6)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
        }
        EntityCursor::System(bevy::window::SystemCursorIcon::Pointer)
        Children [
            @caption(label)
        ]
    }
}

pub fn update_tab_styles(
    theme: Res<bevy::feathers::theme::UiTheme>,
    mut tabs: Query<(&Hovered, Has<Selected>, &mut BackgroundColor), With<Tab>>,
) {
    for (hovered, selected, mut bg) in &mut tabs {
        let token = match (selected, hovered.get()) {
            (true, _) => tokens::PANE_BODY_BG,
            (false, true) => tokens::BUTTON_BG_HOVER,
            (false, false) => tokens::PANE_HEADER_BG,
        };
        bg.0 = theme.color(&token);
    }
}

#[derive(Clone, Copy, Default, Component)]
pub struct EditorTab;

#[derive(Clone, Copy, Component, FromTemplate)]
pub struct EditorPanel {
    tab: Entity,
}

pub(super) fn editor_tabs() -> impl Scene {
    bsn! {
        Node {
            flex_grow: 1.0,
            min_height: px(100),
            flex_direction: FlexDirection::Column,
        }
        Children [
            @tab_strip()
            SelectedTab(Option::Some(#WelcomeTab))
            on(bevy::ui_widgets::tablist_self_update)
            on(on_editor_tab_selected)
            Children [
                #ProjectNameTab
                Node {
                    display: Display::Flex,
                }
                @tab_header("Project Name")
                EditorTab
                --
                #LocalesTab
                @tab_header("Locales")
                EditorTab
            ]
            --
            @editor_panel(#ProjectNameTab, change_project_name_pane())
            --
            @editor_panel(#LocalesTab, locales_editor_scene())
        ]
    }
}

pub(super) fn on_editor_tab_selected(
    change: On<ValueChange<Option<Entity>>>,
    mut panel_query: Query<(Entity, &EditorPanel, &mut Node)>
) {
    for (_eid, panel, mut node) in panel_query.iter_mut() {
        let display = if change.value.map(|tab| tab == panel.tab).unwrap_or(false) {
            Display::Flex
        } else {
            Display::None
        };

        node.display = display
    }
}

fn editor_panel(tab: EntityTemplate, contents: impl Scene) -> impl Scene {
    bsn! {
        Node {
            display: Display::None,
            flex_grow: 1.0,
            padding: { px(8).all() },
            border: UiRect {
                left: px(1),
                right: px(1),
                bottom: px(1),
            },
        }

        EditorPanel {
            tab
        }

        ThemeBackgroundColor(tokens::PANE_BODY_BG)
        BorderColor::all(Color::BLACK)

        Children [
            @contents
        ]
    }
}

#[derive(Component, Clone, Copy, Default)]
pub struct InfoTab;

pub(super) fn info_tabs() -> impl Scene {
    bsn! {
        Node {
            height: px(200),
            min_height: px(100),
            max_height: px(400),
            flex_direction: FlexDirection::Column,
            border: { px(1).top() },
        }
        ThemeBorderColor(tokens::PANE_HEADER_BORDER)
        Children [
            @tab_strip()
            SelectedTab(Option::Some(#OutputTab))
            on(bevy::ui_widgets::tablist_self_update)
            Children [
                @tab_header("Squak")
                InfoTab
            ]
            --
            @info_panel()
            Children [
                @squak_panel()
            ]
        ]
    }
}

fn info_panel() -> impl Scene {
    bsn! {
        Node {
            flex_grow: 1.0,
            padding: { px(8).all() },
        }
        ThemeBackgroundColor(tokens::PANE_BODY_BG)
    }
}