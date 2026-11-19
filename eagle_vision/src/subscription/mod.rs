#![warn(unused)]

use crate::aspect::Aspect;
use crate::aspect::locale::Locale;
use crate::engine_plugin::{Client, ClientEntity};
use crate::schedule::{EngineSet, Update};
use crate::{aspect::text::Text, bevy::prelude::*};
use crate::aspect::metadata::ProjectName;
use bevy::platform::collections::{HashMap, HashSet};
use eagle_squak::aspect::AspectId;
use eagle_squak::protocol::{Snapshot as SnapshotData};
use eagle_squak::protocol::subscription::{AspectData, Diff, LocaleSnapshot, TextSnapshot};
use eagle_squak::{id::EagleVisionId, protocol::{SubscriptionId, subscription::AspectWithId}, query::SquakQuery};
use smallvec::SmallVec;

#[cfg(test)]
mod tests;

/// The Subscription Layer
/// 
/// The subscription layer owns query interpretation and view maintenance.
///
/// It consumes subscription request events, reads the semantic graph, and emits
/// snapshot/update messages into session outboxes. It signals request completion
/// only after the corresponding messages have been queued.
#[derive(Debug)]
pub struct SubscriptionPlugin;

impl Plugin for SubscriptionPlugin {
    fn build(&self, app: &mut App) {
        app
        .init_resource::<SubscriptionRequestIdGen>()
        .add_message::<SnapshotProduced>()
        .add_message::<SubscriptionDiffProduced>()
        .add_message::<SubscriptionRequestCompleted>()
        .add_observer(on_subscribe)
        .add_observer(on_unsubscribe)
        .add_observer(on_snapshot)
        .add_systems(Update, handle_snapshots_and_subscriptions.in_set(EngineSet::UpdateSubscriptions))
        ;
    }
}

/// Active subscriptions.
/// 
/// Only placed on entities with a View component.
#[derive(Debug, Clone, Default, Component)]
pub struct Subscriptions {
    pub queries: HashMap<SubscriptionId, SquakQuery>,
}

/// Snapshots that need to be created and sent.
/// 
/// Only placed on entities with a View component.
#[derive(Debug, Default, Component)]
pub struct SnapshotRequests {
    pub queue: SmallVec<[SnapshotRequest; 1]>,
}

