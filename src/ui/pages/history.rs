use adw::prelude::*;

/// Build the History destination.
///
/// The current release intentionally presents an honest empty state: transfer
/// snapshots are in-memory only and must not be described as a persistent log.
pub(in crate::ui) fn build(stack: &adw::ViewStack) -> gtk::Box {
    let history = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .hexpand(true)
        .vexpand(true)
        .build();
    let history_status = adw::StatusPage::builder()
        .icon_name("document-open-recent-symbolic")
        .title("History isn't saved yet")
        .description(
            "Current transfer activity is available in Transfers. Viloja does not save a searchable history across restarts yet.",
        )
        .vexpand(true)
        .build();
    history.append(&history_status);

    let view_transfers = gtk::Button::with_label("View current transfers");
    view_transfers.add_css_class("suggested-action");
    view_transfers.set_halign(gtk::Align::Center);
    let stack_for_history = stack.clone();
    view_transfers.connect_clicked(move |_| {
        stack_for_history.set_visible_child_name("transfers");
    });
    history.append(&view_transfers);

    history
}
