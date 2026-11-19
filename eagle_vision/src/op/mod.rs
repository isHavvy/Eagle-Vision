#![warn(unused)]

use crate::bevy::prelude::*;

use eagle_squak::aspect::{AspectId, AspectKind};
use eagle_squak::id::{AspectedId, Claim, EagleVisionId, Existing, New, SourceId};
use eagle_squak::link::OwnedLink;
use eagle_squak::protocol::{InvalidIdReason, RejectionReason};

use crate::engine_plugin::{Client, AspectEntityMap, MintSource, ClientQuery};

pub mod set_project_name;

pub mod create_text;

pub mod create_attr_defn;
pub mod apply_attr;

pub mod create_comment;

pub struct OpPlugin;

impl Plugin for OpPlugin {
    fn build(&self, app: &mut App) {
        set_project_name::add_observers(app);
        create_text::add_observers(app);
        create_attr_defn::add_observers(app);
        apply_attr::add_observers(app);
        create_comment::add_observers(app);
        app.add_observer(on_unimplemented_op);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpError {
    IdNotFound(EagleVisionId),
    IdAlreadyExists(EagleVisionId),
    SourceNotOwned { attempted: SourceId, allowed: SourceId },
    WriteCommandInReadonlyMode,
    AspectMismatch { expected: AspectId, found: AspectId },
    InternalServerError,
    Unimplemented,
}

impl From<OpError> for RejectionReason {
    fn from(reason: OpError) -> Self {
        match reason {
            OpError::IdAlreadyExists(id) => RejectionReason::IdAlreadyExists { id },
            OpError::SourceNotOwned { attempted, allowed } => {
                RejectionReason::InvalidId(InvalidIdReason::SourceNotOwned { attempted_source: attempted, owned_source: allowed })
            },
            OpError::IdNotFound(id) => RejectionReason::IdNotFound { id },
            OpError::WriteCommandInReadonlyMode => RejectionReason::WriteRequestInReadonlyMode,
            OpError::AspectMismatch { expected, found } => RejectionReason::AspectMismatch { expected, found },
            OpError::InternalServerError => RejectionReason::InternalServerError,
            OpError::Unimplemented => RejectionReason::RequestUnimplemented,
        }
    }
}

#[derive(Debug, EntityEvent)]
pub struct OpCompleted {
    #[event_target]
    pub op: Entity,
}

#[derive(Debug, EntityEvent)]
pub struct OpRejected {
    #[event_target]
    pub op: Entity,
    pub error: OpError,
}

/// An Op that takes untrusted, unchecked input from a client.
#[derive(Debug, EntityEvent)]
pub(crate) struct ClientOp<M: ClientMessage> {
    #[event_target]
    pub op: Entity,
    pub client: Entity,
    pub message: M,
}

pub(crate) trait ClientMessage: Send + Sync + 'static {
    type Trigger<'t>: Default;
    type ValidatedOp: for <'t> Event<Trigger<'t> = Self::Trigger<'t>>;

    fn resolve(&self, op: Entity, client: &Client, ids: &AspectEntityMap) -> Result<Self::ValidatedOp, OpError>;
}

fn on_client_op<M: ClientMessage>(
    event: On<ClientOp<M>>,
    mut commands: Commands,
    client_query: BevyQuery<&Client>,
    ids: Res<AspectEntityMap>,
) {
    let Ok(client) = client_query.get(event.client) else {
        commands.trigger(OpRejected {
            op: event.op,
            error: OpError::InternalServerError,
        });
        return;
    };

    match event.message.resolve(event.op, client, &ids) {
        Ok(validated) => {
            commands.trigger(validated);
        },

        Err(error) => {
            commands.trigger(OpRejected {
                op: event.op,
                error
            });
        },
    }


}

pub(crate) trait UnvalidatedId {
    type ValidatedId;

    fn check(self, ctx: &Client, ids: &AspectEntityMap) -> Result<Self::ValidatedId, OpError>;
}

impl<Id: Into<EagleVisionId> + Copy> UnvalidatedId for New<Id> {
    type ValidatedId = Id;

    /// Validates an id passed in by a client command to create an aspect.
    /// 
    /// Specifically, it checks that the id isn't already in use
    /// and that it is from the source that the session is allowed to mint ids from.
    fn check(self, client: &Client, ids: &AspectEntityMap) -> Result<Self::ValidatedId, OpError> {
        let id = self.0.into();
        if ids.contains(id) {
            Err(OpError::IdAlreadyExists(id))?;
        }

        let allowed_mint_source = MintSource.query(client)?;
        
        if id.source_id() != allowed_mint_source {
            Err(OpError::SourceNotOwned { attempted: id.source_id(), allowed: allowed_mint_source })?
        }

        Ok(self.0)
    }
}

impl<Id: Into<EagleVisionId> + Copy> UnvalidatedId for Existing<Id> {
    type ValidatedId = Id;

