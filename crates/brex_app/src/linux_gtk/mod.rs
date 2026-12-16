//! Linux GTK3 + WebKitGTK host implementation for Brexzen Search.

pub mod ffi;
pub mod host;

pub use host::{wake_gtk_loop, LinuxGtkHost};
