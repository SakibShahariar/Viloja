use adw::prelude::*;

/// Compose the Home workspace from widgets whose state and callbacks are
/// owned by the application coordinator. This keeps page layout separate from
/// backend lifecycle and transfer-state orchestration.
pub(in crate::ui) struct HomePage {
    pub(in crate::ui) root: gtk::ScrolledWindow,
    pub(in crate::ui) clamp: adw::Clamp,
    pub(in crate::ui) content: gtk::Box,
    pub(in crate::ui) composer: gtk::Box,
}

pub(in crate::ui) fn build(
    nearby_content: &gtk::Box,
    selection_status: &adw::ActionRow,
    choose_button: &gtk::Button,
    send_selection_status: &gtk::Label,
    file_group: &gtk::ListBox,
    send_button: &gtk::Button,
    send_result_status: &adw::ActionRow,
    progress_row: &adw::ActionRow,
) -> HomePage {
    let composer = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(20)
        .css_classes(["card", "viloja-home-composer"])
        .build();

    let recipient_section = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .build();
    recipient_section.append(
        &gtk::Label::builder()
            .label("Recipient")
            .css_classes(["heading"])
            .xalign(0.0)
            .build(),
    );
    recipient_section.append(selection_status);
    composer.append(&recipient_section);

    let files_section = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(10)
        .build();
    files_section.append(
        &gtk::Label::builder()
            .label("Files to send")
            .css_classes(["title-3"])
            .xalign(0.0)
            .build(),
    );
    files_section.append(choose_button);
    files_section.append(send_selection_status);
    files_section.append(file_group);
    composer.append(&files_section);

    let transfer_status = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    transfer_status.append(send_result_status);
    transfer_status.append(progress_row);

    let transfer_section = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(10)
        .build();
    transfer_section.append(send_button);
    transfer_section.append(&transfer_status);
    composer.append(&transfer_section);

    let home = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .build();
    let home_clamp = adw::Clamp::builder()
        .maximum_size(980)
        .margin_start(24)
        .margin_end(24)
        .margin_top(24)
        .margin_bottom(32)
        .build();
    let home_content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(28)
        .build();
    home_content.append(nearby_content);
    home_content.append(&composer);
    home_clamp.set_child(Some(&home_content));
    home.set_child(Some(&home_clamp));

    HomePage {
        root: home,
        clamp: home_clamp,
        content: home_content,
        composer,
    }
}
