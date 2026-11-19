use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use eagle_squak::id::{EagleVisionId};
use eagle_squak::protocol::subscription::{AspectData, AspectWithId};
use eagle_squak::protocol::{ClientRequest, ClientRequestBody, SubscriptionId};
use eagle_squak::query::SquakQuery as SquakQuery;

use crate::SendEvCommand;

pub struct SubscriptionsPlugin;

impl Plugin for SubscriptionsPlugin {
    fn build(&self, _app: &mut App) {
        /* Do nothing. */
    }
}

#[derive(EntityEvent)]
pub struct SnapshotEvent {
    #[event_target]
    pub subscriber: Entity,
    pub snapshot: Vec<AspectWithId>,
}

#[derive(EntityEvent)]
pub struct DiffEvent {
    #[event_target]
    pub subscriber: Entity,
    pub added: Vec<AspectWithId>,
    pub modified: Vec<AspectWithId>,
    pub removed: Vec<EagleVisionId>,
}

#[derive(Component, Clone)]
#[component(on_add = on_watches_added, on_remove = on_watches_removed)]
pub struct Watches(pub SquakQuery);

#[derive(Component)]
pub struct SubscriptionData {
    pub sub_id: SubscriptionId,
    pub items: HashMap<EagleVisionId, AspectData>,
}

pub struct SubscriberRegistry {
    next_id: u32,
    by_id: HashMap<SubscriptionId, Entity>,
}

impl SubscriberRegistry {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            by_id: HashMap::new(),
        }
    }

    pub fn next_sub_id(&mut self, entity: Entity) -> SubscriptionId {
        let id = SubscriptionId(self.next_id);
        self.next_id += 1;
        self.by_id.insert(id, entity);
        id
    }

    pub fn unregister(&mut self, sub_id: SubscriptionId) {
        self.by_id.remove(&sub_id);
    }

    pub fn get(&self, sub_id: SubscriptionId) -> Option<Entity> {
        self.by_id.get(&sub_id).copied()
    }
}

fn on_watches_added(mut world: DeferredWorld, ctx: HookContext) {
    let Some(watches) = world.get::<Watches>(ctx.entity) else { return };
    let query = watches.0;

    let mut client = world.resource_mut::<crate::EagleVisionClient>();
    let sub_id = client.subscribers.next_sub_id(ctx.entity);
    
    // We need the request ID from the client too, so we keep the borrow alive 
    // or grab it before dropping.
    let req_id = client.next_request_id();
    drop(client);

    world.commands().entity(ctx.entity).insert(SubscriptionData {
        sub_id,
        items: HashMap::new(),
    });

    world.commands().queue(SendEvCommand(ClientRequest {
        id: req_id,
        body: ClientRequestBody::Subscribe { id: sub_id, query },
    }));
}

fn on_watches_removed(mut world: DeferredWorld, ctx: HookContext) {
    let sub_id = world
        .get::<SubscriptionData>(ctx.entity)
        .map(|d| d.sub_id)
        .or_else(|| {
            // Fallback scan if data was already removed
            world
                .resource::<crate::EagleVisionClient>()
                .subscribers
                .by_id // Note: This requires making by_id pub(crate) or adding a finder
                .iter()
                .find_map(|(&id, &ent)| (ent == ctx.entity).then_some(id))
        });

    let Some(sub_id) = sub_id else { return };

    world.resource_mut::<crate::EagleVisionClient>().subscribers.unregister(sub_id);
    
    let req_id = world.resource_mut::<crate::EagleVisionClient>().next_request_id();

    world.commands().queue(SendEvCommand(ClientRequest {
        id: req_id,
        body: ClientRequestBody::Unsubscribe { id: sub_id },
    }));
}