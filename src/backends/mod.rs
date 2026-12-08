//! Backend implementations exposed to the application through neutral names.
//!
//! The GTK layer must depend only on the `backend` contract and this factory.
//! Protocol-specific modules live here so their names, identifiers, and wire
//! details never become part of the application-facing abstraction.

mod quickshare;
mod valent;

use crate::backend::SharingBackend;

/// Adapters the application starts with.
///
/// Currently one experimental adapter is available. Returning a vector keeps
/// the application-facing boundary ready for independent adapters without
/// making the UI aware of any concrete implementation.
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
            // Only the runtime-verified send path may be advertised. Receiving,
            // pairing, cancellation, and router-free transfer are still absent.
            let capabilities: BackendCapabilities = snapshot.capabilities;
            assert!(!capabilities.receive_files);
            assert!(!capabilities.cancel_outgoing);
            assert!(!capabilities.cancel_incoming);
            assert!(!capabilities.pairing);
            assert!(!capabilities.router_free_transfer);
        }
    }
}
