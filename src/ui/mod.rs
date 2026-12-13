mod components;
mod pages;

use self::components::*;
use crate::{backend, backends, diagnostics};
use adw::prelude::*;
use diagnostics::{DiagnosticEvent, DiagnosticLevel};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

static NEXT_SUBMISSION_FAILURE_ID: AtomicU64 = AtomicU64::new(1);

fn build_ui(app: &adw::Application) {
    let _ = backends::initialize_download_directory_from_settings();
    install_styles();
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Viloja")
        .default_width(1180)
        .default_height(700)
        .build();
    // The application only knows the shared contract and the neutral adapter
    // factory; it never constructs a protocol-specific backend itself.
    let available_backends = backends::default_backends();
    let backend_ids: Rc<Vec<backend::BackendId>> = Rc::new(
        available_backends.iter().map(|adapter| adapter.id()).collect(),
    );
    let mut initial_registry = backend::BackendRegistry::default();
    for adapter in &available_backends {
        initial_registry.register(adapter.snapshot());
    }
    let backend_registry = Rc::new(RefCell::new(initial_registry));
    let backends: BackendSlots = Rc::new(RefCell::new(
        available_backends.into_iter().map(Some).collect(),
    ));
    let backend_locks: BackendLocks = Rc::new(
        (0..backends.borrow().len()).map(|_| tokio::sync::Mutex::new(())).collect(),
    );
    let (event_sender, event_receiver) = mpsc::channel::<backend::BackendEvent>();
    let known_devices: Rc<RefCell<HashMap<backend::DeviceId, backend::Device>>> =
        Rc::new(RefCell::new(HashMap::new()));

    let header = adw::HeaderBar::new();
    let share_action = gtk::Button::from_icon_name("document-send-symbolic");
    share_action.set_tooltip_text(Some("Add files"));
    header.pack_start(&share_action);
    let menu_button = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .tooltip_text("Main menu")
        .build();
    let menu_popover = gtk::Popover::new();
    let menu_content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .margin_top(6)
        .margin_bottom(6)
        .margin_start(6)
        .margin_end(6)
        .build();
    let settings_menu_item = gtk::Button::with_label("Settings");
    settings_menu_item.set_halign(gtk::Align::Fill);
    menu_content.append(&settings_menu_item);
    menu_popover.set_child(Some(&menu_content));
    menu_button.set_popover(Some(&menu_popover));
    header.pack_end(&menu_button);
    let stack = adw::ViewStack::new();
    stack.set_vexpand(true);
    stack.set_hexpand(true);

    // Notification activation returns the user to the pending-request list.
    // The request remains in the queue until an explicit backend decision.
    let show_incoming_action =
        gio::SimpleAction::new("show-incoming", None);
    let stack_for_notification = stack.clone();
    let window_for_notification = window.clone();
    show_incoming_action.connect_activate(move |_, _| {
        stack_for_notification.set_visible_child_name("activity");
        window_for_notification.present();
    });
    app.add_action(&show_incoming_action);

    // Incoming requests are global attention items. Keep the banner visible on
    // either destination without opening a dialog or stealing focus.
    let incoming_banner_label = gtk::Label::builder()
        .label("Incoming file requests need your attention.")
        .xalign(0.0)
        .hexpand(true)
        .wrap(true)
        .build();
    let review_incoming_button = gtk::Button::with_label("Review");
    review_incoming_button.add_css_class("suggested-action");
    let incoming_banner_content = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(12)
        .margin_top(10)
        .margin_bottom(10)
        .margin_start(14)
        .margin_end(14)
        .build();
    incoming_banner_content.append(&gtk::Image::from_icon_name("mail-unread-symbolic"));
    incoming_banner_content.append(&incoming_banner_label);
    incoming_banner_content.append(&review_incoming_button);
    let incoming_banner = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideDown)
        .reveal_child(false)
        .child(&incoming_banner_content)
        .build();
    incoming_banner.add_css_class("card");

    // Libadwaita owns page selection and adapts the switcher to the available
    // width. The bottom switcher is revealed on narrow windows by a breakpoint.

    // Shared selection and transfer state
    let selected_device: SelectedDevice = Rc::new(RefCell::new(None));
    let selected_device_available = Rc::new(Cell::new(false));
    let selected_files: Rc<RefCell<Vec<PathBuf>>> = Rc::new(RefCell::new(Vec::new()));
    let recent_transfers: Rc<RefCell<Vec<backend::TransferSnapshot>>> =
        Rc::new(RefCell::new(Vec::new()));
    let retry_requests: RetryRequests = Rc::new(RefCell::new(HashMap::new()));
    let retry_callback: RetryCallback = Rc::new(RefCell::new(None));
    let cancel_callback: CancelCallback = Rc::new(RefCell::new(None));
    let file_rows: FlowRows = Rc::new(RefCell::new(Vec::new()));
    let recent_rows: GroupRows = Rc::new(RefCell::new(Vec::new()));
    let send_device_rows: FlowRows = Rc::new(RefCell::new(Vec::new()));
    let nearby_device_rows: FlowRows = Rc::new(RefCell::new(Vec::new()));
    let send_callback: Rc<RefCell<Option<Box<dyn Fn(DeviceSelection)>>>> =
        Rc::new(RefCell::new(None));
    let nearby_click: Rc<RefCell<Option<Box<dyn Fn(DeviceSelection)>>>> =
        Rc::new(RefCell::new(None));
    let selection_status = adw::ActionRow::builder()
        .title("Selected destination")
        .subtitle("No device selected.")
        .build();
    let recent_group = adw::PreferencesGroup::builder()
        .title("Recent requests")
        .description("Submitted transfers and the progress reported by each backend.")
        .build();
    let transfer_activity_group = adw::PreferencesGroup::builder()
        .title("Transfer activity")
        .description("Progress and outcomes reported by active backends. Not every backend provides live progress or delivery confirmation.")
        .build();
    let transfer_activity_rows: GroupRows = Rc::new(RefCell::new(Vec::new()));
    let incoming_requests: Rc<RefCell<Vec<backend::IncomingTransfer>>> =
        Rc::new(RefCell::new(Vec::new()));
    let incoming_group = adw::PreferencesGroup::builder()
        .title("Incoming requests")
        .description("Nothing is accepted unless you press Accept. Accepted files are saved to ~/Downloads/Viloja.")
        .build();
    let incoming_rows: GroupRows = Rc::new(RefCell::new(Vec::new()));
    let incoming_status = adw::ActionRow::builder()
        .title("Request status")
        .subtitle("No decision submitted.")
        .build();
    let decision_callback: Rc<
        RefCell<
            Option<Box<dyn Fn(backend::BackendId, backend::TransferId, backend::IncomingDecision)>>,
        >,
    > = Rc::new(RefCell::new(None));
    let settings_backend_cards = adw::PreferencesGroup::builder()
        .title("Sharing backends")
        .description("Availability and capabilities reported by each installed adapter.")
        .build();
    let settings_backend_rows: GroupRows = Rc::new(RefCell::new(Vec::new()));
    let send_device_group = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    let nearby_device_flow = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    let progress_row = adw::ActionRow::builder()
        .title("Transfer progress")
        .subtitle("No active transfer.")
        .build();
    let progress_bar = gtk::ProgressBar::builder()
        .fraction(0.0)
        .valign(gtk::Align::Center)
        .build();
    progress_row.add_suffix(&progress_bar);
    let send_button = gtk::Button::with_label("Send to selected device");
    send_button.add_css_class("suggested-action");
    send_button.set_hexpand(true);
    send_button.set_halign(gtk::Align::Fill);
    send_button.set_height_request(44);
    send_button.set_sensitive(false);
    let send_state_device = selected_device.clone();
    let send_state_files = selected_files.clone();
    let send_state_available = selected_device_available.clone();
    let send_state_button = send_button.clone();
    selection_status.connect_subtitle_notify(move |_| {
        send_state_button.set_sensitive(send_is_ready(
            &send_state_device,
            &send_state_files,
            send_state_available.get(),
        ));
    });
    let send_result_status = adw::ActionRow::builder()
        .title("Last request")
        .subtitle("No transfer requested.")
        .build();
    let send_spinner = gtk::Spinner::builder()
        .width_request(16)
        .height_request(16)
        .visible(false)
        .build();
    send_result_status.add_prefix(&send_spinner);

    // Nearby page layout lives in its page module; discovery state and callbacks
    // remain owned by the application module.
    let nearby_page = pages::nearby::build(
        !backends.borrow().is_empty(),
        &nearby_device_flow,
        &nearby_device_rows,
        &known_devices,
        &backend_registry,
        &selected_device,
        &nearby_click,
    );
    let discovery_status = nearby_page.discovery_status.clone();
    let discovery_spinner = nearby_page.discovery_spinner.clone();
    let refresh_button = nearby_page.refresh_button.clone();
    let nearby_empty_state = nearby_page.empty_state.clone();
    let nearby_content = nearby_page.content.clone();
    let discovery_header = nearby_page.header.clone();
    let discovery_header_spacer = nearby_page.header_spacer.clone();

    let selected_for_nearby = selected_device.clone();
    let selected_available_for_nearby = selected_device_available.clone();
    let status_for_nearby = selection_status.clone();
    let send_button_for_nearby = send_button.clone();
    let devices_for_nearby = known_devices.clone();
    *nearby_click.borrow_mut() = Some(Box::new(move |choice| {
        *selected_for_nearby.borrow_mut() = Some(choice.clone());
        if let Some(device) = devices_for_nearby.borrow().get(&choice.device) {
            selected_available_for_nearby.set(device.reachable);
            let destination_text = format!("Selected destination: {}", device.name);
            status_for_nearby.set_subtitle(if device.reachable {
                &destination_text
            } else {
                "Selected destination is offline."
            });
            send_button_for_nearby.set_label(&format!("Send to {}", device.name));
        }
    }));

    let backends_for_refresh = backends.clone();
    let events_for_refresh = event_sender.clone();
    let button_for_refresh = refresh_button.clone();
    let devices_for_refresh = known_devices.clone();
    let backend_locks_for_refresh = backend_locks.clone();
    let selected_for_refresh = selected_device.clone();
    let selected_available_for_refresh = selected_device_available.clone();
    let selection_status_for_refresh = selection_status.clone();
    let status_for_refresh = discovery_status.clone();
    let spinner_for_refresh = discovery_spinner.clone();
    let nearby_flow_for_refresh = nearby_device_flow.clone();
    let nearby_rows_for_refresh = nearby_device_rows.clone();
    let nearby_empty_for_refresh = nearby_empty_state.clone();
    let registry_for_refresh = backend_registry.clone();
    let nearby_cb_for_refresh = nearby_click.clone();
    refresh_button.connect_clicked(move |_| {
        devices_for_refresh.borrow_mut().clear();
        selected_available_for_refresh.set(false);
        if selected_for_refresh.borrow().is_some() {
            selection_status_for_refresh.set_subtitle("Rediscovering selected device…");
        }
        render_nearby_devices(
            &nearby_flow_for_refresh,
            &nearby_rows_for_refresh,
            &nearby_empty_for_refresh,
            &devices_for_refresh.borrow(),
            &registry_for_refresh.borrow(),
            &selected_for_refresh,
            &nearby_cb_for_refresh,
        );
        status_for_refresh.set_label("Scanning for nearby devices…");
        spinner_for_refresh.set_visible(true);
        spinner_for_refresh.start();
        button_for_refresh.set_sensitive(false);
        start_backends(
            backends_for_refresh.clone(),
            backend_locks_for_refresh.clone(),
            events_for_refresh.clone(),
            button_for_refresh.clone(),
        );
    });

    let receiver = event_receiver;
    let devices_for_events = known_devices.clone();
    let selected_for_events = selected_device.clone();
    let selected_available_for_events = selected_device_available.clone();
    let selection_status_for_events = selection_status.clone();
    let status_for_events = discovery_status.clone();
    let spinner_for_events = discovery_spinner.clone();
    let registry_for_events = backend_registry.clone();
    let nearby_flow_for_events = nearby_device_flow.clone();
    let nearby_rows_for_events = nearby_device_rows.clone();
    let nearby_empty_for_events = nearby_empty_state.clone();
    let nearby_cb_for_events = nearby_click.clone();
    let settings_cards_for_events = settings_backend_cards.clone();
    let settings_rows_for_events = settings_backend_rows.clone();
    let progress_for_events = progress_row.clone();
    let bar_for_events = progress_bar.clone();
    let transfers_for_events = recent_transfers.clone();
    let retry_requests_for_events = retry_requests.clone();
    let retry_callback_for_events = retry_callback.clone();
    let cancel_callback_for_events = cancel_callback.clone();
    let recent_group_for_events = recent_group.clone();
    let recent_rows_for_events = recent_rows.clone();
    let activity_group_for_events = transfer_activity_group.clone();
    let activity_rows_for_events = transfer_activity_rows.clone();
    let incoming_group_for_events = incoming_group.clone();
    let incoming_rows_for_events = incoming_rows.clone();
    let incoming_for_events = incoming_requests.clone();
    let decision_for_events = decision_callback.clone();
    let incoming_banner_for_events = incoming_banner.clone();
    let incoming_banner_label_for_events = incoming_banner_label.clone();
    let app_for_events = app.clone();
    let send_devices_for_events = send_device_group.clone();
    let send_rows_for_events = send_device_rows.clone();
    let files_for_events = selected_files.clone();
    let send_cb_for_events = send_callback.clone();

    glib::timeout_add_local(Duration::from_millis(50), move || {
        loop {
            let event = match receiver.try_recv() {
                Ok(event) => event,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return glib::ControlFlow::Break,
            };

            match event {
                backend::BackendEvent::StateChanged(state) => match state {
                    backend::BackendState::Starting => {
                        status_for_events.set_label("Scanning for nearby devices…");
                        spinner_for_events.set_visible(true);
                        spinner_for_events.start();
                    }
                    backend::BackendState::Running => {
                        let count = devices_for_events.borrow().len();
                        if count == 0 {
                            status_for_events.set_label("Looking for nearby devices…");
                            spinner_for_events.set_visible(true);
                            spinner_for_events.start();
                        } else {
                            spinner_for_events.stop();
                            spinner_for_events.set_visible(false);
                            status_for_events.set_label(&format!(
                                "{count} device{} found",
                                if count == 1 { "" } else { "s" }
                            ));
                        }
                    }
                    backend::BackendState::Unavailable { .. }
                    | backend::BackendState::Failed { .. } => {
                        devices_for_events.borrow_mut().clear();
                        selected_available_for_events.set(false);
                        if selected_for_events.borrow().is_some() {
                            selection_status_for_events
                                .set_subtitle("Selected destination is unavailable.");
                        }
                        redraw_device_views(
                            &devices_for_events.borrow(),
                            &registry_for_events.borrow(),
                            &nearby_flow_for_events,
                            &nearby_rows_for_events,
                            &nearby_empty_for_events,
                            &selected_for_events,
                            &nearby_cb_for_events,
                            &send_devices_for_events,
                            &send_rows_for_events,
                            &files_for_events,
                            &transfers_for_events.borrow(),
                            &send_cb_for_events,
                        );
                        spinner_for_events.stop();
                        spinner_for_events.set_visible(false);
                        status_for_events.set_label("Backend unavailable — retrying");
                        diagnostics::record(
                            DiagnosticLevel::Error,
                            DiagnosticEvent::BackendUnavailable,
                        );
                    }
                    backend::BackendState::Stopped => {
                        spinner_for_events.stop();
                        spinner_for_events.set_visible(false);
                        status_for_events.set_label("Discovery stopped");
                    }
                    backend::BackendState::Stopping => {
                        spinner_for_events.stop();
                        spinner_for_events.set_visible(false);
                        status_for_events.set_label("Stopping discovery…");
                    }
                },
                backend::BackendEvent::DeviceDiscovered(device)
                | backend::BackendEvent::DeviceUpdated(device) => {
                    devices_for_events
                        .borrow_mut()
                        .insert(device.id.clone(), device);
                    if let Some(selection) = selected_for_events.borrow().as_ref() {
                        if let Some(selected) = devices_for_events.borrow().get(&selection.device) {
                            selected_available_for_events.set(selected.reachable);
                            let destination_text =
                                format!("Selected destination: {}", selected.name);
                            selection_status_for_events.set_subtitle(if selected.reachable {
                                &destination_text
                            } else {
                                "Selected destination is offline."
                            });
                        }
                    }
                    let devices = devices_for_events.borrow();
                    redraw_device_views(
                        &devices,
                        &registry_for_events.borrow(),
                        &nearby_flow_for_events,
                        &nearby_rows_for_events,
                        &nearby_empty_for_events,
                        &selected_for_events,
                        &nearby_cb_for_events,
                        &send_devices_for_events,
                        &send_rows_for_events,
                        &files_for_events,
                        &transfers_for_events.borrow(),
                        &send_cb_for_events,
                    );
                    spinner_for_events.stop();
                    spinner_for_events.set_visible(false);
                    let count = devices.len();
                    status_for_events.set_label(&format!(
                        "{count} device{} found",
                        if count == 1 { "" } else { "s" }
                    ));
                    diagnostics::record(
                        DiagnosticLevel::Info,
                        DiagnosticEvent::DiscoveryCompleted {
                            device_count: count,
                        },
                    );
                }
                backend::BackendEvent::DeviceLost(device_id) => {
                    devices_for_events.borrow_mut().remove(&device_id);
                    if selected_for_events
                        .borrow()
                        .as_ref()
                        .is_some_and(|selection| selection.device == device_id)
                    {
                        selected_available_for_events.set(false);
                        selection_status_for_events
                            .set_subtitle("Selected destination is offline.");
                    }
                    redraw_device_views(
                        &devices_for_events.borrow(),
                        &registry_for_events.borrow(),
                        &nearby_flow_for_events,
                        &nearby_rows_for_events,
                        &nearby_empty_for_events,
                        &selected_for_events,
                        &nearby_cb_for_events,
                        &send_devices_for_events,
                        &send_rows_for_events,
                        &files_for_events,
                        &transfers_for_events.borrow(),
                        &send_cb_for_events,
                    );
                    let count = devices_for_events.borrow().len();
                    if count == 0 {
                        status_for_events.set_label("No devices currently visible — scanning…");
                        spinner_for_events.set_visible(true);
                        spinner_for_events.start();
                    } else {
                        status_for_events.set_label(&format!(
                            "{count} device{} found",
                            if count == 1 { "" } else { "s" }
                        ));
                        spinner_for_events.stop();
                        spinner_for_events.set_visible(false);
                    }
                }
                backend::BackendEvent::BackendSnapshotChanged(snapshot) => {
                    registry_for_events.borrow_mut().register(snapshot);
                    render_backend_capabilities(
                        &settings_cards_for_events,
                        &settings_rows_for_events,
                        &registry_for_events.borrow(),
                    );
                    redraw_device_views(
                        &devices_for_events.borrow(),
                        &registry_for_events.borrow(),
                        &nearby_flow_for_events,
                        &nearby_rows_for_events,
                        &nearby_empty_for_events,
                        &selected_for_events,
                        &nearby_cb_for_events,
                        &send_devices_for_events,
                        &send_rows_for_events,
                        &files_for_events,
                        &transfers_for_events.borrow(),
                        &send_cb_for_events,
                    );
                }
                backend::BackendEvent::IncomingTransfer(request) => {
                    let mut requests = incoming_for_events.borrow_mut();
                    let is_new = upsert_incoming_request(&mut requests, request.clone());
                    let count = requests.len();
                    let file_count = request.file_names.len();
                    incoming_banner_label_for_events.set_label(&format!(
                        "{count} incoming request{} waiting for your approval.",
                        if count == 1 { "" } else { "s" }
                    ));
                    incoming_banner_for_events.set_reveal_child(true);
                    if is_new {
                        let notification = gio::Notification::new("Incoming file request");
                        notification.set_body(Some(&format!(
                            "{} wants to send {} file{}.",
                            request.device.name,
                            file_count,
                            if file_count == 1 { "" } else { "s" }
                        )));
                        notification.set_default_action("app.show-incoming");
                        app_for_events.send_notification(
                            Some(&format!("incoming-{}", request.id.0)),
                            &notification,
                        );
                    }
                    render_incoming_requests(
                        &incoming_group_for_events,
                        &incoming_rows_for_events,
                        &incoming_for_events,
                        &decision_for_events,
                    );
                }
                backend::BackendEvent::TransferUpdated(snapshot) => {
                    let percent = snapshot.progress_percent();
                    let state = transfer_description(
                        &snapshot.backend,
                        &snapshot.direction,
                        &snapshot.state,
                    );
                    progress_for_events.set_subtitle(&match percent {
                        Some(percent) => format!("{state} · {percent}%"),
                        None => state.to_string(),
                    });
                    bar_for_events
                        .set_fraction(percent.map(|percent| percent as f64 / 100.0).unwrap_or(0.0));
                    let terminal = matches!(
                        &snapshot.state,
                        backend::TransferState::Completed
                            | backend::TransferState::Rejected
                            | backend::TransferState::Cancelled
                            | backend::TransferState::Failed { .. }
                    );
                    if matches!(
                        &snapshot.state,
                        backend::TransferState::Completed
                            | backend::TransferState::Rejected
                            | backend::TransferState::Cancelled
                    ) {
                        retry_requests_for_events.borrow_mut().remove(&snapshot.id);
                    }
                    if terminal && snapshot.direction == backend::TransferDirection::Incoming {
                        let mut requests = incoming_for_events.borrow_mut();
                        requests.retain(|request| request.id != snapshot.id);
                        let pending = incoming_for_events.borrow().len();
                        incoming_banner_label_for_events.set_label(&format!(
                            "{pending} incoming request{} waiting for your approval.",
                            if pending == 1 { "" } else { "s" }
                        ));
                        incoming_banner_for_events.set_reveal_child(pending > 0);
                        render_incoming_requests(
                            &incoming_group_for_events,
                            &incoming_rows_for_events,
                            &incoming_for_events,
                            &decision_for_events,
                        );
                    }
                    upsert_transfer(&transfers_for_events, snapshot);
                    render_recent_transfers(
                        &recent_group_for_events,
                        &recent_rows_for_events,
                        &transfers_for_events.borrow(),
                        &retry_requests_for_events,
                        &retry_callback_for_events,
                        &cancel_callback_for_events,
                    );
                    render_transfer_activity(
                        &activity_group_for_events,
                        &activity_rows_for_events,
                        &transfers_for_events.borrow(),
                        &cancel_callback_for_events,
                    );
                    redraw_device_views(
                        &devices_for_events.borrow(),
                        &registry_for_events.borrow(),
                        &nearby_flow_for_events,
                        &nearby_rows_for_events,
                        &nearby_empty_for_events,
                        &selected_for_events,
                        &nearby_cb_for_events,
                        &send_devices_for_events,
                        &send_rows_for_events,
                        &files_for_events,
                        &transfers_for_events.borrow(),
                        &send_cb_for_events,
                    );
                }
            }
        }
        glib::ControlFlow::Continue
    });

    let backends_for_close = backends.clone();
    let locks_for_close = backend_locks.clone();
    let window_for_close = window.clone();
    let shutdown_started = Rc::new(Cell::new(false));
    let shutdown_complete = Rc::new(Cell::new(false));
    window.connect_close_request(move |_| {
        if shutdown_complete.get() {
            return glib::Propagation::Proceed;
        }
        if !shutdown_started.replace(true) {
            let backends = backends_for_close.clone();
            let locks = locks_for_close.clone();
            let window = window_for_close.clone();
            let shutdown_complete = shutdown_complete.clone();
            glib::MainContext::default().spawn_local(async move {
                stop_backends(backends, locks).await;
                shutdown_complete.set(true);
                window.close();
            });
        }
        glib::Propagation::Stop
    });

    // Home combines nearby discovery and the share composer in one workspace.

    // Send files - transfer workspace, not a settings form
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(20)
        .build();

    content.append(
        &gtk::Label::builder()
            .label("Files to send")
            .css_classes(["title-3"])
            .xalign(0.0)
            .build(),
    );
    content.append(
        &gtk::Label::builder()
            .label("Recipient")
            .css_classes(["heading"])
            .xalign(0.0)
            .build(),
    );
    content.append(&selection_status);

    let choose_button = gtk::Button::builder()
        .css_classes(["suggested-action"])
        .halign(gtk::Align::Start)
        .build();
    let choose_content = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .build();
    choose_content.append(&gtk::Image::from_icon_name("document-open-symbolic"));
    choose_content.append(&gtk::Label::new(Some("Add files")));
    choose_button.set_child(Some(&choose_content));
    let send_selection_status = gtk::Label::builder()
        .label("No files selected yet")
        .css_classes(["dim-label"])
        .xalign(0.0)
        .build();
    content.append(&choose_button);
    content.append(&send_selection_status);

    let file_group = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    let remove_file_callback: RemoveFileCallback = Rc::new(RefCell::new(None));
    let remove_file_callback_weak = Rc::downgrade(&remove_file_callback);
    *remove_file_callback.borrow_mut() = Some(Box::new({
        let files = selected_files.clone();
        let list = file_group.clone();
        let rows = file_rows.clone();
        let button = send_button.clone();
        let device = selected_device.clone();
        let device_available = selected_device_available.clone();
        let status = send_selection_status.clone();
        let destinations = send_device_group.clone();
        move |removed_path| {
            files.borrow_mut().retain(|path| path != &removed_path);
            let remaining = files.borrow().len();
            if let Some(callback) = remove_file_callback_weak.upgrade() {
                render_selected_files(&list, &rows, &files.borrow(), &callback);
            }
            status.set_label(&selected_files_summary(&files.borrow()));
            destinations.set_sensitive(remaining > 0);
            button.set_sensitive(send_is_ready(&device, &files, device_available.get()));
        }
    }));
    render_selected_files(
        &file_group,
        &file_rows,
        &selected_files.borrow(),
        &remove_file_callback,
    );
    content.append(&file_group);

    let transfer_card = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(10)
        .build();
    let transfer_status = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    transfer_status.append(&send_result_status);
    transfer_status.append(&progress_row);
    transfer_card.append(&send_button);
    transfer_card.append(&transfer_status);
    content.append(&transfer_card);

    // Merge discovery and the composer into one scrolling Home workspace.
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
    home_content.append(&nearby_content);
    home_content.append(&content);
    home_clamp.set_child(Some(&home_content));
    home.set_child(Some(&home_clamp));
    stack.add_titled_with_icon(&home, Some("home"), "Home", "document-send-symbolic");
    let choose_for_header = choose_button.clone();
    share_action.connect_clicked(move |_| choose_for_header.emit_clicked());

    // Transfer state is prepared here; page layout is owned by its module.
    render_transfer_activity(
        &transfer_activity_group,
        &transfer_activity_rows,
        &recent_transfers.borrow(),
        &cancel_callback,
    );
    incoming_group.add(&incoming_status);
    render_incoming_requests(
        &incoming_group,
        &incoming_rows,
        &incoming_requests,
        &decision_callback,
    );
    let transfers = pages::transfers::build(&incoming_group, &transfer_activity_group);
    stack.add_titled_with_icon(
        &transfers,
        Some("activity"),
        "Activity",
        "document-open-recent-symbolic",
    );

    // Settings page construction and its local controls live in their own module.
    let settings = pages::settings::build(
        &window,
        &backends,
        &backend_locks,
        &event_sender,
        &refresh_button,
        &settings_backend_cards,
    );
    let settings_window = adw::PreferencesWindow::new();
    settings_window.set_title(Some("Settings"));
    settings_window.set_transient_for(Some(&window));
    settings_window.set_default_size(760, 700);
    settings_window.add(&settings);
    let settings_window_for_menu = settings_window.clone();
    settings_menu_item.connect_clicked(move |_| settings_window_for_menu.present());
    stack.set_visible_child_name("home");

    let switcher = adw::ViewSwitcher::new();
    switcher.set_stack(Some(&stack));
    switcher.set_policy(adw::ViewSwitcherPolicy::Wide);
    header.set_title_widget(Some(&switcher));

    let switcher_bar = adw::ViewSwitcherBar::new();
    switcher_bar.set_stack(Some(&stack));

    let main_content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();
    main_content.append(&incoming_banner);
    main_content.append(&stack);

    let stack_for_incoming = stack.clone();
    let window_for_incoming = window.clone();
    review_incoming_button.connect_clicked(move |_| {
        stack_for_incoming.set_visible_child_name("activity");
        window_for_incoming.present();
    });

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&main_content));
    toolbar.add_bottom_bar(&switcher_bar);
    window.set_content(Some(&toolbar));

    // Below this width the header switcher is replaced by a full-width bottom
    // switcher, keeping Home and Activity reachable without a sidebar
    // competing with the content area.
    window.set_width_request(360);
    window.set_height_request(480);
    let narrow_navigation = adw::Breakpoint::new(
        adw::BreakpointCondition::parse("max-width: 650sp")
            .expect("the narrow navigation breakpoint is valid"),
    );
    narrow_navigation.add_setter(&switcher_bar, "reveal", Some(&true.to_value()));
    narrow_navigation.add_setter(&header, "title-widget", None);
    window.add_breakpoint(narrow_navigation);

    // Compact content layout: stack the Nearby heading and refresh action,
    // and reclaim horizontal space on narrow windows without changing the
    // desktop layout.
    let compact_content = adw::Breakpoint::new(
        adw::BreakpointCondition::parse("max-width: 500sp")
            .expect("the compact content breakpoint is valid"),
    );
    compact_content.add_setter(
        &discovery_header,
        "orientation",
        Some(&gtk::Orientation::Vertical.to_value()),
    );
    compact_content.add_setter(&discovery_header_spacer, "visible", Some(&false.to_value()));
    compact_content.add_setter(&refresh_button, "halign", Some(&gtk::Align::End.to_value()));
    compact_content.add_setter(&home_clamp, "margin-start", Some(&16i32.to_value()));
    compact_content.add_setter(&home_clamp, "margin-end", Some(&16i32.to_value()));
    compact_content.add_setter(&home_content, "spacing", Some(&20i32.to_value()));
    compact_content.add_setter(&nearby_content, "spacing", Some(&16i32.to_value()));
    compact_content.add_setter(&content, "spacing", Some(&16i32.to_value()));
    window.add_breakpoint(compact_content);

    // Keep file selection in one path so the native chooser and GTK drop
    // target append files identically, preserve existing selections, and refresh
    // the same composer state.
    let add_selected_paths: Rc<dyn Fn(Vec<PathBuf>)> = {
        let files = selected_files.clone();
        let group = file_group.clone();
        let rows = file_rows.clone();
        let remove_callback = remove_file_callback.clone();
        let status = send_selection_status.clone();
        let button = send_button.clone();
        let device = selected_device.clone();
        let device_available = selected_device_available.clone();
        let result = send_result_status.clone();
        let destinations = send_device_group.clone();
        let destination_rows = send_device_rows.clone();
        let devices = known_devices.clone();
        let registry = backend_registry.clone();
        let transfers = recent_transfers.clone();
        let send_cb = send_callback.clone();
        Rc::new(move |paths| {
            let mut combined = files.borrow().clone();
            for path in paths {
                if path.is_file() && !combined.contains(&path) {
                    combined.push(path);
                }
            }
            let count = combined.len();
            *files.borrow_mut() = combined.clone();
            render_selected_files(&group, &rows, &combined, &remove_callback);
            destinations.set_sensitive(count > 0);
            render_send_devices(
                &destinations,
                &destination_rows,
                &devices.borrow(),
                &registry.borrow(),
                &files,
                &transfers.borrow(),
                &send_cb,
            );
            button.set_sensitive(send_is_ready(&device, &files, device_available.get()));
            result.set_subtitle("No transfer requested.");
            status.set_label(&if count == 0 {
                "No usable local files were selected.".to_string()
            } else {
                selected_files_summary(&combined)
            });
        })
    };

    // GTK receives file-manager drops as a GdkFileList. Only local regular
    // files are accepted; remote URIs and folders are ignored.
    file_group.set_tooltip_text(Some("Drop files here to add them"));
    file_group.add_css_class("viloja-file-drop-target");
    let file_drop_target = gtk::DropTarget::new(
        gtk::gdk::FileList::static_type(),
        gtk::gdk::DragAction::COPY,
    );
    let add_dropped_paths = add_selected_paths.clone();
    file_drop_target.connect_drop(move |_, value, _, _| {
        let Ok(file_list) = value.get::<gtk::gdk::FileList>() else {
            return false;
        };
        let paths = file_list
            .files()
            .into_iter()
            .filter_map(|file| file.path())
            .collect();
        add_dropped_paths(paths);
        true
    });
    file_group.add_controller(file_drop_target);

    let chooser_window = window.clone();
    let status_label = send_selection_status.clone();
    let files_for_chooser = selected_files.clone();
    let device_for_chooser = selected_device.clone();
    let device_available_for_chooser = selected_device_available.clone();
    let button_for_chooser = send_button.clone();
    let result_for_chooser = send_result_status.clone();
    let file_group_for_chooser = file_group.clone();
    let file_rows_for_chooser = file_rows.clone();
    let remove_callback_for_chooser = remove_file_callback.clone();
    let send_devices_for_chooser = send_device_group.clone();
    let send_rows_for_chooser = send_device_rows.clone();
    let send_cb_for_chooser = send_callback.clone();
    let devices_for_chooser = known_devices.clone();
    let registry_for_chooser = backend_registry.clone();
    let transfers_for_chooser = recent_transfers.clone();
    let add_paths_for_chooser = add_selected_paths.clone();
    choose_button.connect_clicked(move |_| {
        let chooser = gtk::FileChooserNative::new(
            Some("Choose files to send"),
            Some(&chooser_window),
            gtk::FileChooserAction::Open,
            Some("Select"),
            Some("Cancel"),
        );
        chooser.set_select_multiple(true);

        let add_paths = add_paths_for_chooser.clone();
        chooser.connect_response(move |dialog, response| {
            if response == gtk::ResponseType::Accept {
                let model = dialog.files();
                let selected: Vec<PathBuf> = (0..model.n_items())
                    .filter_map(|index| model.item(index))
                    .filter_map(|item| item.downcast::<gio::File>().ok())
                    .filter_map(|file| file.path())
                    .collect();
                add_paths(selected);
            }
            dialog.destroy();
        });
        chooser.show();
    });

    let do_send: Rc<dyn Fn(DeviceSelection, Option<backend::TransferId>)> = {
        let backends = backends.clone();
        let backend_locks = backend_locks.clone();
        let backend_ids = backend_ids.clone();
        let files = selected_files.clone();
        let button = send_button.clone();
        let result = send_result_status.clone();
        let spinner = send_spinner.clone();
        let selection_status = send_selection_status.clone();
        let file_group = file_group.clone();
        let file_rows = file_rows.clone();
        let remove_callback = remove_file_callback.clone();
        let destinations = send_device_group.clone();
        let transfers = recent_transfers.clone();
        let retry_requests = retry_requests.clone();
        let retry_callback = retry_callback.clone();
        let recent_group = recent_group.clone();
        let recent_rows = recent_rows.clone();
        let activity_group = transfer_activity_group.clone();
        let activity_rows = transfer_activity_rows.clone();
        let selected_device = selected_device.clone();
        let selected_device_available = selected_device_available.clone();
        let known_devices = known_devices.clone();
        let cancel_callback = cancel_callback.clone();
        Rc::new(move |selection: DeviceSelection, retry_id: Option<backend::TransferId>| {
            let files_for_request = files.borrow().clone();
            let files_for_retry = files_for_request.clone();
            if files_for_request.is_empty() {
                result.set_subtitle("Select at least one file first.");
                return;
            }
            let backend_id = selection.backend.clone();
            let index = backend_ids.iter().position(|id| id == &backend_id);
            let Some(index) = index else {
                result.set_subtitle("The backend for this device is not available.");
                return;
            };

            button.set_sensitive(false);
            spinner.set_visible(true);
            spinner.start();
            result.set_subtitle("Submitting the request…");
            let backends = backends.clone();
            let backend_locks = backend_locks.clone();
            let button = button.clone();
            let result = result.clone();
            let spinner = spinner.clone();
            let device_check = selected_device.clone();
            let device_available_check = selected_device_available.clone();
            let files_check = files.clone();
            let selection_status = selection_status.clone();
            let file_group = file_group.clone();
            let file_rows = file_rows.clone();
            let remove_callback = remove_callback.clone();
            let destinations = destinations.clone();
            let transfers = transfers.clone();
            let retry_requests = retry_requests.clone();
            let retry_callback = retry_callback.clone();
            let recent_group = recent_group.clone();
            let recent_rows = recent_rows.clone();
            let activity_group = activity_group.clone();
            let activity_rows = activity_rows.clone();
            let known_devices = known_devices.clone();
            let cancel_callback = cancel_callback.clone();
            glib::MainContext::default().spawn_local(async move {
                let _guard = backend_locks[index].lock().await;
                let adapter = backends.borrow_mut()[index].take();
                let Some(mut adapter) = adapter else {
                    spinner.set_visible(false);
                    spinner.stop();
                    result.set_subtitle("The backend for this device is not available.");
                    button.set_sensitive(send_is_ready(
                        &device_check,
                        &files_check,
                        device_available_check.get(),
                    ));
                    return;
                };
                // Keep a retry entry until the adapter is actually available.
                // A busy adapter must not consume the user's only retry action.
                if let Some(retry_id) = retry_id.as_ref() {
                    retry_requests.borrow_mut().remove(retry_id);
                }
                let selection_for_retry = selection.clone();
                let files_for_retry = files_for_retry.clone();
                let outcome = adapter
                    .send_files(backend::SendRequest {
                        device_id: selection.device.clone(),
                        files: files_for_request,
                    })
                    .await;
                backends.borrow_mut()[index] = Some(adapter);

                match outcome {
                    Ok(id) => {
                        retry_requests
                            .borrow_mut()
                            .insert(id.clone(), (selection_for_retry, files_for_retry));
                        files_check.borrow_mut().clear();
                        selection_status.set_label("No files selected yet");
                        render_selected_files(
                            &file_group,
                            &file_rows,
                            &files_check.borrow(),
                            &remove_callback,
                        );
                        destinations.set_sensitive(false);
                        result.set_subtitle(&format!(
                            "Request {} submitted. Confirm delivery on the receiving device.",
                            id.0
                        ));
                        if let Some(device) = known_devices.borrow().get(&selection.device).cloned()
                        {
                            upsert_transfer(
                                &transfers,
                                backend::TransferSnapshot {
                                    id: id.clone(),
                                    backend: device.backend.clone(),
                                    device,
                                    direction: backend::TransferDirection::Outgoing,
                                    state: backend::TransferState::Queued,
                                    bytes_transferred: 0,
                                    total_bytes: None,
                                },
                            );
                            render_recent_transfers(
                                &recent_group,
                                &recent_rows,
                                &transfers.borrow(),
                                &retry_requests,
                                &retry_callback,
                                &cancel_callback,
                            );
                            render_transfer_activity(
                                &activity_group,
                                &activity_rows,
                                &transfers.borrow(),
                                &cancel_callback,
                            );
                        }
                    }
                    Err(error) => {
                        let message = error.user_message().to_string();
                        let retryable = error.retryable;
                        result.set_subtitle(&message);
                        let device = known_devices
                            .borrow()
                            .get(&selection.device)
                            .cloned()
                            .unwrap_or_else(|| backend::Device {
                                id: selection.device.clone(),
                                backend: selection.backend.clone(),
                                name: "Selected device".into(),
                                device_type: backend::DeviceType::Unknown,
                                pairing_state: backend::PairingState::Unpaired,
                                paired: false,
                                reachable: false,
                            });
                        let id = backend::TransferId(format!(
                            "{}-submission-error-{}",
                            selection.backend.0,
                            NEXT_SUBMISSION_FAILURE_ID.fetch_add(1, Ordering::Relaxed)
                        ));
                        if retryable {
                            retry_requests
                                .borrow_mut()
                                .insert(id.clone(), (selection_for_retry, files_for_retry));
                        }
                        upsert_transfer(
                            &transfers,
                            backend::TransferSnapshot {
                                id,
                                backend: device.backend.clone(),
                                device,
                                direction: backend::TransferDirection::Outgoing,
                                state: backend::TransferState::Failed {
                                    reason: message,
                                    retryable,
                                },
                                bytes_transferred: 0,
                                total_bytes: None,
                            },
                        );
                        render_recent_transfers(
                            &recent_group,
                            &recent_rows,
                            &transfers.borrow(),
                            &retry_requests,
                            &retry_callback,
                            &cancel_callback,
                        );
                        render_transfer_activity(
                            &activity_group,
                            &activity_rows,
                            &transfers.borrow(),
                            &cancel_callback,
                        );
                    }
                }
                spinner.set_visible(false);
                spinner.stop();
                button.set_sensitive(send_is_ready(
                    &device_check,
                    &files_check,
                    device_available_check.get(),
                ));
            });
        })
    };

    *retry_callback.borrow_mut() = Some(Box::new({
        let requests = retry_requests.clone();
        let selected = selected_device.clone();
        let selected_available = selected_device_available.clone();
        let files = selected_files.clone();
        let file_group = file_group.clone();
        let file_rows = file_rows.clone();
        let remove_callback = remove_file_callback.clone();
        let destinations = send_device_group.clone();
        let selection_status = selection_status.clone();
        let devices = known_devices.clone();
        let do_send = Rc::downgrade(&do_send);
        move |transfer_id| {
            let request = requests.borrow().get(&transfer_id).cloned();
            let Some((selection, selected_paths)) = request else {
                return;
            };
            *selected.borrow_mut() = Some(selection.clone());
            let available = devices
                .borrow()
                .get(&selection.device)
                .is_some_and(|device| device.reachable);
            selected_available.set(available);
            *files.borrow_mut() = selected_paths.clone();
            render_selected_files(&file_group, &file_rows, &selected_paths, &remove_callback);
            destinations.set_sensitive(true);
            if let Some(device) = devices.borrow().get(&selection.device) {
                let destination_text = format!("Selected destination: {}", device.name);
                selection_status.set_subtitle(if device.reachable {
                    &destination_text
                } else {
                    "The previous destination is currently offline."
                });
            } else {
                selection_status.set_subtitle("The previous destination is currently offline.");
            }
            if let Some(do_send) = do_send.upgrade() {
                do_send(selection, Some(transfer_id));
            }
        }
    }));

    *cancel_callback.borrow_mut() = Some(Box::new({
        let backends = backends.clone();
        let backend_locks = backend_locks.clone();
        let backend_ids = backend_ids.clone();
        let status = incoming_status.clone();
        move |backend_id, transfer_id| {
            let index = backend_ids.iter().position(|id| id == &backend_id);
            let Some(index) = index else {
                status.set_subtitle("The backend for this transfer is not available.");
                return;
            };
            status.set_subtitle("Cancelling transfer…");
            let backends = backends.clone();
            let backend_locks = backend_locks.clone();
            let status = status.clone();
            glib::MainContext::default().spawn_local(async move {
                let _guard = backend_locks[index].lock().await;
                let adapter = backends.borrow_mut()[index].take();
                let Some(mut adapter) = adapter else {
                    status.set_subtitle("The backend for this transfer is not available.");
                    return;
                };
                let result = adapter.cancel_transfer(&transfer_id).await;
                backends.borrow_mut()[index] = Some(adapter);
                match result {
                    Ok(()) => status.set_subtitle("Cancellation submitted."),
                    Err(error) => status.set_subtitle(error.user_message()),
                }
            });
        }
    }));

    *send_callback.borrow_mut() = Some(Box::new({
        let selected = selected_device.clone();
        let status = selection_status.clone();
        let devices = known_devices.clone();
        move |selection| {
            *selected.borrow_mut() = Some(selection.clone());
            if let Some(device) = devices.borrow().get(&selection.device) {
                status.set_subtitle(&format!("Selected destination: {}", device.name));
            } else {
                status.set_subtitle("Selected destination is no longer available.");
            }
        }
    }));

    let device_for_button = selected_device.clone();
    let do_send_for_button = do_send.clone();
    send_button.connect_clicked(move |_| {
        let Some(selection) = device_for_button.borrow().clone() else {
            return;
        };
        do_send_for_button(selection, None);
    });

    *decision_callback.borrow_mut() = Some(Box::new({
        let backends = backends.clone();
        let backend_locks = backend_locks.clone();
        let status = incoming_status.clone();
        let queued: Rc<RefCell<BackendOperationQueue<(backend::TransferId, backend::IncomingDecision)>>> =
            Rc::new(RefCell::new(BackendOperationQueue::default()));
        let reservations: Rc<RefCell<HashMap<backend::BackendId, HashSet<backend::TransferId>>>> =
            Rc::new(RefCell::new(HashMap::new()));
        move |backend_id, transfer_id, decision| {
            let index = backend_ids.iter().position(|id| id == &backend_id);
            let Some(index) = index else {
                status.set_subtitle("The backend for this request is not available.");
                return;
            };

            // Reserve at enqueue time, not when the operation starts. This
            // prevents a second click from queuing a contradictory decision.
            if !reservations
                .borrow_mut()
                .entry(backend_id.clone())
                .or_default()
                .insert(transfer_id.clone())
            {
                status.set_subtitle("That request decision is already being submitted.");
                return;
            }

            let start_worker = queued.borrow_mut().enqueue(
                backend_id.clone(),
                (transfer_id.clone(), decision),
            );
            if !start_worker {
                status.set_subtitle("Decision queued…");
                return;
            }

            status.set_subtitle("Submitting your decision…");
            let backends = backends.clone();
            let backend_locks = backend_locks.clone();
            let status = status.clone();
            let queued = queued.clone();
            let reservations = reservations.clone();
            glib::MainContext::default().spawn_local(async move {
                let _guard = backend_locks[index].lock().await;
                let adapter = backends.borrow_mut()[index].take();
                let Some(mut adapter) = adapter else {
                    while let Some((pending_id, _)) = queued.borrow_mut().pop(&backend_id) {
                        if let Some(ids) = reservations.borrow_mut().get_mut(&backend_id) {
                            ids.remove(&pending_id);
                        }
                    }
                    queued.borrow_mut().finish_if_empty(&backend_id);
                    reservations.borrow_mut().remove(&backend_id);
                    status.set_subtitle("The backend for this request is not available.");
                    return;
                };
                loop {
                    let next = queued.borrow_mut().pop(&backend_id);
                    let Some((transfer_id, decision)) = next else {
                        queued.borrow_mut().finish_if_empty(&backend_id);
                        backends.borrow_mut()[index] = Some(adapter);
                        break;
                    };

                    let result = adapter.decide_incoming(&transfer_id, decision).await;
                    let remove_backend_reservation = {
                        let mut all = reservations.borrow_mut();
                        if let Some(ids) = all.get_mut(&backend_id) {
                            ids.remove(&transfer_id);
                            ids.is_empty()
                        } else {
                            false
                        }
                    };
                    if remove_backend_reservation {
                        reservations.borrow_mut().remove(&backend_id);
                    }
                    match result {
                        Ok(()) => status.set_subtitle("Decision submitted."),
                        Err(error) => status.set_subtitle(&error.user_message()),
                    }
                }
            });
        }
    }));

    start_backends(backends.clone(), backend_locks.clone(), event_sender, refresh_button.clone());
    window.present();
}

