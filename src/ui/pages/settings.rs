use super::super::components::*;
use crate::{backends, diagnostics};
use adw::prelude::*;
use std::sync::mpsc::Sender;

/// Build the Settings destination and connect its local preference controls.
pub(in crate::ui) fn build(
    window: &adw::ApplicationWindow,
    backends: &BackendSlots,
    backend_locks: &BackendLocks,
    event_sender: &Sender<crate::backend::BackendEvent>,
    refresh_button: &gtk::Button,
    settings_backend_cards: &adw::PreferencesGroup,
) -> adw::PreferencesPage {
    let settings = make_page(
        "Settings",
        "Manage received files, inspect sharing service support, and troubleshoot issues.",
    );

    let preferences = gio::Settings::new("io.github.SakibShahariar.Viloja");
    let show_help = preferences.boolean("show-help-text");
    settings.set_description(if show_help {
        "Manage received files, inspect sharing service support, and troubleshoot issues."
    } else {
        ""
    });

    let appearance_group = adw::PreferencesGroup::builder()
        .title("Appearance")
        .build();
    let help_text_row = adw::SwitchRow::builder()
        .title("Show help text")
        .active(show_help)
        .build();
    appearance_group.add(&help_text_row);
    settings.add(&appearance_group);

    let settings_for_help = preferences.clone();
    let page_for_help = settings.clone();
    let window_for_help = window.clone();
    help_text_row.connect_active_notify(move |row| {
        let active = row.is_active();
        if settings_for_help.set_boolean("show-help-text", active).is_err() {
            row.set_active(!active);
            return;
        }
        page_for_help.set_description(if active {
            "Manage received files, inspect sharing service support, and troubleshoot issues."
        } else {
            ""
        });
        set_help_text_visible(&window_for_help, active);
        set_help_text_visible(&page_for_help, active);
    });

    let receiving_group = adw::PreferencesGroup::builder()
        .title("Receiving")
        .description("Incoming transfers always require approval. Received files are saved here.")
        .build();
    let folder_row = adw::ActionRow::builder()
        .title("Save location")
        .subtitle(backends::download_directory().to_string_lossy().as_ref())
        .build();
    folder_row.add_prefix(&gtk::Image::from_icon_name("folder-symbolic"));
    let choose_folder = make_action_row("Change folder…");
    choose_folder.add_prefix(&gtk::Image::from_icon_name("folder-open-symbolic"));
    let open_folder = make_action_row("Open download folder");
    open_folder.add_prefix(&gtk::Image::from_icon_name("folder-open-symbolic"));
    receiving_group.add(&folder_row);
    receiving_group.add(&choose_folder);
    receiving_group.add(&open_folder);
    settings.add(&receiving_group);

    let chooser_window = window.clone();
    let folder_for_chooser = folder_row.clone();
    let backends_for_folder = backends.clone();
    let events_for_folder = event_sender.clone();
    let button_for_folder = refresh_button.clone();
    let locks_for_folder = backend_locks.clone();
    choose_folder.connect_activated(move |_| {
        let dialog = gtk::FileChooserNative::new(
            Some("Choose download folder"),
            Some(&chooser_window),
            gtk::FileChooserAction::SelectFolder,
            Some("Select"),
            Some("Cancel"),
        );
        let folder_row = folder_for_chooser.clone();
        let backends = backends_for_folder.clone();
        let events = events_for_folder.clone();
        let button = button_for_folder.clone();
        let backend_locks = locks_for_folder.clone();
        dialog.connect_response(move |dialog, response| {
            if response == gtk::ResponseType::Accept {
                if let Some(path) = dialog.file().and_then(|file| file.path()) {
                    match backends::set_download_directory(path.clone()) {
                        Ok(()) => {
                            folder_row.set_subtitle(&path.to_string_lossy());
                            restart_backends(backends.clone(), backend_locks.clone(), events.clone(), button.clone());
                        }
                        Err(error) => {
                            folder_row.set_subtitle(&format!("Cannot use folder: {error}"));
                        }
                    }
                }
            }
            dialog.destroy();
        });
        dialog.show();
    });

    let folder_for_open = folder_row.clone();
    open_folder.connect_activated(move |_| {
        let path = backends::download_directory();
        let uri = gio::File::for_path(&path).uri();
        if let Err(error) =
            gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>)
        {
            folder_for_open.set_subtitle(&format!("Cannot open folder: {error}"));
        }
    });

    // Keep the existing live backend rows in their dedicated group.
    settings.add(settings_backend_cards);
    settings.add(&backend_limitations_details());

    let diagnostics_group = adw::PreferencesGroup::builder()
        .title("Troubleshooting")
        .description("Optional technical information for diagnosing problems.")
        .build();
    let diagnostics_expander = adw::ExpanderRow::builder()
        .title("Diagnostic logging")
        .subtitle("Control log detail and inspect or export recent entries.")
        .build();
    let verbosity = adw::ComboRow::builder()
        .title("Log verbosity")
        .subtitle("Choose how much diagnostic information Viloja records.")
        .model(&gtk::StringList::new(&[
            "Errors only",
            "Normal",
            "Verbose",
            "Off",
        ]))
        .build();
    verbosity.set_selected(diagnostics::verbosity_index());
    verbosity.connect_selected_notify(|row| diagnostics::set_verbosity(row.selected()));
    diagnostics_expander.add_row(&verbosity);

    let diagnostic_view = adw::ActionRow::builder()
        .title("Recent diagnostic entries")
        .subtitle(&tail_lines(&diagnostics::export(), 20))
        .subtitle_lines(8)
        .build();
    diagnostics_expander.add_row(&diagnostic_view);

    let refresh_diagnostics = make_action_row("Refresh diagnostics");
    let view_for_refresh = diagnostic_view.clone();
    refresh_diagnostics.connect_activated(move |_| {
        view_for_refresh.set_subtitle(&tail_lines(&diagnostics::export(), 20));
    });
    diagnostics_expander.add_row(&refresh_diagnostics);

    let copy_diagnostics = make_action_row("Copy diagnostics");
    let view_for_copy = diagnostic_view.clone();
    let diagnostic_display = gtk::prelude::WidgetExt::display(window);
    copy_diagnostics.connect_activated(move |_| {
        let exported = diagnostics::export();
        view_for_copy.set_subtitle(&tail_lines(&exported, 20));
        diagnostic_display.clipboard().set_text(&exported);
    });
    diagnostics_expander.add_row(&copy_diagnostics);

    let clear_diagnostics = make_action_row("Clear diagnostics");
    let view_for_clear = diagnostic_view.clone();
    clear_diagnostics.connect_activated(move |_| {
        diagnostics::clear();
        view_for_clear.set_subtitle("No diagnostic entries.");
    });
    diagnostics_expander.add_row(&clear_diagnostics);
    diagnostics_group.add(&diagnostics_expander);
    settings.add(&diagnostics_group);

    let about_group = adw::PreferencesGroup::builder()
        .title("About")
        .description(
            "Viloja is a native GNOME app for nearby-device discovery and wireless file sharing.",
        )
        .build();
    about_group.add(
        &adw::ActionRow::builder()
            .title("Version")
            .subtitle(env!("CARGO_PKG_VERSION"))
            .build(),
    );
    about_group.add(
        &adw::ActionRow::builder()
            .title("License")
            .subtitle("GNU General Public License v3.0 or later")
            .build(),
    );
    about_group.add(
        &adw::ActionRow::builder()
            .title("Source code")
            .subtitle("github.com/SakibShahariar/Viloja")
            .build(),
    );
    settings.add(&about_group);

    let preferences_for_map = preferences.clone();
    window.connect_map(move |window| {
        set_help_text_visible(window, preferences_for_map.boolean("show-help-text"));
    });
    set_help_text_visible(&settings, show_help);
    settings
}
