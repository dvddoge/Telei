//! Shared Windows media, transport and session implementation for both Telei clients.
pub mod audio;
mod broadcaster;
pub mod capture;
pub mod codec;
pub mod control;
pub mod diagnostics;
pub mod input;
mod net;
#[cfg(feature = "diagnostico-rede")]
pub use net::invite_addr;
pub mod opus;
pub mod outbox;
pub mod permission_toast;
pub mod session;
pub mod supabase;

/// Test binaries must not advertise a relay or play captured audio back to the host.
pub const LOCAL_TEST: bool = cfg!(any(test, feature = "local-test"));

#[cfg(test)]
mod tests;
