use adw::prelude::*;
use super::super::components::{make_card, make_content_page};

/// Compose the Transfers destination from the live request and activity groups.
pub(in crate::ui) fn build(
    incoming_group: &adw::PreferencesGroup,
    transfer_activity_group: &adw::PreferencesGroup,
) -> gtk::ScrolledWindow {
    let (page, content) = make_content_page(
        "Transfers",
        "Review incoming requests and follow the progress each backend can report.",
    );
    content.append(&incoming_group);
    content.append(&transfer_activity_group);
    content.append(&make_card(
        "About transfer status",
        "Submission is not proof of delivery. Byte progress and completion appear only when the selected backend reports them.",
    ));
    page
}
