//! Backend implementations exposed to the application through neutral names.
//!
//! The GTK layer must depend only on the `backend` contract and this factory.
//! Protocol-specific modules live here so their names, identifiers, and wire
//! details never become part of the application-facing abstraction.

mod quickshare;
mod valent;

pub(crate) use quickshare::{
    download_directory, initialize_download_directory_from_settings, set_download_directory,
};

use crate::backend::SharingBackend;

/// Adapters the application starts with.
///
/// Two independent adapters are available. Quick Share supports inbound
/// requests with explicit approval; Valent remains outbound-only. Returning a
/// vector keeps protocol details out of the GTK application layer.
pub(crate) fn default_backends() -> Vec<Box<dyn SharingBackend>> {
    vec![
        valent::create_backend(),
        Box::new(quickshare::QuickShareBackend::new()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::BackendCapabilities;

    #[test]
    fn default_backends_are_exposed_through_the_shared_contract() {
        let adapters = default_backends();
        assert!(!adapters.is_empty());

        for adapter in adapters {
            let contract: &dyn SharingBackend = adapter.as_ref();
            let snapshot = contract.snapshot();
            assert!(!snapshot.display_name.is_empty());
            // Quick Share exposes receive + cancellation; Valent does not.
            // Pairing and router-free transfer remain absent.
            let capabilities: BackendCapabilities = snapshot.capabilities;
            if snapshot.display_name == "Quick Share" {
                assert!(capabilities.receive_files);
                assert!(capabilities.cancel_outgoing);
                assert!(capabilities.cancel_incoming);
            } else {
                assert!(!capabilities.receive_files);
                assert!(!capabilities.cancel_outgoing);
                assert!(!capabilities.cancel_incoming);
            }
            assert!(!capabilities.pairing);
            assert!(!capabilities.router_free_transfer);
        }
    }
}
