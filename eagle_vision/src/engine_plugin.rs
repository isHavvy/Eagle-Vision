use std::num::{NonZeroU16, NonZeroU32};
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::ecs::system::SystemParam;
use bevy::platform::collections::HashMap;
use eagle_squak::id::{EagleVisionId, EditorId, LocaleId, SourceId};
use eagle_squak::id_allocator::AspectIdAllocator;
use smallvec::SmallVec;

use crate::bevy::prelude::*;

use crate::private::EagleVisionSealed;
use crate::schedule::{PostStartup, Startup, Update};
use crate::subscription::SubscriptionPlugin;
use crate::op::{OpPlugin, OpError};

pub struct EagleVisionEnginePlugin;

impl Plugin for EagleVisionEnginePlugin {
    fn build(&self, app: &mut App) {
        app
            .init_schedule(Startup)
            .init_schedule(PostStartup)
            .init_schedule(Update)

            .init_resource::<EngineIdGen>()
            .init_resource::<AspectEntityMap>()
            .init_resource::<SourceAllocator>()
            .init_resource::<WorkPending>()

            .add_plugins((
                OpPlugin,
                SubscriptionPlugin
            ))
        ;
    }
}

/// The [`EagleVisionId`](eagle_squak::id::EagleVisionId) generator for the server.
#[derive(Resource)]
pub struct EngineIdGen(pub AspectIdAllocator);

impl EngineIdGen {
    // As per Squak, 0 is reserved for the project's source files.
    // Could make this 1, but then all dependencies will probably be at 3 or higher.
    // Making this 0xFFFFFFFF makes it 2 or higher, but if clients are allocated going
    // down, then dependencies could have sources 1 through however many is needed.
    //
    // No matter what, we'll need a resource that keeps track of which source id
    // is which source once we start implementing dependencies or multiple clients.
    const ENGINE_SOURCE: SourceId = SourceId(-1i16 as u32);

    fn new() -> Self {
        Self(AspectIdAllocator::new(Self::ENGINE_SOURCE))
    }
}

impl Default for EngineIdGen {
    fn default() -> Self {
        Self::new()
    }
}

impl std::ops::Deref for EngineIdGen {
    type Target = AspectIdAllocator;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug, Default, Resource)]
pub struct AspectEntityMap(HashMap<EagleVisionId, Entity>);

impl AspectEntityMap {
    pub fn insert(&mut self, id: impl Into<EagleVisionId>, entity: Entity) {
        self.0.insert(id.into(), entity);
    }

    pub fn get(&self, id: impl Into<EagleVisionId>) -> Option<Entity> {
        self.0.get(&id.into()).cloned()
    }

    pub fn contains(&self, id: impl Into<EagleVisionId>) -> bool {
        self.0.contains_key(&id.into())
    }
}

#[derive(Debug, Resource)]
pub struct SourceAllocator(NonZeroU32);

impl SourceAllocator {
    pub fn new() -> Self {
        // 0 is reserved for the project source file.
        // 1 is reserved for the core library.
        // Thus we start at 2.
        Self(2.try_into().unwrap())
    }

    pub fn next(&mut self) -> Option<NonZeroU32> {
        // 0xFFFF is reserved for the EagleVision server.
        if self.0.get() == 0xFFFF {
            None
        } else {
            let ret = Some(self.0);
            self.0 = self.0.saturating_add(1);
            ret
        }
    }
}

impl Default for SourceAllocator {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Resource, Default)]
pub(crate) struct WorkPending(pub AtomicBool);

impl WorkPending {
    pub fn set(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn clear(&self) {
        self.0.store(false, Ordering::Relaxed);
    }

    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Single entity marker that must exist
/// 
/// A component that implements `GuaranteedMarkerComponent` must exist on
/// a single entity after the [`Setup`](crate::schedule::Setup) schedule of an EagleVision world.
/// 
/// This trait cannot be implemented outside of the crate that defines it.
pub trait GuaranteedMarkerComponent : Component + Sized + EagleVisionSealed {
    fn get(world: &World) -> Entity {
        world.try_query_filtered::<Entity, With<Self>>().unwrap().single(world).unwrap()
    }
}

#[derive(Debug, Clone, Component)]
pub(crate) struct Client {
    /// Locale preference order for localized text projection.
    /// 
    /// Guaranteed to be non-empty since the project's base locale is always included.
    pub locales: SmallVec<[LocaleId; 2]>,

    /// The source id this client is allowed to mint ids from
    pub mint_source: Option<SourceId>,

    pub editor: EditorId,
}

impl Client {
    pub fn first_locale(&self) -> LocaleId {
        self.locales[0]
    }
}

pub(crate) trait ClientQuery: Clone {
    type Answer: Clone + 'static;

    fn query(self, client: &Client) -> Self::Answer;
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WhoEdits;

impl ClientQuery for WhoEdits {
    type Answer = EditorId;

    fn query(self, client: &Client) -> Self::Answer {
        client.editor
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PreferredLocale;

impl ClientQuery for PreferredLocale {
    type Answer = LocaleId;

    fn query(self, client: &Client) -> Self::Answer {
        client.first_locale()
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct MayWrite;

impl ClientQuery for MayWrite {
    type Answer = Result<(), OpError>;
    
    fn query(self, client: &Client) -> Self::Answer {
        if client.mint_source.is_none() {
            Err(OpError::WriteCommandInReadonlyMode)
        } else {
            Ok(())
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct MintSource;

impl ClientQuery for MintSource {
    type Answer = Result<SourceId, OpError>;

    fn query(self, client: &Client) -> Self::Answer {
        client.mint_source.ok_or(OpError::WriteCommandInReadonlyMode)
    }
}

/// An Entity that has a Client component.
/// 
/// It's not possible to cheaply track this, so it is up to
/// construction sites to enforce this invariant. Client components
/// are never removed from an entity once added, so storing them isn't
/// a problem.
#[repr(transparent)]
#[derive(Debug, Clone, Copy)]
pub struct ClientEntity(Entity);

impl ClientEntity {
    pub fn new_unchecked(entity: Entity) -> Self {
        Self(entity)
    }

    pub fn inner(self) -> Entity {
        self.0
    }

    pub(crate) fn view_from_world(self, world: &World) -> &Client {
        world.get(self.0).unwrap()
    }
}