impl SnapshotRequests {
    fn take(&mut self) -> SmallVec<[SnapshotRequest; 1]> {
        std::mem::take(&mut self.queue)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SnapshotRequest {
    pub id: SubscriptionRequestId,
    pub sub_id: Option<SubscriptionId>,
    pub query: SquakQuery,
}

#[derive(Debug, Clone, Message)]
pub struct SnapshotProduced {
    pub id: SubscriptionRequestId,
    pub snapshot: eagle_squak::protocol::Snapshot,
}

#[derive(Debug, Clone, Message)]
pub struct SubscriptionDiffProduced {
    pub view: ClientEntity,
    pub id: SubscriptionId,
    pub diff: eagle_squak::protocol::subscription::Diff,
}

fn build_snapshot(world: &mut World, view: &Client, query: SquakQuery) -> Vec<AspectWithId> {    
    match query {
        SquakQuery::ProjectName => {
            let locales = view.locales.clone();

            let mut text_query = world.query_filtered::<(&Aspect, &Text), With<ProjectName>>();

            if let Ok((aspect, text)) = text_query.single(world) {
                // SAFETY(UNWRAP): The project name text entity will always have at least value.
                let (locale, value) = text.select_text_value(locales.iter().copied()).unwrap();

                vec![AspectWithId {
                    id: aspect.id,
                    aspect: AspectData::Text(TextSnapshot {
                        locale,
                        value: value.to_string(),
                    }),
                }]
            } else {
                vec![]
            }
        },

        SquakQuery::AllOfAspect(AspectId::Locale) => {
            let mut locale_query = world.query_filtered::<(&Aspect, &Locale), ()>();
            locale_query.iter(world)
            .map(|(aspect, locale)| AspectWithId {
                id: aspect.id,
                aspect: AspectData::Locale(LocaleSnapshot { code: locale.code().to_string() }),
            })
            .collect()
        },

        _ => todo!(),
    }
}

pub fn matches_target(world: &mut World, query: SquakQuery, id: EagleVisionId) -> bool {
    match query {
        SquakQuery::ProjectName => {
            let mut q = world.query_filtered::<&Aspect, With<ProjectName>>();
            q.iter(world).any(|aspect| aspect.id == id)
        },

        SquakQuery::AllOfAspect(aspect) => {
            id.aspect() == aspect
        },

        _ => todo!(),
    }
}

#[derive(Message)]
pub struct SubscriptionChanged {
    pub entity: Entity,
    pub sub_id: SubscriptionId,
    pub kind: SubscriptionChangeKind,
}

pub enum SubscriptionChangeKind {
    Add,
    Remove,
}

fn build_item_for_id(
    world: &mut World,
    view: &Client,
    query: SquakQuery,
    id: EagleVisionId,
) -> Option<AspectWithId> {
    match query {
        SquakQuery::ProjectName => {
            let locales = view.locales.clone();

            let mut project_name_query = world.query_filtered::<(&Aspect, &Text), With<ProjectName>>();

            project_name_query.iter(world)
                .find(|(aspect, _)| aspect.id == id)
                .and_then(|(aspect, text)| {
                    let (locale, value) = text.select_text_value(locales.iter().copied())?;

                    Some(AspectWithId {
                        id: aspect.id,
                        aspect: AspectData::Text(TextSnapshot {
                            locale,
                            value: value.to_string(),
                        }),
                    })
                })
        },

        SquakQuery::AllOfAspect(AspectId::Locale) => {
            let mut locale_query = world.query::<(&Aspect, &Locale)>();
            locale_query.iter(world)
            .find(|(aspect, _)| aspect.id == id)
            .map(|(aspect, locale)| AspectWithId {
                id: aspect.id,
                aspect: AspectData::Locale(LocaleSnapshot { code: locale.code().to_string() }),
            })
        },

        _ => todo!(),
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SubscriptionRequestId(pub u64);

#[derive(Debug, Default, Resource)]
pub struct SubscriptionRequestIdGen(u64);

impl SubscriptionRequestIdGen {
    pub fn next(&mut self) -> SubscriptionRequestId {
        let id = SubscriptionRequestId(self.0);
        self.0 += 1;
        id
    }
}

#[derive(Debug, Event)]
pub(crate) struct Subscribe {
    pub id: SubscriptionRequestId,
    pub sub_id: SubscriptionId,
    pub view: ClientEntity,
    pub query: SquakQuery,
}

#[derive(Debug, Event)]
pub(crate) struct Unsubscribe {
    pub id: SubscriptionRequestId,
    pub view: ClientEntity,
    pub sub_id: SubscriptionId,
}

#[derive(Debug, Event)]
pub(crate) struct Snapshot {
    pub id: SubscriptionRequestId,
    pub view: ClientEntity,
    pub query: SquakQuery,
}

#[derive(Debug, Clone, Message)]
pub struct SubscriptionRequestCompleted {
    pub request: SubscriptionRequestId,
}

#[derive(Debug, Clone, Event)]
pub struct SubscriptionRequestRejected {
    pub request: SubscriptionRequestId,
    pub reason: SubscriptionRejectionReason,
}

#[derive(Debug, Clone, Copy)]
pub enum SubscriptionRejectionReason {
    DuplicateSubscription(SubscriptionId),
    UnknownSubscription(SubscriptionId),
    UnsupportedQuery(SquakQuery),
}

// #[TODO(Havvy)]: This should be two systems, not one.
// #[TODO(Havvy)]: build_snapshot/build_item_for_id needs World.
//                 I'd like to have standard system parameters.
//                 Figure out how to do so.
fn handle_snapshots_and_subscriptions(world: &mut World) {
    let requests: Vec<_> = world.query::<(Entity, &mut SnapshotRequests, &Client)>()
    .iter_mut(world)
    .map(|(eid, mut requests, view)| (eid, requests.take(), view.clone()))
    .collect();

    let mut skip_subscriptions_for = HashSet::new();

    for (eid, requests, view) in requests {
        for request in requests {
            if let Some(sub_id) = request.sub_id {
                skip_subscriptions_for.insert((eid, sub_id));
            }

            let items = build_snapshot(world, &view, request.query);

            world.write_message(SnapshotProduced {
                id: request.id,
                snapshot: SnapshotData {
                    sub_id: request.sub_id,
                    items,
                },
            });

            world.write_message(SubscriptionRequestCompleted {
                request: request.id,
            });
        }
    }

    // Diffs for changed text.
    let changed: Vec<_> = world.query_filtered::<&Aspect, Changed<Text>>()
        .iter(world).copied().collect();

    let subscriptions: Vec<_> = world.query::<(Entity, &Client, &Subscriptions)>()
    .iter(world)
    .map(|(eid, a, b)| (eid, a.clone(), b.clone()))
    .collect();

    for (eid, view, subscriptions) in subscriptions {
        for (sub_id, query) in subscriptions.queries.iter() {
            if skip_subscriptions_for.contains(&(eid, *sub_id)) {
                continue;
            }

            let query = query.clone();
            let updated: Vec<AspectWithId> = changed
                .iter()
                .filter(|aspect| matches_target(world, query, aspect.id))
                .collect::<Vec<_>>()
                .into_iter()
                .filter_map(|aspect| build_item_for_id(world, &view, query, aspect.id))
                .collect();

            if updated.is_empty() {
                continue;
            }

            world.write_message(SubscriptionDiffProduced {
                // #[Safety(ViewEntity::new_unchecked)]: The entity is from a query of entities with View components.
                view: ClientEntity::new_unchecked(eid),
                id: *sub_id,
                diff: Diff {
                    added: vec![],
                    modified: updated,
                    removed: vec![]
                },
            });
        }
    }
}

fn on_subscribe(
    event: On<Subscribe>,
    mut views: BevyQuery<(&mut Subscriptions, &mut SnapshotRequests)>,
    mut commands: Commands,
) {
    let (mut subscriptions, mut requests) = views.get_mut(event.view.inner()).unwrap();

    if subscriptions.queries.contains_key(&event.sub_id) {
        commands.trigger(SubscriptionRequestRejected {
            request: event.id,
            reason: SubscriptionRejectionReason::DuplicateSubscription(event.sub_id),
        });
        return;
    }

    subscriptions.queries.insert(event.sub_id, event.query);

    requests.queue.push(SnapshotRequest {
        id: event.id,
        sub_id: Some(event.sub_id),
        query: event.query,
    });
}

fn on_snapshot(
    event: On<Snapshot>,
    mut requests_query: BevyQuery<&mut SnapshotRequests>,
) {
    match requests_query.get_mut(event.view.inner()) {
        Ok(mut requests) => {
            requests.queue.push(SnapshotRequest {
                id: event.id,
                sub_id: None,
                query: event.query,
            });
        },

        Err(_) => {
            // Currently, our only consumer, the server plugin, always initializes this component.
            // So this todo will never be triggered.
            todo!();
        },
    }
}

fn on_unsubscribe(
    event: On<Unsubscribe>,
    mut subscriptions: BevyQuery<&mut Subscriptions>,
    mut commands: Commands,
) {
    let mut subscriptions = subscriptions.get_mut(event.view.inner()).unwrap();

    if subscriptions.queries.remove(&event.sub_id).is_none() {
        commands.trigger(SubscriptionRequestRejected {
            request: event.id,
            reason: SubscriptionRejectionReason::UnknownSubscription(event.sub_id),
        });
        return;
    }

    commands.write_message(SubscriptionRequestCompleted {
        request: event.id,
    });
}