    fn check(self, _client: &Client, ids: &AspectEntityMap) -> Result<Self::ValidatedId, OpError> {
        if ids.contains(self.0.into()) {
            Ok(self.0)
        } else {
            Err(OpError::IdNotFound(self.0.into()))
        }
    }
}

impl<Id: Into<EagleVisionId> + Copy + IdKind> UnvalidatedId for Claim<Id> {
    type ValidatedId = OwnedLink<Id::Kind>;

    fn check(self, _client: &Client, ids: &AspectEntityMap) -> Result<Self::ValidatedId, OpError> {
        let raw: EagleVisionId = self.0.into();
        if !ids.contains(raw) {
            return Err(OpError::IdNotFound(raw));
        }
        let typed = AspectedId::<Id::Kind>::from_untyped(raw).map_err(|_| {
            OpError::AspectMismatch { expected: Id::Kind::ID, found: raw.aspect() }
        })?;
        Ok(OwnedLink::from_claimed(typed))
    }
}

macro_rules! op_item {
    (
        $Op:ident, $Message:ident, $EventHandler:ident {
            $( $field:ident : $kind:ident $ty:ty ),+ $(,)?
        }
    ) => {
        #[derive(Debug, bevy::prelude::EntityEvent)]
        pub(crate) struct $Op {
            #[event_target] pub op : Entity,
            $( #[allow(unused)] pub $field : op_item!(@op_ty $kind $ty), )+
        }

        #[derive(Debug, Clone)]
        pub(crate) struct $Message {
            $( pub $field : op_item!(@client_ty $kind $ty), )+
        }

        impl crate::op::ClientMessage for $Message {
            type Trigger<'t> = <$Op as bevy::prelude::Event>::Trigger<'t>;
            type ValidatedOp = $Op;

            fn resolve (
                &self,
                op: Entity,
                client: &crate::engine_plugin::Client,
                ids: &crate::engine_plugin::AspectEntityMap,
            ) -> Result<$Op, crate::op::OpError>
            {
                let _ = ids;  // suppress unused warning for ops with no id fields
                let clone = self.clone();
                Ok($Op {
                    op: op,
                    $( $field: op_item!(@check clone.$field, $kind, $ty, client, ids), )+
                })
            }
        }

        pub(in crate::op) fn add_observers(app: &mut App) {
            app
            .add_observer(crate::op::on_client_op::<$Message>)
            .add_observer($EventHandler)
            ;
        }
    };

    (@op_ty new $ty:ty) => { $ty };
    (@op_ty existing $ty:ty) => { $ty };
    (@op_ty valid $ty:ty) => { $ty };
    (@op_ty claim $ty:ty) => { eagle_squak::link::OwnedLink<<$ty as crate::op::IdKind>::Kind> };
    //(@op_ty reference $ty:ty) => { eagle_squak::link::ReferenceLink<$ty> };
    (@op_ty client $ty:ty) => { <$ty as crate::engine_plugin::ClientQuery>::Answer };
    (@op_ty try_client $ty:ty) => {
        <<$ty as crate::engine_plugin::ClientQuery>::Answer as crate::op::TryAnswer>::Ok
    };
    (@op_ty gate_client $ty:ty) => { () };

    (@client_ty new $ty:ty) => { eagle_squak::id::New<$ty> };
    (@client_ty existing $ty:ty) => { eagle_squak::id::Existing<$ty> };
    (@client_ty valid $ty:ty) => { $ty };
    (@client_ty claim $ty:ty) => { crate::op::Claim<$ty> };
    //(@client_ty reference $ty:ty) => { eagle_squak::id::Existing<$ty> };
    (@client_ty client $ty:ty) => { $ty };
    (@client_ty try_client $ty:ty) => { $ty };
    (@client_ty gate_client $ty:ty) => { $ty };

    (@check $field:expr, new, $ty:ty, $ctx:expr, $ids:expr) => {
        crate::op::UnvalidatedId::check($field, $ctx, $ids)?
    };
    (@check $field:expr, existing, $ty:ty, $ctx:expr, $ids:expr) => {
        crate::op::UnvalidatedId::check($field, $ctx, $ids)?
    };
    (@check $field:expr, valid, $ty:ty, $ctx:expr, $ids:expr) => { $field };
    (@check $field:expr, claim, $ty:ty, $ctx:expr, $ids:expr) => {
        crate::op::UnvalidatedId::check($field, $ctx, $ids)?
    };
    // (@check $field:expr, reference, $ty:ty, $ctx:expr, $ids:expr) => {
    //     eagle_squak::link::ReferenceLink(crate::op::UnvalidatedId::check($field, $ctx, $ids)?)
    // };
    (@check $query:expr, client, $ty:ty, $client:expr, $ids:expr) => {
        crate::engine_plugin::ClientQuery::query($query, $client)
    };
    (@check $query:expr, try_client, $ty:ty, $client:expr, $ids:expr) => {
        crate::engine_plugin::ClientQuery::query($query, $client)?
    };
    (@check $query:expr, gate_client, $ty:ty, $client:expr, $ids:expr) => {
        { crate::engine_plugin::ClientQuery::query($query, $client)?; }
    };
}

#[derive(Debug, EntityEvent)] pub(crate) struct UnimplementedOp {
    #[event_target] pub(crate) op: Entity,
}

fn on_unimplemented_op(event: On<UnimplementedOp>, mut commands: Commands) {
    commands.entity(event.op).trigger(|op| OpRejected { op, error: OpError::InternalServerError });
}

/// Lets the macro name the success type of a fallible session answer.
pub(crate) trait TryAnswer { type Ok; }
impl<T, E> TryAnswer for Result<T, E> { type Ok = T; }

/// Lets the macro name the aspect type of an aspect id. 
pub(crate) trait IdKind { type Kind: AspectKind; }
impl<A: AspectKind> IdKind for AspectedId<A> { type Kind = A; }

use op_item;

#[cfg(test)]
pub(crate) mod test_util {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use crate::aspect::Aspect;
use crate::bevy::prelude::*;
use crate::op::{OpCompleted, OpRejected};
    use eagle_squak::id::{EagleVisionId, EditorId, LocaleId, SourceId, TextId};
    use eagle_squak::id_allocator::AspectIdAllocator;
    use crate::aspect::text::Text;
    use crate::engine_plugin::AspectEntityMap;

