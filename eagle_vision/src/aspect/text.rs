use bevy::ecs::component::Component;
use smallvec::{SmallVec, smallvec};

use eagle_squak::{id::{LocaleId, TextId}, link::ReferenceLink};

use crate::aspect::base::reference::NewReference;

type LocaleIdRef = ReferenceLink<eagle_squak::aspect::Locale>;

// #[TODO(Havvy)]: Determine whether or not Text aspects can have zero values.
#[derive(Debug, Component)]
pub(crate) struct Text {
    texts: SmallVec<[(LocaleIdRef, String); 1]>
}

impl Text {
    pub fn new(base_locale: LocaleIdRef, value: impl Into<String>) -> Self {
        Text {
            texts: smallvec![(base_locale, value.into())]
        }
    }

    pub fn new_empty() -> Self {
        Text {
            texts: smallvec![]
        }
    }

    pub fn get_value(&self, locale: LocaleId) -> Option<&str> {
        self.texts
        .iter()
        .find(|(id, _value)| *id == locale)
        .map(|(_locale, value)| value.as_str())
    }

    pub fn upsert_value(&mut self, locale: LocaleId, value: String) -> Option<NewReference> {
        let existing_value = self.texts
        .iter_mut()
        .find(|(id, _value)| id == &locale);

        match existing_value {
            Some(&mut (_locale, ref mut old_value)) => {
                *old_value = value;
                None
            },

            None => {
                self.texts.push((locale.as_ref_link(), value));
                Some(NewReference(locale.as_untyped()))
            },
        }
    }

    pub fn select_text_value<'a>(&self, mut preferred_locales: impl Iterator<Item=LocaleId>) -> Option<(LocaleId, &str)> {
        preferred_locales.find_map(|locale| {
            self.get_value(locale).map(|value| (locale, value))
        }).or_else(|| {
            self.texts.iter()
            .next()
            .map(|(locale, value)| (locale.as_aspected(), value.as_str()))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub(crate) struct AspectName(pub TextId);

#[cfg(test)]
mod test {
    use eagle_squak::id::{LocaleId, SourceId, TextId};
    use crate::aspect::{locale::Locale, text::Text};

    #[test]
    fn text_stuff() {
        let source = SourceId(0);
        let en = LocaleId::new(source, 0);
        let es = LocaleId::new(source, 1);

        let mut hello = Text::new(en.as_ref_link(), "hello");

        assert!(hello.get_value(en) == Some("hello"));
        assert!(hello.get_value(es).is_none());

        let _ = hello.upsert_value(en, "hi".to_string());

        assert!(hello.get_value(en) == Some("hi"));
        assert!(hello.get_value(es).is_none());

        let _ = hello.upsert_value(es, "hola".to_string());

        assert!(hello.get_value(en) == Some("hi"));
        assert!(hello.get_value(es) == Some("hola"));
    }
}