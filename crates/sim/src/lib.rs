//! Логика игры «Пиксельная стратегия 1936» без графики.
//! Здесь всё, что происходит в мире: время, заводы, армии, война и ИИ.
//! Экран (crates/game) только показывает этот мир и передаёт сюда действия игрока.

pub mod ai;
pub mod date;
pub mod map;
pub mod rng;
pub mod types;
pub mod war;
pub mod world;

pub use date::{Date, Season};
pub use map::{MapData, ProvinceId, Terrain};
pub use types::*;
pub use world::World;

#[cfg(test)]
mod tests;
