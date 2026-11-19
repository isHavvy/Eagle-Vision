//! A live log of Eagle Squak traffic between this editor and the engine.
//!
//! All outbound requests go through [`SendEvCommand`], which logs them as
//! it sends. Inbound messages are recorded by the message drain in `main.rs`
//! via [`SquakLog::record_incoming`]. Rows show a kind, an id, and the rest
//! of the message via the protocol types' `Debug` implementations.

use bevy::feathers::theme::ThemeTextColor;
use bevy::feathers::tokens;
use bevy::prelude::*;
use eagle_squak::protocol::{ClientRequest, ClientRequestBody, ServerMessage};

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SquakTrafficSet;

pub struct SquakLogPlugin;

impl Plugin for SquakLogPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SquakLog>()
            .add_systems(
                Update,
                drain_log_into_ui.in_set(SquakTrafficSet),
            );
    }
}

/// Maximum number of rows kept in the UI tree. Oldest are trimmed from the
/// front when exceeded.
const CAPACITY: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Message,
    Command,
    Error,
    Added,
    Changed,
    Removed,
    Snapshot,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Message => "Msg",
            Kind::Command => "Cmd",
            Kind::Error => "Err",
            Kind::Added => "Add",
            Kind::Changed => "Chg",
            Kind::Removed => "Rem",
            Kind::Snapshot => "Snp",
        }
    }

    fn token(self) -> bevy::feathers::theme::ThemeToken {
        match self {
            Kind::Error => tokens::BUTTON_PRIMARY_BG,
            Kind::Added => tokens::CHECKBOX_BG_CHECKED,
            Kind::Removed => tokens::MENUITEM_BG_PRESSED,
            _ => tokens::TEXT_DIM,
        }
    }
}

/// One row waiting to be spawned into the UI.
struct PendingRow {
    kind: Kind,
    id: String,
    data: String,
}

/// Drain buffer for squak traffic. Rows are pushed here by record sites and
/// consumed each frame by [`drain_log_into_ui`], which spawns them under
/// [`SquakLogRows`] and trims overflow using `Children::len()`.
#[derive(Resource, Default)]
pub struct SquakLog {
    pending: Vec<PendingRow>,
}

impl SquakLog {
    pub fn record_outgoing(&mut self, request: &ClientRequest) {
        let id = format!("{}", request.id.0);
        let data = match &request.body {
            ClientRequestBody::Subscribe { id, query } =>
                format!("Subscribe sub={} {query:?}", id.0),
            ClientRequestBody::Unsubscribe { id } =>
                format!("Unsubscribe sub={}", id.0),
            body => format!("{body:?}"),
        };
        self.pending.push(PendingRow { kind: Kind::Command, id, data });
    }

    pub fn record_incoming(&mut self, message: &ServerMessage) {
        match message {
            ServerMessage::CommandComplete { id } => {
                self.pending.push(PendingRow {
                    kind: Kind::Message,
                    id: format!("Req({})", id.0),
                    data: "CommandComplete".into(),
                });
            }

            ServerMessage::RequestRejected { rejection } => {
                self.pending.push(PendingRow {
                    kind: Kind::Error,
                    id: format!("{:?}", rejection.id),
                    data: format!("{:?}", rejection.reason),
                });
            }

            ServerMessage::Snapshot { id, snapshot } => {
                if snapshot.items.is_empty() {
                    self.pending.push(PendingRow {
                        kind: Kind::Snapshot,
                        id: format!("{id:?}"),
                        data: format!("Snapshot sub={:?} (empty)", snapshot.sub_id),
                    });
                }

                for item in &snapshot.items {
                    self.pending.push(PendingRow {
                        kind: Kind::Snapshot,
                        id: format!("{id:?}"),
                        data: format!("{item:?}"),
                    });
                }
            }

            ServerMessage::SubscriptionDiff { sub_id, diff } => {
                let sub = format!("sub={sub_id:?}");
                if diff.added.is_empty() && diff.modified.is_empty() && diff.removed.is_empty() {
                    self.pending.push(PendingRow {
                        kind: Kind::Error,
                        id: sub.clone(),
                        data: "Empty diff detected!)".into(),
                    });
                }

                for item in &diff.added {
                    self.pending.push(PendingRow {
                        kind: Kind::Added,
                        id: sub.clone(),
                        data: format!("{item:?}"),
                    });
                }

                for item in &diff.modified {
                    self.pending.push(PendingRow {
                        kind: Kind::Changed,
                        id: sub.clone(),
                        data: format!("{item:?}"),
                    });
                }

                for id in &diff.removed {
                    self.pending.push(PendingRow {
                        kind: Kind::Removed,
                        id: sub.clone(),
                        data: format!("{id:?}"),
                    });
                }
            }
        }
    }
}

/// Marks the container the log rows are spawned under.
#[derive(Component, Clone, Copy, Default)]
pub struct SquakLogRows;

/// The panel body: a scrolling table of squak traffic.
pub fn squak_panel() -> impl Scene {
    bsn! {
        Node {
            flex_grow: 1.0,
            overflow: Overflow::scroll_y(),
            padding: { px(4).all() },
        }
        Children [
            SquakLogRows
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(2),
            }
        ]
    }
}

fn log_row(kind: Kind, id: String, data: String) -> impl Scene {
    let (label, token) = (kind.label(), kind.token());
    bsn! {
        Node {
            flex_direction: FlexDirection::Row,
            column_gap: px(8),
            align_items: AlignItems::Start,
        }
        Children [
            Node { width: px(64), flex_shrink: 0.0 }
            Text::new(label)
            TextFont { font_size: FontSize::Px(12.0) }
            ThemeTextColor(token)
            --
            Node { width: px(150), flex_shrink: 0.0 }
            Text::new(id)
            TextFont { font_size: FontSize::Px(12.0) }
            ThemeTextColor(tokens::TEXT_DIM)
            --
            Node { flex_grow: 1.0 }
            Text::new(data)
            TextFont { font_size: FontSize::Px(12.0) }
            ThemeTextColor(tokens::TEXT_MAIN)
        ]
    }
}

/// Drains pending rows into the UI tree, then trims the oldest children if
/// the total exceeds [`CAPACITY`]. Runs every frame; cheap when nothing's
/// pending and bounded otherwise.
fn drain_log_into_ui(
    mut log: ResMut<SquakLog>,
    mut commands: Commands,
    containers: Query<(Entity, Option<&Children>), With<SquakLogRows>>,
) {
    if log.pending.is_empty() {
        return;
    }

    for (container, children) in &containers {
        // Append new rows.
        for row in log.pending.drain(..) {
            let child = commands.spawn_scene(log_row(row.kind, row.id, row.data)).id();
            commands.entity(container).add_child(child);
        }

        // Trim overflow from the front. `children` reflects pre-drain state;
        // newly added rows aren't visible yet, so the math is safe.
        let current = children.map_or(0, |c| c.len());
        let excess = current.saturating_sub(CAPACITY);
        if excess > 0 {
            let to_remove: Vec<Entity> = children
                .into_iter()
                .flat_map(|c| c.iter())
                .take(excess)
                .collect();
            for child in to_remove {
                commands.entity(child).despawn();
            }
        }
    }
}