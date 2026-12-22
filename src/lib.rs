//! Shared Windows media, transport and session implementation for both Telei clients.
pub mod audio;
pub mod capture;
pub mod codec;
pub mod control;
pub mod input;
pub mod permission_toast;
mod net;
pub mod session;
pub mod supabase;

/// Test binaries must not advertise a relay or play captured audio back to the host.
pub const LOCAL_TEST: bool = cfg!(any(test, feature = "local-test"));

#[cfg(test)]
mod tests;
