//! WGPU renderer with shared batched meshes and composable passes.
mod atmosphere;
mod bloom;
mod dynamic_resolution;
mod environment;
pub mod gpu_smoke;
mod graph;
mod graphics;
mod lens;
mod lights;
mod mesh;
pub mod msaa;
pub mod offscreen;
mod post_aa;
pub mod profile;
pub mod quality;
mod reflection;
mod renderer;
mod resolution;
mod shadow;
pub use resolution::scaled_size;
#[cfg(test)]
mod shader_tests;
mod text;

pub use graph::{RenderGraph, Stage};
pub use renderer::Renderer;
