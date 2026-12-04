//! Football Simworld simulation core.
//!
//! This crate has no UI code. The desktop app (Tauri) and the `fsw` command
//! line tool both call into it.

pub mod attrs;
pub mod career;
pub mod database;
pub mod date;
pub mod db;
pub mod editor;
pub mod lab;
pub mod matchsim;
pub mod model;
pub mod names;
pub mod pack;
pub mod par;
pub mod pds;
pub mod portrait;
pub mod rng;
pub mod studio;
pub mod summary;
pub mod tactics;
pub mod tidy;
pub mod talk;
pub mod tuning;
pub mod validate;
pub mod worldgen;

pub use model::World;
pub use pack::Pack;
pub use worldgen::generate;
