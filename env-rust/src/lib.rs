//! Whole-match environment for RL self-play.
//!
//! This crate owns match phases, card pools, profiles and headless-trace
//! restoration. Battle itself is delegated to `yixian-engine-rust`, which
//! remains the only battle implementation; nothing here re-implements it.
//! Design and status: `docs/RUST_GLOBAL_RL.md`.

pub mod card_pool;
pub mod cards;
pub mod global_env;
pub mod headless_restore;
pub mod levels;
pub mod matchmaking;
pub mod offers;
pub mod policy;
pub mod profiles;
pub mod tables;
pub mod talents;
pub mod xian_mo;
pub mod workers;
