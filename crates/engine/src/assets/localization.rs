//! RON-backed localization catalogs shared by games and engine UI.
use std::{collections::BTreeMap, fs, path::Path};

/// Supported UI locales. English is the default and missing translations are rejected.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Lang {
    #[default]
    En_Us,
}

impl Lang {
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::En_Us => "en_us.ron",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::En_Us => Self::En_Us,
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::En_Us => 0,
        }
    }
}

/// Key/value catalog for two user-facing languages.
#[derive(Clone, Debug)]
pub struct Localization {
    active: Lang,
    catalogs: [BTreeMap<String, String>; 1],
}

#[derive(Debug, thiserror::Error)]
pub enum LocalizationError {
    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error("RON translation parse failure: {0}")]
    Ron(#[from] ron::error::SpannedError),

    #[error("Translations missing from {0:?}: {1:?}")]
    Missing(Lang, Vec<String>),
}

impl Localization {
    pub fn load_dir(dir: &Path) -> Result<Self, LocalizationError> {
        let en = fs::read_to_string(dir.join(Lang::En_Us.file_name()))?;
        Self::from_sources(&en)
    }

    pub fn from_sources(en: &str) -> Result<Self, LocalizationError> {
        let english: BTreeMap<String, String> = ron::de::from_str(en)?;
        Ok(Self {
            active: Lang::default(),
            catalogs: [english],
        })
    }

    pub fn active(&self) -> Lang {
        self.active
    }

    pub fn set_lang(&mut self, lang: Lang) {
        self.active = lang;
    }

    pub fn cycle_lang(&mut self) {
        self.active = self.active.next();
    }

    /// Return a translated UI string from the active language catalog.
    ///
    /// # Panics
    /// Panics for an unknown key to catch incomplete localization at development time.
    pub fn text(&self, key: &str) -> &str {
        self.catalogs[self.active.index()]
            .get(key)
            .unwrap_or_else(|| panic!("Missing localization key: {key}"))
    }

    pub fn render(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut value = self.text(key).to_owned();
        for (token, replacement) in args {
            value = value.replace(&format!("{{{token}}}"), replacement);
        }
        value
    }
}
