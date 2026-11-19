//! Internal Bevy Interface

/// Internal prelude
/// 
/// Some exports e.g. `Text` and `Query` clash with types named in this project.
/// Instead of trying to find different names, we either skip it in the prelude
/// or rename it such as BevyQuery.
// Re-exports are alphabetical by Bevy name if you assume spaces between words.
// So ResMut -> "Res Mut" so it's before "Resource".
pub mod prelude {
    pub(crate) use bevy::prelude::{
        Bundle,
        App,
        Changed,
        Component,
        Entity,
        EntityEvent,
        EntityWorldMut,
        Event,
        IntoScheduleConfigs,
        Message,
        MessageReader,
        MessageWriter,
        Mut,
        NonSendMut,
        On,
        Plugin,
        Query as BevyQuery,
        Res,
        ResMut,
        Resource,
        System,
        With,
        World,
    };

    pub(crate) use super::Commands;
}

use std::ops::{Deref, DerefMut};

pub(crate) use bevy::app::App;
pub(crate) use bevy::ecs::schedule::SystemSet;
pub(crate) use bevy::ecs::query::QueryData as BevyQueryData;

pub(crate) mod commands {
    pub use bevy::prelude::{
        Command,
        EntityCommand,
        EntityCommands,
    };
}

/// EagleVision's wrapper of Bevy's Commands.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Commands<'w, 's> {
    inner: bevy::prelude::Commands<'w, 's>,
}

impl<'w, 's> Commands<'w, 's> {
    pub fn new(inner: bevy::prelude::Commands<'w, 's>) -> Self {
        Self { inner }
    }
}

impl<'w, 's> Commands<'w, 's> {
    pub fn reborrow(&mut self) -> Commands<'w, '_> {
        Commands::new(self.inner.reborrow())
    }

    pub fn spawn<B: bevy::ecs::bundle::Bundle>(&mut self, bundle: B) -> EntityCommands<'_> {
        EntityCommands {
            inner: self.inner.spawn(bundle)
        }
    }
}

impl<'w, 's> Deref for Commands<'w, 's> {
    type Target = bevy::prelude::Commands<'w, 's>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<'w, 's> DerefMut for Commands<'w, 's> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

pub(crate) struct EntityCommands<'c> {
    inner: bevy::prelude::EntityCommands<'c>,
}

impl<'c> Deref for EntityCommands<'c> {
    type Target = bevy::prelude::EntityCommands<'c>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<'c> DerefMut for EntityCommands<'c> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}