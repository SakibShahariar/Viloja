mod components;

use crate::{backend, backends, diagnostics};
use adw::prelude::*;
use self::components::*;
use diagnostics::{DiagnosticEvent, DiagnosticLevel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

static NEXT_SUBMISSION_FAILURE_ID: AtomicU64 = AtomicU64::new(1);

fn build_ui(app: &adw::Application) {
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
    let mut initial_registry = backend::BackendRegistry::default();
    for adapter in &available_backends {
        initial_registry.register(adapter.snapshot());
    }
    let backend_registry = Rc::new(RefCell::new(initial_registry));
    let backends: BackendSlots = Rc::new(RefCell::new(
        available_backends.into_iter().map(Some).collect(),
    ));
    let (event_sender, event_receiver) = mpsc::channel::<backend::BackendEvent>();
    let known_devices: Rc<RefCell<HashMap<backend::DeviceId, backend::Device>>> =
        Rc::new(RefCell::new(HashMap::new()));

    let header = adw::HeaderBar::new();
    let share_action = gtk::Button::from_icon_name("document-send-symbolic");
    share_action.set_tooltip_text(Some("Share files"));
    header.pack_start(&share_action);
    let stack = adw::ViewStack::new();
    stack.set_vexpand(true);
    stack.set_hexpand(true);

    // Libadwaita owns page selection and adapts the switcher to the available
    // width. The bottom switcher is revealed on narrow windows by a breakpoint.

    // Shared selection and transfer state
    let selected_device: SelectedDevice = Rc::new(RefCell::new(None));
    let selected_files: Rc<RefCell<Vec<PathBuf>>> = Rc::new(RefCell::new(Vec::new()));
    let recent_transfers: Rc<RefCell<Vec<backend::TransferSnapshot>>> =
        Rc::new(RefCell::new(Vec::new()));
    let retry_requests: RetryRequests = Rc::new(RefCell::new(HashMap::new()));
    let retry_callback: RetryCallback = Rc::new(RefCell::new(None));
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
    let send_state_button = send_button.clone();
    selection_status.connect_subtitle_notify(move |_| {
        send_state_button.set_sensitive(send_is_ready(&send_state_device, &send_state_files));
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

    // Nearby - a scanner, not a settings page
    let nearby = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .build();
    let nearby_clamp = adw::Clamp::builder()
        .maximum_size(980)
        .margin_start(24)
        .margin_end(24)
        .margin_top(24)
        .margin_bottom(32)
        .build();
    let nearby_content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(20)
        .build();
    let discovery_active = !backends.borrow().is_empty();
    let discovery_status = gtk::Label::builder()
        .label(if discovery_active {
            "Scanning for nearby devices…"
        } else {
            "No sharing backends available."
        })
        .css_classes(["dim-label"])
        .xalign(0.0)
        .hexpand(true)
        .build();
    let discovery_spinner = gtk::Spinner::builder()
        .width_request(18)
        .height_request(18)
        .visible(discovery_active)
        .build();
    if discovery_active {
        discovery_spinner.start();
    }
    let discovery_status_row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(10)
        .valign(gtk::Align::Center)
        .css_classes(["viloja-discovery-status"])
        .build();
    discovery_status_row.append(&discovery_spinner);
    discovery_status_row.append(&discovery_status);
    let refresh_button = gtk::Button::builder()
        .label("Scan again")
        .css_classes(["suggested-action"])
        .sensitive(false)
        .valign(gtk::Align::Center)
        .build();
    let discovery_header = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(12)
        .build();
    discovery_header.append(&page_heading(
        "Share with nearby devices",
        "Select a device to prepare a transfer. Nothing is sent until you confirm.",
    ));
    let discovery_header_spacer = gtk::Box::builder().hexpand(true).build();
    discovery_header.append(&discovery_header_spacer);
    discovery_header.append(&refresh_button);
    nearby_content.append(&discovery_header);
    nearby_content.append(&discovery_status_row);
    nearby_content.append(
        &gtk::Label::builder()
            .label("Available devices")
            .css_classes(["title-3"])
            .xalign(0.0)
            .build(),
    );
    let nearby_empty_state = adw::StatusPage::builder()
        .icon_name("network-workgroup-symbolic")
        .title("No devices found yet")
        .description("Keep the receiving device awake and visible. It will appear here when an available sharing backend discovers it.")
        .visible(false)
        .vexpand(true)
        .build();
    nearby_content.append(&nearby_empty_state);
    nearby_content.append(&nearby_device_flow);
    nearby_clamp.set_child(Some(&nearby_content));
    nearby.set_child(Some(&nearby_clamp));
    render_nearby_devices(
        &nearby_device_flow,
        &nearby_device_rows,
        &nearby_empty_state,
        &known_devices.borrow(),
        &backend_registry.borrow(),
        &nearby_click,
    );

    let stack_for_nearby = stack.clone();
    let selected_for_nearby = selected_device.clone();
    let status_for_nearby = selection_status.clone();
    let devices_for_nearby = known_devices.clone();
    *nearby_click.borrow_mut() = Some(Box::new(move |choice| {
        *selected_for_nearby.borrow_mut() = Some(choice.clone());
        if let Some(device) = devices_for_nearby.borrow().get(&choice.device) {
            status_for_nearby.set_subtitle(&format!("Selected destination: {}", device.name));
        }
        stack_for_nearby.set_visible_child_name("share");
    }));

    let backends_for_refresh = backends.clone();
    let events_for_refresh = event_sender.clone();
    let button_for_refresh = refresh_button.clone();
    let devices_for_refresh = known_devices.clone();
    let selected_for_refresh = selected_device.clone();
    let status_for_refresh = discovery_status.clone();
    let spinner_for_refresh = discovery_spinner.clone();
    let nearby_flow_for_refresh = nearby_device_flow.clone();
    let nearby_rows_for_refresh = nearby_device_rows.clone();
    let nearby_empty_for_refresh = nearby_empty_state.clone();
    let registry_for_refresh = backend_registry.clone();
    let nearby_cb_for_refresh = nearby_click.clone();
    refresh_button.connect_clicked(move |_| {
        devices_for_refresh.borrow_mut().clear();
        clear_selected_device(&selected_for_refresh);
        render_nearby_devices(
            &nearby_flow_for_refresh,
            &nearby_rows_for_refresh,
            &nearby_empty_for_refresh,
            &devices_for_refresh.borrow(),
            &registry_for_refresh.borrow(),
            &nearby_cb_for_refresh,
        );
        status_for_refresh.set_label("Scanning for nearby devices…");
        spinner_for_refresh.set_visible(true);
        spinner_for_refresh.start();
        button_for_refresh.set_sensitive(false);
        start_backends(
            backends_for_refresh.clone(),
            events_for_refresh.clone(),
            button_for_refresh.clone(),
        );
    });

    let receiver = event_receiver;
    let devices_for_events = known_devices.clone();
    let selected_for_events = selected_device.clone();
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
    let recent_group_for_events = recent_group.clone();
    let recent_rows_for_events = recent_rows.clone();
    let activity_group_for_events = transfer_activity_group.clone();
    let activity_rows_for_events = transfer_activity_rows.clone();
    let incoming_group_for_events = incoming_group.clone();
    let incoming_rows_for_events = incoming_rows.clone();
    let incoming_for_events = incoming_requests.clone();
    let decision_for_events = decision_callback.clone();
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
                        clear_selected_device(&selected_for_events);
                        redraw_device_views(
                            &devices_for_events.borrow(),
                            &registry_for_events.borrow(),
                            &nearby_flow_for_events,
                            &nearby_rows_for_events,
                            &nearby_empty_for_events,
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
                    let devices = devices_for_events.borrow();
                    redraw_device_views(
                        &devices,
                        &registry_for_events.borrow(),
                        &nearby_flow_for_events,
                        &nearby_rows_for_events,
                        &nearby_empty_for_events,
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
                    redraw_device_views(
                        &devices_for_events.borrow(),
                        &registry_for_events.borrow(),
                        &nearby_flow_for_events,
                        &nearby_rows_for_events,
                        &nearby_empty_for_events,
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
                    requests.retain(|existing| existing.id != request.id);
                    requests.push(request);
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
                    );
                    render_transfer_activity(
                        &activity_group_for_events,
                        &activity_rows_for_events,
                        &transfers_for_events.borrow(),
                    );
                    redraw_device_views(
                        &devices_for_events.borrow(),
                        &registry_for_events.borrow(),
                        &nearby_flow_for_events,
                        &nearby_rows_for_events,
                        &nearby_empty_for_events,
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
    window.connect_close_request(move |_| {
        stop_backends(&backends_for_close);
        glib::Propagation::Proceed
    });

    stack.add_titled_with_icon(
        &nearby,
        Some("nearby"),
        "Nearby",
        "network-workgroup-symbolic",
    );

    // Send files - transfer workspace, not a settings form
    let send = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .build();
    let clamp = adw::Clamp::builder()
        .maximum_size(980)
        .margin_start(24)
        .margin_end(24)
        .margin_top(24)
        .margin_bottom(32)
        .build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(20)
        .build();

    content.append(&page_heading(
        "Share files",
        "Choose what to send and confirm the nearby destination.",
    ));
    let back_button = gtk::Button::with_label("Back to Nearby");
    back_button.set_halign(gtk::Align::Start);
    content.append(&back_button);
    content.append(
        &gtk::Label::builder()
            .label("Recipient")
            .css_classes(["heading"])
            .xalign(0.0)
            .build(),
    );
    content.append(&selection_status);
    content.append(&send_device_group);

    let choose_button = gtk::Button::builder()
        .css_classes(["suggested-action"])
        .halign(gtk::Align::Start)
        .build();
    let choose_content = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .build();
    choose_content.append(&gtk::Image::from_icon_name("document-open-symbolic"));
    choose_content.append(&gtk::Label::new(Some("Choose files…")));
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
            button.set_sensitive(send_is_ready(&device, &files));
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
    content.append(&recent_group);

    clamp.set_child(Some(&content));
    send.set_child(Some(&clamp));
    stack.add_named(&send, Some("share"));
    let stack_for_back = stack.clone();
    back_button.connect_clicked(move |_| {
        stack_for_back.set_visible_child_name("nearby");
    });
    let stack_for_share_action = stack.clone();
    share_action.connect_clicked(move |_| {
        stack_for_share_action.set_visible_child_name("share");
    });

    // Transfers
    let (transfers, transfers_content) = make_content_page(
        "Transfers",
        "Review incoming requests and follow the progress each backend can report.",
    );
    render_transfer_activity(
        &transfer_activity_group,
        &transfer_activity_rows,
        &recent_transfers.borrow(),
    );
    incoming_group.add(&incoming_status);
    render_incoming_requests(
        &incoming_group,
        &incoming_rows,
        &incoming_requests,
        &decision_callback,
    );
    transfers_content.append(&incoming_group);
    transfers_content.append(&transfer_activity_group);
    transfers_content.append(&make_card(
        "About transfer status",
        "Submission is not proof of delivery. Byte progress and completion appear only when the selected backend reports them.",
    ));
    stack.add_titled_with_icon(
        &transfers,
        Some("transfers"),
        "Transfers",
        "document-open-recent-symbolic",
    );

    // History remains a distinct destination, but does not pretend that the
    // current in-memory transfer list is a persistent archive.
    let history = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .hexpand(true)
        .vexpand(true)
        .build();
    let history_status = adw::StatusPage::builder()
        .icon_name("folder-open-symbolic")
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
    stack.add_titled_with_icon(
        &history,
        Some("history"),
        "History",
        "view-history-symbolic",
    );

    // Settings are ordered by everyday importance. Technical details stay
    // collapsed until the user explicitly opens troubleshooting.
    let settings = make_page(
        "Settings",
        "Manage received files, inspect sharing service support, and troubleshoot issues.",
    );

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
        dialog.connect_response(move |dialog, response| {
            if response == gtk::ResponseType::Accept {
                if let Some(path) = dialog.file().and_then(|file| file.path()) {
                    match backends::set_download_directory(path.clone()) {
                        Ok(()) => {
                            folder_row.set_subtitle(&path.to_string_lossy());
                            stop_backends(&backends);
                            start_backends(backends.clone(), events.clone(), button.clone());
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
    settings.add(&settings_backend_cards);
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
    let diagnostic_display = gtk::prelude::WidgetExt::display(&window);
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
    stack.add_titled_with_icon(
        &settings,
        Some("settings"),
        "Settings",
        "emblem-system-symbolic",
    );
    stack.set_visible_child_name("nearby");

    let switcher = adw::ViewSwitcher::new();
    switcher.set_stack(Some(&stack));
    switcher.set_policy(adw::ViewSwitcherPolicy::Wide);
    header.set_title_widget(Some(&switcher));

    let switcher_bar = adw::ViewSwitcherBar::new();
    switcher_bar.set_stack(Some(&stack));

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&stack));
    toolbar.add_bottom_bar(&switcher_bar);
    window.set_content(Some(&toolbar));

    // Below this width the header switcher is replaced by a full-width bottom
    // switcher, keeping all four destinations reachable without a sidebar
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
    compact_content.add_setter(
        &discovery_header_spacer,
        "visible",
        Some(&false.to_value()),
    );
    compact_content.add_setter(
        &refresh_button,
        "halign",
        Some(&gtk::Align::End.to_value()),
    );
    compact_content.add_setter(&nearby_clamp, "margin-start", Some(&16i32.to_value()));
    compact_content.add_setter(&nearby_clamp, "margin-end", Some(&16i32.to_value()));
    compact_content.add_setter(&clamp, "margin-start", Some(&16i32.to_value()));
    compact_content.add_setter(&clamp, "margin-end", Some(&16i32.to_value()));
    compact_content.add_setter(&nearby_content, "spacing", Some(&16i32.to_value()));
    compact_content.add_setter(&content, "spacing", Some(&16i32.to_value()));
    window.add_breakpoint(compact_content);

    let chooser_window = window.clone();
    let status_label = send_selection_status.clone();
    let files_for_chooser = selected_files.clone();
    let device_for_chooser = selected_device.clone();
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
    choose_button.connect_clicked(move |_| {
        let chooser = gtk::FileChooserNative::new(
            Some("Choose files to send"),
            Some(&chooser_window),
            gtk::FileChooserAction::Open,
            Some("Select"),
            Some("Cancel"),
        );
        chooser.set_select_multiple(true);

        let status = status_label.clone();
        let files = files_for_chooser.clone();
        let device = device_for_chooser.clone();
        let button = button_for_chooser.clone();
        let result = result_for_chooser.clone();
        let group = file_group_for_chooser.clone();
        let rows = file_rows_for_chooser.clone();
        let remove_callback = remove_callback_for_chooser.clone();
        let send_devices = send_devices_for_chooser.clone();
        let send_rows = send_rows_for_chooser.clone();
        let send_cb = send_cb_for_chooser.clone();
        let devices = devices_for_chooser.clone();
        let registry = registry_for_chooser.clone();
        let transfers = transfers_for_chooser.clone();
        chooser.connect_response(move |dialog, response| {
            if response == gtk::ResponseType::Accept {
                let model = dialog.files();
                let selected: Vec<PathBuf> = (0..model.n_items())
                    .filter_map(|index| model.item(index))
                    .filter_map(|item| item.downcast::<gio::File>().ok())
                    .filter_map(|file| file.path())
                    .collect();
                let count = selected.len();
                *files.borrow_mut() = selected.clone();
                render_selected_files(&group, &rows, &selected, &remove_callback);
                send_devices.set_sensitive(count > 0);
                render_send_devices(
                    &send_devices,
                    &send_rows,
                    &devices.borrow(),
                    &registry.borrow(),
                    &files,
                    &transfers.borrow(),
                    &send_cb,
                );
                button.set_sensitive(send_is_ready(&device, &files));
                result.set_subtitle("No transfer requested.");
                status.set_label(&if count == 0 {
                    "No usable local files were selected.".to_string()
                } else {
                    selected_files_summary(&selected)
                });
            }
            dialog.destroy();
        });
        chooser.show();
    });

    let do_send = {
        let backends = backends.clone();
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
        let known_devices = known_devices.clone();
        Rc::new(move |selection: DeviceSelection| {
            let files_for_request = files.borrow().clone();
            let files_for_retry = files_for_request.clone();
            if files_for_request.is_empty() {
                result.set_subtitle("Select at least one file first.");
                return;
            }
            let backend_id = selection.backend.clone();
            let index = backends.borrow().iter().position(|slot| {
                slot.as_ref()
                    .is_some_and(|adapter| adapter.id() == backend_id)
            });
            let Some(index) = index else {
                result.set_subtitle("The backend for this device is not available.");
                return;
            };

            button.set_sensitive(false);
            spinner.set_visible(true);
            spinner.start();
            result.set_subtitle("Submitting the request…");
            let backends = backends.clone();
            let button = button.clone();
            let result = result.clone();
            let spinner = spinner.clone();
            let device_check = selected_device.clone();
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
            glib::MainContext::default().spawn_local(async move {
                let adapter = backends.borrow_mut()[index].take();
                let Some(mut adapter) = adapter else {
                    spinner.set_visible(false);
                    spinner.stop();
                    result.set_subtitle("The backend for this device is not available.");
                    button.set_sensitive(send_is_ready(&device_check, &files_check));
                    return;
                };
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
                            );
                            render_transfer_activity(
                                &activity_group,
                                &activity_rows,
                                &transfers.borrow(),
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
                        );
                        render_transfer_activity(
                            &activity_group,
                            &activity_rows,
                            &transfers.borrow(),
                        );
                    }
                }
                spinner.set_visible(false);
                spinner.stop();
                button.set_sensitive(send_is_ready(&device_check, &files_check));
            });
        })
    };

    *retry_callback.borrow_mut() = Some(Box::new({
        let requests = retry_requests.clone();
        let selected = selected_device.clone();
        let files = selected_files.clone();
        let file_group = file_group.clone();
        let file_rows = file_rows.clone();
        let remove_callback = remove_file_callback.clone();
        let destinations = send_device_group.clone();
        let selection_status = selection_status.clone();
        let devices = known_devices.clone();
        let do_send = Rc::downgrade(&do_send);
        move |transfer_id| {
            let request = requests.borrow_mut().remove(&transfer_id);
            let Some((selection, selected_paths)) = request else {
                return;
            };
            *selected.borrow_mut() = Some(selection.clone());
            *files.borrow_mut() = selected_paths.clone();
            render_selected_files(&file_group, &file_rows, &selected_paths, &remove_callback);
            destinations.set_sensitive(true);
            if let Some(device) = devices.borrow().get(&selection.device) {
                selection_status.set_subtitle(&format!("Selected destination: {}", device.name));
            } else {
                selection_status.set_subtitle("The previous destination is currently offline.");
            }
            if let Some(do_send) = do_send.upgrade() {
                do_send(selection);
            }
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
    send_button.connect_clicked(move |_| {
        let Some(selection) = device_for_button.borrow().clone() else {
            return;
        };
        do_send(selection);
    });

    *decision_callback.borrow_mut() = Some(Box::new({
        let backends = backends.clone();
        let status = incoming_status.clone();
        move |backend_id, transfer_id, decision| {
            let index = backends.borrow().iter().position(|slot| {
                slot.as_ref()
                    .is_some_and(|adapter| adapter.id() == backend_id)
            });
            let Some(index) = index else {
                status.set_subtitle("The backend for this request is not available.");
                return;
            };
            let adapter = backends.borrow_mut()[index].take();
            let Some(mut adapter) = adapter else {
                status.set_subtitle("The backend for this request is not available.");
                return;
            };
            status.set_subtitle("Submitting your decision…");
            let backends = backends.clone();
            let status = status.clone();
            glib::MainContext::default().spawn_local(async move {
                let result = adapter.decide_incoming(&transfer_id, decision).await;
                backends.borrow_mut()[index] = Some(adapter);
                match result {
                    Ok(()) => status.set_subtitle("Decision submitted."),
                    Err(error) => status.set_subtitle(error.user_message()),
                }
            });
        }
    }));

    start_backends(backends.clone(), event_sender, refresh_button.clone());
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

        assert!(!send_is_ready(&device, &files));
        *device.borrow_mut() = Some(DeviceSelection {
            backend: backend::BackendId("valent".into()),
            device: backend::DeviceId("device-1".into()),
        });
        assert!(!send_is_ready(&device, &files));
        files.borrow_mut().push(PathBuf::from("/tmp/example.txt"));
        assert!(send_is_ready(&device, &files));

        *device.borrow_mut() = None;
        assert!(!send_is_ready(&device, &files));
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
        assert_eq!(
            selected_files_summary(&[]),
            "No files selected yet"
        );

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
