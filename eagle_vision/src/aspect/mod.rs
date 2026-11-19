//! Concrete data of the language e.g. a name, or function
//! 
//! Things are the part of the language that you'd find in the
//! source code of other languages. For example, items in Rust,
//! expressions, names.
//! 
//! Name "thing" is subject to change.

use crate::aspect::base::reference::References;
use crate::aspect::base::reference::Referrers;
use crate::bevy::prelude::*;
use crate::bevy::EntityCommands;
use bevy::prelude::EntityCommand;
use eagle_squak::id::*;
use eagle_squak::link::{ReferenceLink, ReferenceLinkAny};

use crate::aspect::comment::{Comment, CommentOn};
use crate::aspect::editor::Editor;
use crate::aspect::locale::Locale;
use crate::aspect::attribute::{Attribute, AttributeKind};
use crate::aspect::text::Text;
use crate::aspect::ty::Ty;
use crate::engine_plugin::AspectEntityMap;

pub mod base;
pub mod editor;
pub mod expression;
pub mod function;
pub mod locale;
pub mod metadata;
pub mod text;
pub mod ty;
pub mod exe;
pub mod attribute;
pub mod comment;

/// An Eagle Vision aspect.
#[derive(Debug, Clone, Copy, Component)]
#[require(References, Referrers)]
pub(crate) struct Aspect {
    pub id: EagleVisionId
}

impl Aspect {
    pub(crate) fn new(id: impl Into<EagleVisionId>) -> Self {
        Self {
            id: id.into()
        }
    }
}

impl<'w, 's> Commands<'w, 's> {
    pub fn spawn_locale(&mut self, id: LocaleId, code: impl Into<String>) -> EntityCommands<'_> {
        let code = code.into();

        let mut commands = self.spawn((
            Aspect::new(id),
            Locale(code),
        ));
        commands.queue(MapId(id.as_untyped()));
        commands
    }

    pub fn spawn_text(&mut self, id: TextId, (locale_id, value): (LocaleId, impl Into<String>)) -> EntityCommands<'_> {
        let value = value.into();
        let mut commands = self.spawn((
            Aspect::new(id),
            Text::new(ReferenceLink(locale_id), value)
        ));
        commands.queue(MapId(id.as_untyped()));
        commands
    }

    pub fn spawn_ty(&mut self, id: TyId) -> EntityCommands<'_> {
        let mut commands = self.spawn((
            Aspect::new(id),
            Ty
        ));
        commands.queue(MapId(id.as_untyped()));
        commands
    }

    pub fn spawn_editor(&mut self, id: EditorId, username: TextId) -> EntityCommands<'_> {
        let mut commands = self.spawn((
            Aspect::new(id),
            Editor { username: username.as_owned_link() }
        ));
        commands.queue(MapId(id.as_untyped()));
        commands
    }

    pub fn spawn_attribute_definition(&mut self, id: AttributeDefinitionId) -> EntityCommands<'_> {
        let mut commands = self.spawn((
            Aspect::new(id),
            AttributeKind {}
        ));
        commands.queue(MapId(id.as_untyped()));
        commands
    }

    pub fn spawn_attribute(&mut self, id: AttributeId, kind: AttributeDefinitionId, on: EagleVisionId) -> EntityCommands<'_> {
        let mut commands = self.spawn((
            Aspect::new(id),
            Attribute { kind, on: on.as_ref_link_any() },
        ));
        commands.queue(MapId(id.as_untyped()));
        commands
    }

    pub fn spawn_comment(&mut self, id: CommentId, body: TextId, on: EagleVisionId) -> EntityCommands<'_> {
        let mut commands = self.spawn((
            Aspect::new(id),
            Comment { body },
            CommentOn(on),
        ));
        commands.queue(MapId(id.as_untyped()));
        commands
    }
}

struct MapId(EagleVisionId);

impl EntityCommand for MapId {
    type Out = ();
    
    fn apply(self, entity: EntityWorldMut) -> Self::Out {
        let eid = entity.id();
        let world = entity.into_world_mut();
        world.resource_mut::<AspectEntityMap>().insert(self.0, eid);
    }
}