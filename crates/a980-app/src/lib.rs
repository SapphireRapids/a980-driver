//! a980-app 库：驱动控制中心的全部逻辑（供 main 与离屏渲染工具复用）。

pub mod assets;
pub mod autostart;
pub mod pages;
pub mod settings;
pub mod state;
pub mod worker;

pub use state::UiState;
