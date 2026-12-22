pub mod assets;
pub mod gpu;
pub mod ink;
pub mod view;
pub mod world;

pub mod deck;
pub mod extra;
pub mod hud;
#[cfg(target_arch = "wasm32")]
mod ocean;
pub mod play;
pub mod songs;
pub mod speakers;
pub mod wire;
#[cfg(target_arch = "wasm32")]
pub use wasm_bindgen_rayon::init_thread_pool;