    /// The source a test "client" mints from, as a handshake would allocate.
    pub(crate) const CLIENT: SourceId = SourceId(2);
    /// A different source, for ownership-rejection tests.
    #[expect(unused)] pub(crate) const STRANGER: SourceId = SourceId(3);
    /// Core library source, where prelude data lives.
    //pub(crate) const CORE: SourceId = SourceId(1);

    pub(crate) const EDITOR: EditorId = EditorId::new(SourceId(0xFFFFFFFF), 0);
    pub(crate) const EN: LocaleId = LocaleId::new(SourceId(1), 0);

    pub(crate) fn client() -> AspectIdAllocator { AspectIdAllocator::new(CLIENT) }
    #[expect(unused)] pub(crate) fn stranger() -> AspectIdAllocator { AspectIdAllocator::new(STRANGER) }

    /// Spawn an entity and register it, standing in for what an op's
    /// spawn helper + MapId would do.
    pub(crate) fn spawn_mapped(
        world: &mut World,
        id: impl Into<EagleVisionId>,
        bundle: impl Bundle,
    ) -> Entity {
        let id = id.into();
        let entity = world.spawn((Aspect::new(id), bundle)).id();
        world.resource_mut::<AspectEntityMap>().insert(id, entity);
        entity
    }

    /// A Text aspect that exists, for `existing TextId` fields.
    pub(crate) fn spawn_text(world: &mut World, id: TextId, value: &str) -> Entity {
        spawn_mapped(world, id, Text::new(EN.as_ref_link(), value))
    }

    pub(crate) fn world_with_ids() -> World {
        let mut world = World::new();
        world.init_resource::<AspectEntityMap>();
        world
    }

    pub(crate) struct EventTracker {
        pub completed: Arc<AtomicBool>,
        pub rejected: Arc<AtomicBool>,
    }

    impl EventTracker {
        pub fn new() -> Self {
            Self {
                completed: Arc::new(AtomicBool::new(false)),
                rejected: Arc::new(AtomicBool::new(false)),
            }
        }

        pub fn attach(&self, world: &mut World, op_entity: Entity) {
            let c = self.completed.clone();
            world.entity_mut(op_entity).observe(move |_: On<OpCompleted>| {
                c.store(true, Ordering::SeqCst);
            });
            let r = self.rejected.clone();
            world.entity_mut(op_entity).observe(move |_: On<OpRejected>| {
                r.store(true, Ordering::SeqCst);
            });
        }

        pub fn assert_completed(&self) {
            assert!(self.completed.load(Ordering::SeqCst), "OpCompleted was not triggered");
            assert!(!self.rejected.load(Ordering::SeqCst), "OpRejected should not have been triggered");
        }

        #[expect(dead_code)]
        pub fn assert_rejected(&self) {
            assert!(self.rejected.load(Ordering::SeqCst), "OpRejected was not triggered");
            assert!(!self.completed.load(Ordering::SeqCst), "OpCompleted should not have been triggered");
        }
    }
}