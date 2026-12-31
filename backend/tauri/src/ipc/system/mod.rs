//! The desktop-only `system` commands. The shared ones are in
//! `chimera_rpc::commands::system`.

pub mod core;
#[cfg(desktop)]
pub mod icons;
pub mod os;
pub mod update;
pub mod window;
