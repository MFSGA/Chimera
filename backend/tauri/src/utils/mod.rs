pub mod blocking;
/// 7
pub mod candy;
/// 11
pub mod collect;
/// 8
pub mod config;
/// 9
pub mod dirs;
pub mod dock;
pub mod exit;
pub mod help;
pub mod hwid;
/// 5
pub mod init;
pub mod main_thread;
/// 4
pub mod open;
pub mod path;
pub(crate) mod recovery_io;
pub(crate) mod redb_ext;
/// 6
pub mod resolve;
/// 3
pub mod sudo;
/// 10
#[cfg(target_os = "windows")]
pub mod winreg;

pub mod dialog;
pub(crate) mod task;

pub mod profiling;

pub mod proxy_env;
