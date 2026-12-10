use super::super::components::{make_card, make_content_page};
use adw::prelude::*;

/// Compose the Activity destination from incoming requests and session activity.
pub(in crate::ui) fn build(
    incoming_group: &adw::PreferencesGroup,
    transfer_activity_group: &adw::PreferencesGroup,
) -> gtk::ScrolledWindow {
    let (page, content) = make_content_page(
        "Activity",
        "Incoming requests and transfers from this session.",
    );
    content.append(incoming_group);
    content.append(transfer_activity_group);
    content.append(&make_card(
        "About transfer status",
        "Submission is not proof of delivery. Byte progress and completion appear only when the selected backend reports them.",
    ));
    page
}
