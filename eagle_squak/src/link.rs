//! Hey, Listen! Hyaa!
//! 
//! Links define how aspects link to each other.
//! 
//! There are two kinds of links:
//! 
//! 1. Owned Links - These create a DAG of ownership.
//!                  They are the children of the aspect.
//! 2. References - These refer to another aspect without ownership.
//!                 For example, a parameter's type doesn't own the type itself.
//! 
//! Owned links can only be created with OwnedLink(Any)?::from_claimed or
//! EagleVisionId::claim/AspectedId::claim. when callings these methods, you are
//! saying that the aspects you are wrapping are going to be owned as children
//! by whatever aspect you are creating or modifying.

use crate::{aspect::AspectKind, id::{AspectedId, EagleVisionId}};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OwnedLinkAny(EagleVisionId);

impl OwnedLinkAny {
    pub const fn from_claimed(id: EagleVisionId) -> Self {
        Self(id)
    }

    pub const fn as_untyped(self) -> EagleVisionId {
        self.0
    }
}

pub struct OwnedLink<A: AspectKind>(pub AspectedId<A>);

impl<A: AspectKind> OwnedLink<A> {
    pub fn from_claimed(id: AspectedId<A>) -> Self {
        Self(id)
    }

    pub fn as_aspected(self) -> AspectedId<A> {
        self.0
    }

    pub fn as_untyped(self) -> EagleVisionId {
        self.0.as_untyped()
    }
}

// Derives would impl A: AspectKind + Trait. But the A is PhantomData.
// We don't want the trait to be required on A.
impl<A: AspectKind> Clone for OwnedLink<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A: AspectKind> Copy for OwnedLink<A> {}

impl<A: AspectKind> std::fmt::Debug for OwnedLink<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "OwnedLink({:?})", self.0)
    }
}

impl<A: AspectKind> PartialEq for OwnedLink<A> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<A: AspectKind> Eq for OwnedLink<A> {}

impl<A: AspectKind> std::hash::Hash for OwnedLink<A> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl<A: AspectKind> PartialEq<AspectedId<A>> for OwnedLink<A> {
    fn eq(&self, other: &AspectedId<A>) -> bool {
        &self.0 == other
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReferenceLinkAny(pub EagleVisionId);

pub struct ReferenceLink<A: AspectKind>(pub AspectedId<A>);

impl<A: AspectKind> ReferenceLink<A> {
    pub fn as_aspected(self) -> AspectedId<A> {
        self.0
    }
}

impl<A: AspectKind> Clone for ReferenceLink<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A: AspectKind> Copy for ReferenceLink<A> {}

impl<A: AspectKind> std::fmt::Debug for ReferenceLink<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RefLink({:?})", self.0)
    }
}

impl<A: AspectKind> PartialEq for ReferenceLink<A> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<A: AspectKind> Eq for ReferenceLink<A> {}

impl<A: AspectKind> std::hash::Hash for ReferenceLink<A> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl<A: AspectKind> PartialEq<AspectedId<A>> for ReferenceLink<A> {
    fn eq(&self, other: &AspectedId<A>) -> bool {
        &self.0 == other
    }
}