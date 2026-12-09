#![cfg_attr(false, no_std)]
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![warn(clippy::pedantic)]
//#![warn(missing_docs)]
#![warn(unused_imports)]

pub mod assets;
pub mod error;
pub mod input;
pub mod math;
pub mod platform;
pub mod presentation;
pub mod render;
pub mod testing;
pub mod ui;
pub mod util;
pub mod world;

pub use platform::{
    config::WindowMode,
    runtime::{GameApp, run},
};
pub use render::quality::GraphicQuality;
