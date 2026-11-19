use bevy::feathers::containers::{pane_body, pane_header};
use bevy::feathers::display::caption;
use bevy::prelude::*;

use eagle_squak::aspect::AspectId;
use eagle_squak::protocol::subscription::AspectData;
use eagle_squak::query::SquakQuery as SquakQuery;

use crate::subscriptions::{DiffEvent, SnapshotEvent, SubscriptionData, Watches};

pub struct LocalesEditorPlugin;

impl Plugin for LocalesEditorPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, render_locale_list);
    }
}

/// Marks the text span that lists the locale codes.
#[derive(Component, Clone, Copy, Default)]
pub struct LocaleListText;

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
            @pane_header() Children [
                @caption("Locales")
            ]
            --
            @pane_body() Children [
                LocaleListText
                @caption("Loading locales...")
            ]
        ]
    }
}

/// Renders the list of locale codes from the subscription data.
/// Only runs when the underlying subscription data actually changes.
pub fn render_locale_list(
    panes: Query<(&SubscriptionData, &Children), Changed<SubscriptionData>>,
    bodies: Query<&Children>,
    mut texts: Query<&mut Text, With<LocaleListText>>,
) {
    for (data, children) in &panes {
        // Extract codes from the untyped AspectData map
        let mut codes: Vec<&str> = data.items.values().filter_map(|d| match d {
            AspectData::Locale(locale) => Some(locale.code.as_str()),
            _ => None,
        }).collect();
        
        codes.sort_unstable();
        let rendered = if codes.is_empty() {
            "No locales found.".to_string()
        } else {
            codes.join("\n")
        };

        // Find the text child within the pane's body and update it
        for body in children.iter().filter_map(|c| bodies.get(c).ok()) {
            for text_entity in body.iter() {
                if let Ok(mut text) = texts.get_mut(text_entity) {
                    **text = rendered.clone();
                }
            }
        }
    }
}

pub fn on_snapshot(
    event: On<SnapshotEvent>,
) {

}

pub fn on_diff(
    event: On<DiffEvent>,
) {

}