use crate::id::{EagleVisionId, LocaleId};

#[derive(Debug, Clone)]
pub struct Diff {
    pub added: Vec<AspectWithId>,
    pub modified: Vec<AspectWithId>,
    pub removed: Vec<EagleVisionId>,
}

#[derive(Debug, Clone)]
pub struct AspectWithId {
    pub id: EagleVisionId,
    pub aspect: AspectData,
}

#[derive(Debug, Clone)]
pub enum AspectData {
    Text(TextSnapshot),
    Locale(LocaleSnapshot),
}

#[derive(Debug, Clone)]
pub struct TextSnapshot {
    /// The locale actually selected for this client.
    pub locale: LocaleId,

    /// The localized value selected for this client.
    pub value: String,
}

#[derive(Debug, Clone)]
pub struct LocaleSnapshot {
    pub code: String,
}