pub fn run() {
    let app = adw::Application::builder()
        .application_id("io.github.SakibShahariar.Viloja")
        .build();

    app.connect_activate(build_ui);
    app.run();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backend_device(name: &str) -> backend::Device {
        backend::Device {
            id: backend::DeviceId(format!("device-{name}")),
            backend: backend::BackendId("valent".into()),
            name: name.into(),
            device_type: backend::DeviceType::Unknown,
            pairing_state: backend::PairingState::Paired,
            paired: true,
            reachable: true,
        }
    }

    fn selection() -> DeviceSelection {
        DeviceSelection {
            backend: backend::BackendId("valent".into()),
            device: backend::DeviceId("device-Phone".into()),
        }
    }

    #[test]
    fn duplicate_incoming_events_refresh_metadata_without_reordering_the_queue() {
        let device = backend_device("Phone");
        let make_request = |id: &str, file: &str| backend::IncomingTransfer {
            id: backend::TransferId(id.into()),
            device: device.clone(),
            file_names: vec![file.into()],
            total_bytes: Some(10),
        };
        let mut queue = Vec::new();
        assert!(upsert_incoming_request(&mut queue, make_request("first", "a.jpg")));
        assert!(upsert_incoming_request(&mut queue, make_request("second", "b.jpg")));
        assert!(!upsert_incoming_request(&mut queue, make_request("first", "updated.jpg")));
        assert_eq!(
            queue.iter().map(|request| request.id.0.as_str()).collect::<Vec<_>>(),
            vec!["first", "second"]
        );
        assert_eq!(queue[0].file_names, vec!["updated.jpg"]);
    }

    #[test]
    fn selected_device_name_tracks_refreshes_and_selection_is_pruned_when_missing() {
        let selected = Rc::new(RefCell::new(Some(selection())));

        assert_eq!(
            prune_selected_device(&selected, &[backend_device("Phone")]).as_deref(),
            Some("Phone")
        );
        assert_eq!(
            selected.borrow().as_ref().map(|s| s.device.0.as_str()),
            Some("device-Phone")
        );

        let renamed = backend::Device {
            id: backend::DeviceId("device-Phone".into()),
            name: "Renamed phone".into(),
            ..backend_device("Phone")
        };
        assert_eq!(
            prune_selected_device(&selected, &[renamed]).as_deref(),
            Some("Renamed phone")
        );
        assert_eq!(
            selected.borrow().as_ref().map(|s| s.device.0.as_str()),
            Some("device-Phone")
        );

        assert_eq!(
            prune_selected_device(&selected, &[backend_device("Laptop")]),
            None
        );
        assert!(selected.borrow().is_none());
    }

    #[test]
    fn selected_device_is_cleared_when_discovery_becomes_unavailable() {
        let selected = Rc::new(RefCell::new(Some(selection())));
        assert!(clear_selected_device(&selected));
        assert!(selected.borrow().is_none());
        assert!(!clear_selected_device(&selected));
    }

    #[test]
    fn transfer_state_labels_cover_all_states() {
        assert_eq!(
            transfer_state_label(&backend::TransferState::InProgress),
            "Transferring"
        );
        assert_eq!(
            transfer_state_label(&backend::TransferState::Completed),
            "Completed"
        );
        assert_eq!(
            transfer_state_label(&backend::TransferState::Failed {
                reason: "x".into(),
                retryable: false,
            }),
            "Failed"
        );
    }

    #[test]
    fn transfer_state_descriptions_show_safe_actionable_failures() {
        assert_eq!(
            transfer_state_description(&backend::TransferState::Failed {
                reason: "Peer disconnected".into(),
                retryable: true,
            }),
            "Failed · Peer disconnected"
        );
        assert_eq!(
            transfer_state_description(&backend::TransferState::Failed {
                reason: "/home/user/private.txt".into(),
                retryable: true,
            }),
            "Failed · Check the device and try again"
        );
        assert_eq!(
            transfer_state_description(&backend::TransferState::Completed),
            "Completed"
        );
    }

    #[test]
    fn retry_is_offered_only_for_retryable_transfer_failures() {
        assert!(transfer_is_retryable(&backend::TransferState::Failed {
            reason: "Peer disconnected".into(),
            retryable: true,
        }));
        assert!(!transfer_is_retryable(&backend::TransferState::Failed {
            reason: "Backend stopped".into(),
            retryable: false,
        }));
        assert!(!transfer_is_retryable(&backend::TransferState::Completed));
    }

    #[test]
    fn completed_quick_share_transfers_do_not_imply_digest_verification() {
        assert_eq!(
            transfer_description(
                &backend::BackendId("quickshare".into()),
                &backend::TransferDirection::Incoming,
                &backend::TransferState::Completed,
            ),
            "Completed · digest not verified"
        );
        assert_eq!(
            transfer_description(
                &backend::BackendId("quickshare".into()),
                &backend::TransferDirection::Outgoing,
                &backend::TransferState::Completed,
            ),
            "Completed · receiver integrity not verified"
        );
        assert_eq!(
            transfer_description(
                &backend::BackendId("valent".into()),
                &backend::TransferDirection::Outgoing,
                &backend::TransferState::Completed,
            ),
            "Completed"
        );
    }

    #[test]
    fn tail_lines_keeps_only_the_newest_entries() {
        assert_eq!(tail_lines("", 2), "No diagnostic entries.");
        assert_eq!(tail_lines("a\nb\nc", 2), "b\nc");
        assert_eq!(tail_lines("a\nb", 5), "a\nb");
    }

    #[test]
    fn device_type_label_covers_every_device_type() {
        assert_eq!(device_type_label(backend::DeviceType::Phone), "Phone");
        assert_eq!(device_type_label(backend::DeviceType::Tablet), "Tablet");
        assert_eq!(device_type_label(backend::DeviceType::Computer), "Computer");
        assert_eq!(device_type_label(backend::DeviceType::Unknown), "Device");
    }

    #[test]
    fn send_requires_both_a_device_and_files_in_either_order() {
        let device = Rc::new(RefCell::new(None));
        let files = Rc::new(RefCell::new(Vec::new()));

        assert!(!send_is_ready(&device, &files, false));
        *device.borrow_mut() = Some(DeviceSelection {
            backend: backend::BackendId("valent".into()),
            device: backend::DeviceId("device-1".into()),
        });
        assert!(!send_is_ready(&device, &files, true));
        files.borrow_mut().push(PathBuf::from("/tmp/example.txt"));
        assert!(send_is_ready(&device, &files, true));

        *device.borrow_mut() = None;
        assert!(!send_is_ready(&device, &files, true));
    }

    #[test]
    fn transfer_progress_summary_uses_known_totals_and_handles_unknown_totals() {
        let transfer = backend::TransferSnapshot {
            id: backend::TransferId("transfer-1".into()),
            backend: backend::BackendId("quickshare".into()),
            device: backend_device("Phone"),
            direction: backend::TransferDirection::Outgoing,
            state: backend::TransferState::InProgress,
            bytes_transferred: 1024,
            total_bytes: Some(2048),
        };
        assert_eq!(
            transfer_progress_summary(&transfer).as_deref(),
            Some("50% · 1.0 KiB of 2.0 KiB")
        );

        let unknown_total = backend::TransferSnapshot {
            total_bytes: None,
            ..transfer.clone()
        };
        assert_eq!(
            transfer_progress_summary(&unknown_total).as_deref(),
            Some("1.0 KiB transferred")
        );

        let no_progress = backend::TransferSnapshot {
            bytes_transferred: 0,
            total_bytes: None,
            ..transfer
        };
        assert_eq!(transfer_progress_summary(&no_progress), None);
    }

    #[test]
    fn nearby_sort_places_reachable_devices_before_offline_devices() {
        let mut offline = backend_device("Alpha offline");
        offline.reachable = false;
        let mut devices = HashMap::new();
        devices.insert(backend_device("Zulu").id.clone(), backend_device("Zulu"));
        devices.insert(offline.id.clone(), offline);
        devices.insert(backend_device("Beta").id.clone(), backend_device("Beta"));

        let names: Vec<_> = sorted_nearby_devices(&devices)
            .into_iter()
            .map(|device| device.name)
            .collect();

        assert_eq!(names, ["Beta", "Zulu", "Alpha offline"]);
    }

    #[test]
    fn selected_file_summary_reports_count_and_total_size() {
        let path = std::env::temp_dir().join(format!(
            "viloja-selected-file-summary-{}-{}.txt",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system time is after the Unix epoch")
                .as_nanos()
        ));
        std::fs::write(&path, b"hello").expect("temporary fixture is writable");

        assert_eq!(
            selected_files_summary(std::slice::from_ref(&path)),
            "1 file · 5 B"
        );
        assert_eq!(selected_files_summary(&[]), "No files selected yet");

        std::fs::remove_file(path).expect("temporary fixture can be removed");
    }

    #[test]
    fn backend_limitations_do_not_overstate_unverified_features() {
        assert!(VALENT_LIMITATIONS.contains("not verified"));
        assert!(VALENT_LIMITATIONS.contains("not implemented"));
        assert!(VALENT_LIMITATIONS.contains("no support is claimed"));
    }

    #[test]
    fn capability_report_comes_from_the_shared_backend_snapshot() {
        // A neutral fixture: this test verifies UI formatting from the shared
        // snapshot type, not any protocol adapter's internal snapshot helper.
        let snapshot = backend::BackendSnapshot {
            id: backend::BackendId("experimental-backend".into()),
            display_name: "Experimental backend".into(),
            state: backend::BackendState::Stopped,
            capabilities: backend::BackendCapabilities {
                discovery: true,
                ..Default::default()
            },
        };
        let report = backend_capabilities_text(&snapshot);

        assert!(report.contains("Availability: stopped"));
        assert!(report.contains("Discovery: experimental"));
        assert!(report.contains("Pairing: unavailable in Viloja"));
        assert!(report.contains("Send files: unavailable"));
        assert!(report.contains("Receive files: unavailable"));
        assert!(report.contains("Transfer cancellation: unavailable"));
        assert!(report.contains("Router-free transfer: unknown"));
    }

    #[test]
    fn backend_capability_summary_is_compact_and_uses_reported_values() {
        let snapshot = backend::BackendSnapshot {
            id: backend::BackendId("experimental-backend".into()),
            display_name: "Experimental backend".into(),
            state: backend::BackendState::Running,
            capabilities: backend::BackendCapabilities {
                discovery: true,
                send_files: true,
                ..Default::default()
            },
        };

        assert_eq!(
            backend_capability_summary(&snapshot),
            "available · 2 capabilities reported"
        );
    }

    #[test]
    fn connection_labels_preserve_each_shared_pairing_state() {
        let mut device = backend_device("Phone");

        device.pairing_state = backend::PairingState::Unpaired;
        device.paired = false;
        assert_eq!(connection_label(&device), "Not connected");

        device.pairing_state = backend::PairingState::IncomingRequest;
        assert_eq!(connection_label(&device), "Incoming pairing request");

        device.pairing_state = backend::PairingState::OutgoingRequest;
        assert_eq!(connection_label(&device), "Outgoing pairing request");

        device.pairing_state = backend::PairingState::Paired;
        device.reachable = true;
        assert_eq!(connection_label(&device), "Connected");

        device.reachable = false;
        assert_eq!(connection_label(&device), "Paired · offline");
    }
}
