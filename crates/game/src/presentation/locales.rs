//! Saltline localization catalog ownership. The engine parses, but never embeds game text.
use engine::assets::localization::Localization;

pub fn bundled() -> Localization {
    Localization::from_sources(include_str!("../../../../assets/langs/en_us.ron"))
        .expect("Source game localization catalogs must parse and match")
}
