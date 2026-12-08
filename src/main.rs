mod backend;
mod backends;
mod diagnostics;

use adw::prelude::*;
use diagnostics::{DiagnosticEvent, DiagnosticLevel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

static NEXT_SUBMISSION_FAILURE_ID: AtomicU64 = AtomicU64::new(1);

/// A device selection is scoped to the backend that discovered it, so a send
/// request can be routed to the correct adapter.
#[derive(Clone)]
struct DeviceSelection {
    backend: backend::BackendId,
    device: backend::DeviceId,
}

/// Slots for every registered adapter.
///
/// Lifecycle operations take an adapter out of its slot before awaiting, so a
/// `RefCell` borrow is never held across an `.await` point and a refresh cannot
/// panic while a previous discovery is still pending.
type BackendSlots = Rc<RefCell<Vec<Option<Box<dyn backend::SharingBackend>>>>>;
type SelectedDevice = Rc<RefCell<Option<DeviceSelection>>>;
type RetryRequests = Rc<RefCell<HashMap<backend::TransferId, (DeviceSelection, Vec<PathBuf>)>>>;
type RetryCallback = Rc<RefCell<Option<Box<dyn Fn(backend::TransferId)>>>>;

fn prune_selected_device(selected: &SelectedDevice, devices: &[backend::Device]) -> Option<String> {
    let mut selected = selected.borrow_mut();
    let selected_name = selected.as_ref().and_then(|selection| {
        devices
            .iter()
            .find(|device| device.id == selection.device)
            .map(|device| device.name.clone())
    });

    if selected_name.is_none() {
        *selected = None;
    }

    selected_name
}

fn clear_selected_device(selected: &SelectedDevice) -> bool {
    selected.borrow_mut().take().is_some()
}

/// The Send action requires both a destination and at least one selected file.
/// Check this whenever either input changes; relying on only one change signal
/// leaves the button disabled in the common "device first, files second" flow.
fn send_is_ready(selected: &SelectedDevice, files: &Rc<RefCell<Vec<PathBuf>>>) -> bool {
    selected.borrow().is_some() && !files.borrow().is_empty()
}

fn make_action_row(title: &str) -> adw::ActionRow {
    adw::ActionRow::builder()
        .title(title)
        .activatable(true)
        .build()
}

/// Rows added to a `PreferencesGroup` through `add`, tracked so the group can be
/// cleared without touching its internal header/list widgets.
type GroupRows = Rc<RefCell<Vec<adw::PreferencesRow>>>;
type FlowRows = Rc<RefCell<Vec<gtk::Widget>>>;

fn install_transfer_styles(window: &adw::ApplicationWindow) {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(
        ".transfer-drop { min-height: 176px; border-radius: 18px; border: 1px dashed alpha(currentColor, 0.30); background-color: alpha(@accent_bg_color, 0.12); } \
         .transfer-drop:hover { background-color: alpha(@accent_bg_color, 0.22); border-color: @accent_color; } \
         .transfer-card { border-radius: 14px; padding: 16px; background-color: alpha(currentColor, 0.055); } \
         .device-card { min-width: 230px; min-height: 92px; padding: 14px; border-radius: 14px; text-align: left; } \
         .device-card:hover { background-color: alpha(@accent_bg_color, 0.18); } \
         .device-icon { color: @accent_color; } \
         .device-name { font-weight: 700; font-size: 14px; } \
         .device-meta { opacity: 0.72; font-size: 12px; } \
         .transfer-title { font-weight: 750; font-size: 26px; letter-spacing: -0.5px; } \
         .section-title { font-weight: 700; font-size: 16px; } \
         .page-description, .transfer-hint { opacity: 0.72; } \
         .app-navigation { min-width: 184px; padding: 12px 10px; background: alpha(currentColor, 0.025); border-right: 1px solid alpha(currentColor, 0.10); } \
         .app-navigation button { min-height: 42px; padding: 0 12px; border-radius: 10px; text-align: left; } \
         .app-navigation button:checked { background: alpha(@accent_bg_color, 0.28); color: @accent_fg_color; font-weight: 650; } \
         .page-eyebrow { color: @accent_color; font-size: 11px; font-weight: 750; letter-spacing: 1px; }",
    );
    gtk::style_context_add_provider_for_display(
        &gtk::prelude::WidgetExt::display(window),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

fn clear_group(group: &adw::PreferencesGroup, rows: &GroupRows) {
    for row in rows.borrow_mut().drain(..) {
        group.remove(&row);
    }
}

fn add_row(group: &adw::PreferencesGroup, rows: &GroupRows, row: &impl IsA<adw::PreferencesRow>) {
    let row: adw::PreferencesRow = row.clone().upcast();
    group.add(&row);
    rows.borrow_mut().push(row);
}

fn render_selected_files(flow: &gtk::FlowBox, rows: &FlowRows, files: &[PathBuf]) {
    clear_flow(flow, rows);
    if files.is_empty() {
        let label = gtk::Label::builder()
            .label("No files selected yet")
            .css_classes(["transfer-hint"])
            .build();
        flow.insert(&label, -1);
        rows.borrow_mut().push(label.upcast());
        return;
    }
    for path in files {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        let size = std::fs::metadata(path)
            .map(|metadata| format_size(metadata.len()))
            .unwrap_or_else(|_| "unknown size".into());
        let card = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .css_classes(["transfer-card"])
            .spacing(4)
            .build();
        card.append(
            &gtk::Label::builder()
                .label(&name)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build(),
        );
        card.append(
            &gtk::Label::builder()
                .label(&size)
                .css_classes(["dim-label"])
                .build(),
        );
        flow.insert(&card, -1);
        rows.borrow_mut().push(card.upcast());
    }
}

fn render_recent_transfers(
    group: &adw::PreferencesGroup,
    rows: &GroupRows,
    transfers: &[backend::TransferSnapshot],
    retry_requests: &RetryRequests,
    retry_callback: &RetryCallback,
) {
    clear_group(group, rows);
    if transfers.is_empty() {
        add_row(
            group,
            rows,
            &adw::ActionRow::builder()
                .title("No recent requests")
                .subtitle("Submitted transfers will appear here.")
                .build(),
        );
        return;
    }
    for transfer in transfers {
        let state = transfer_description(&transfer.backend, &transfer.direction, &transfer.state);
        let subtitle = match transfer.progress_percent() {
            Some(percent) => format!("{state} · {percent}%"),
            None => state.to_string(),
        };
        let row = adw::ActionRow::builder()
            .title(&transfer.id.0)
            .subtitle(&subtitle)
            .build();
        if transfer_is_retryable(&transfer.state)
            && retry_requests.borrow().contains_key(&transfer.id)
        {
            let retry = gtk::Button::with_label("Retry");
            retry.add_css_class("flat");
            let callback = retry_callback.clone();
            let transfer_id = transfer.id.clone();
            retry.connect_clicked(move |button| {
                button.set_sensitive(false);
                if let Some(callback) = callback.borrow().as_ref() {
                    callback(transfer_id.clone());
                }
            });
            row.add_suffix(&retry);
        }
        add_row(group, rows, &row);
    }
}

fn render_transfer_activity(
    group: &adw::PreferencesGroup,
    rows: &GroupRows,
    transfers: &[backend::TransferSnapshot],
) {
    clear_group(group, rows);
    if transfers.is_empty() {
        add_row(
            group,
            rows,
            &adw::ActionRow::builder()
                .title("Nothing transferred yet")
                .subtitle("Requests and backend-reported updates will appear here.")
                .build(),
        );
        return;
    }

    for transfer in transfers {
        let state = transfer_description(&transfer.backend, &transfer.direction, &transfer.state);
        let progress = transfer
            .progress_percent()
            .map(|percent| format!(" · {percent}%"))
            .unwrap_or_default();
        let direction = match &transfer.direction {
            backend::TransferDirection::Outgoing => "Sent to",
            backend::TransferDirection::Incoming => "Received from",
        };
        let row = adw::ActionRow::builder()
            .title(&transfer.device.name)
            .subtitle(&format!("{direction} device · {state}{progress}"))
            .build();
        let icon = match &transfer.state {
            backend::TransferState::Completed => "emblem-ok-symbolic",
            backend::TransferState::Failed { .. } | backend::TransferState::Rejected => {
                "dialog-warning-symbolic"
            }
            backend::TransferState::Cancelled => "process-stop-symbolic",
            backend::TransferState::InProgress => "content-loading-symbolic",
            _ => "document-send-symbolic",
        };
        row.add_prefix(&gtk::Image::from_icon_name(icon));
        add_row(group, rows, &row);
    }
}

fn render_incoming_requests(
    group: &adw::PreferencesGroup,
    rows: &GroupRows,
    requests: &Rc<RefCell<Vec<backend::IncomingTransfer>>>,
    callback: &Rc<
        RefCell<
            Option<Box<dyn Fn(backend::BackendId, backend::TransferId, backend::IncomingDecision)>>,
        >,
    >,
) {
    clear_group(group, rows);
    let items = requests.borrow().clone();
    if items.is_empty() {
        add_row(
            group,
            rows,
            &adw::ActionRow::builder()
                .title("No incoming requests")
                .subtitle("Accepted transfers require your explicit approval.")
                .build(),
        );
        return;
    }
    for request in items {
        let files = if request.file_names.is_empty() {
            "unnamed files".to_string()
        } else {
            request.file_names.join(", ")
        };
        let row = adw::ActionRow::builder()
            .title(&request.device.name)
            .subtitle(&format!("Wants to send: {files}"))
            .build();
        let backend_id = request.device.backend.clone();
        let transfer_id = request.id.clone();
        let accept = gtk::Button::builder()
            .label("Accept")
            .css_classes(["suggested-action"])
            .build();
        let reject = gtk::Button::builder().label("Reject").build();
        let dismiss = gtk::Button::builder().label("Dismiss").build();
        let callback_accept = callback.clone();
        let id_for_accept = transfer_id.clone();
        let backend_for_accept = backend_id.clone();
        accept.connect_clicked(move |_| {
            if let Some(decide) = callback_accept.borrow().as_ref() {
                decide(
                    backend_for_accept.clone(),
                    id_for_accept.clone(),
                    backend::IncomingDecision::Accept,
                );
            }
        });
        let callback_reject = callback.clone();
        let id_for_reject = transfer_id.clone();
        let backend_for_reject = backend_id.clone();
        reject.connect_clicked(move |_| {
            if let Some(decide) = callback_reject.borrow().as_ref() {
                decide(
                    backend_for_reject.clone(),
                    id_for_reject.clone(),
                    backend::IncomingDecision::Reject,
                );
            }
        });
        let requests_for_dismiss = requests.clone();
        let group_for_dismiss = group.clone();
        let rows_for_dismiss = rows.clone();
        let callback_for_dismiss = callback.clone();
        let id_for_dismiss = transfer_id.clone();
        dismiss.connect_clicked(move |_| {
            requests_for_dismiss
                .borrow_mut()
                .retain(|item| item.id != id_for_dismiss);
            render_incoming_requests(
                &group_for_dismiss,
                &rows_for_dismiss,
                &requests_for_dismiss,
                &callback_for_dismiss,
            );
        });
        row.add_suffix(&accept);
        row.add_suffix(&reject);
        row.add_suffix(&dismiss);
        add_row(group, rows, &row);
    }
}

fn clear_flow(flow: &gtk::FlowBox, rows: &FlowRows) {
    for widget in rows.borrow_mut().drain(..) {
        flow.remove(&widget);
    }
}

fn tail_lines(text: &str, limit: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        return "No diagnostic entries.".to_string();
    }
    let start = lines.len().saturating_sub(limit);
    lines[start..].join("\n")
}

fn device_type_label(device_type: backend::DeviceType) -> &'static str {
    match device_type {
        backend::DeviceType::Phone => "Phone",
        backend::DeviceType::Tablet => "Tablet",
        backend::DeviceType::Computer => "Computer",
        backend::DeviceType::Unknown => "Device",
    }
}

fn device_icon_name(device_type: backend::DeviceType) -> &'static str {
    match device_type {
        backend::DeviceType::Phone => "phone-symbolic",
        backend::DeviceType::Tablet => "computer-tablet-symbolic",
        backend::DeviceType::Computer => "computer-symbolic",
        backend::DeviceType::Unknown => "computer-symbolic",
    }
}

fn page_heading(title: &str, description: &str) -> gtk::Box {
    let heading = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .build();
    heading.append(
        &gtk::Label::builder()
            .label("VILOJA")
            .css_classes(["page-eyebrow"])
            .xalign(0.0)
            .build(),
    );
    heading.append(
        &gtk::Label::builder()
            .label(title)
            .css_classes(["transfer-title"])
            .xalign(0.0)
            .build(),
    );
    heading.append(
        &gtk::Label::builder()
            .label(description)
            .css_classes(["page-description"])
            .xalign(0.0)
            .wrap(true)
            .build(),
    );
    heading
}

fn format_size(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * 1024;
    const GIB: u64 = MIB * 1024;
    if bytes >= GIB {
        format!("{:.1} GiB", bytes as f64 / GIB as f64)
    } else if bytes >= MIB {
        format!("{:.1} MiB", bytes as f64 / MIB as f64)
    } else if bytes >= KIB {
        format!("{:.1} KiB", bytes as f64 / KIB as f64)
    } else {
        format!("{bytes} B")
    }
}

fn redraw_device_views(
    devices: &HashMap<backend::DeviceId, backend::Device>,
    registry: &backend::BackendRegistry,
    nearby_flow: &gtk::FlowBox,
    nearby_rows: &FlowRows,
    nearby_callback: &Rc<RefCell<Option<Box<dyn Fn(DeviceSelection)>>>>,
    send_flow: &gtk::FlowBox,
    send_rows: &FlowRows,
    files: &Rc<RefCell<Vec<PathBuf>>>,
    transfers: &[backend::TransferSnapshot],
    send_callback: &Rc<RefCell<Option<Box<dyn Fn(DeviceSelection)>>>>,
) {
    render_nearby_devices(nearby_flow, nearby_rows, devices, registry, nearby_callback);
    render_send_devices(
        send_flow,
        send_rows,
        devices,
        registry,
        files,
        transfers,
        send_callback,
    );
}

fn render_nearby_devices(
    flow: &gtk::FlowBox,
    rows: &FlowRows,
    devices: &HashMap<backend::DeviceId, backend::Device>,
    registry: &backend::BackendRegistry,
    callback: &Rc<RefCell<Option<Box<dyn Fn(DeviceSelection)>>>>,
) {
    clear_flow(flow, rows);
    let mut entries: Vec<backend::Device> = devices.values().cloned().collect();
    entries.sort_by_key(|device| device.name.to_lowercase());
    if entries.is_empty() {
        let label = gtk::Label::builder()
            .label("Searching for nearby devices…")
            .css_classes(["transfer-hint"])
            .build();
        flow.insert(&label, -1);
        rows.borrow_mut().push(label.upcast());
        return;
    }
    for device in entries {
        let backend_name = backend_display_name(registry, &device.backend);
        let card = gtk::Button::builder().css_classes(["device-card"]).build();
        let inner = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(12)
            .valign(gtk::Align::Center)
            .build();
        inner.append(
            &gtk::Image::builder()
                .icon_name(device_icon_name(device.device_type))
                .pixel_size(30)
                .css_classes(["device-icon"])
                .build(),
        );
        let details = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .hexpand(true)
            .build();
        details.append(
            &gtk::Label::builder()
                .label(&device.name)
                .css_classes(["device-name"])
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .xalign(0.0)
                .build(),
        );
        details.append(
            &gtk::Label::builder()
                .label(&format!("{backend_name} · {}", connection_label(&device)))
                .css_classes(["device-meta"])
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .xalign(0.0)
                .build(),
        );
        inner.append(&details);
        inner.append(&gtk::Image::from_icon_name("go-next-symbolic"));
        card.set_child(Some(&inner));
        let selection = DeviceSelection {
            backend: device.backend.clone(),
            device: device.id.clone(),
        };
        let callback = callback.clone();
        card.connect_clicked(move |_| {
            if let Some(open) = callback.borrow().as_ref() {
                open(selection.clone());
            }
        });
        flow.insert(&card, -1);
        rows.borrow_mut().push(card.upcast());
    }
}

fn render_send_devices(
    flow: &gtk::FlowBox,
    rows: &FlowRows,
    devices: &HashMap<backend::DeviceId, backend::Device>,
    registry: &backend::BackendRegistry,
    files: &Rc<RefCell<Vec<PathBuf>>>,
    transfers: &[backend::TransferSnapshot],
    callback: &Rc<RefCell<Option<Box<dyn Fn(DeviceSelection)>>>>,
) {
    clear_flow(flow, rows);
    let mut entries: Vec<backend::Device> = devices.values().cloned().collect();
    entries.sort_by_key(|device| device.name.to_lowercase());
    if entries.is_empty() {
        let label = gtk::Label::builder()
            .label("Searching for nearby devices…")
            .css_classes(["transfer-hint"])
            .build();
        flow.insert(&label, -1);
        rows.borrow_mut().push(label.upcast());
        return;
    }

    for device in entries {
        let backend_name = backend_display_name(registry, &device.backend);
        let state = transfers
            .iter()
            .find(|transfer| transfer.device.id == device.id)
            .and_then(|transfer| {
                transfer.progress_percent().map(|percent| {
                    format!(
                        "{} · {}%",
                        transfer_description(
                            &transfer.backend,
                            &transfer.direction,
                            &transfer.state
                        ),
                        percent
                    )
                })
            })
            .unwrap_or_else(|| connection_label(&device).to_string());
        let card = gtk::Button::builder()
            .css_classes(["device-card"])
            .sensitive(!files.borrow().is_empty())
            .build();
        let inner = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(12)
            .valign(gtk::Align::Center)
            .build();
        inner.append(
            &gtk::Image::builder()
                .icon_name(device_icon_name(device.device_type))
                .pixel_size(28)
                .css_classes(["device-icon"])
                .build(),
        );
        let details = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .hexpand(true)
            .build();
        details.append(
            &gtk::Label::builder()
                .label(&device.name)
                .css_classes(["device-name"])
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .xalign(0.0)
                .build(),
        );
        details.append(
            &gtk::Label::builder()
                .label(&format!("{backend_name} · {state}"))
                .css_classes(["device-meta"])
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .xalign(0.0)
                .build(),
        );
        inner.append(&details);
        inner.append(&gtk::Image::from_icon_name("go-next-symbolic"));
        card.set_child(Some(&inner));

        let selection = DeviceSelection {
            backend: device.backend.clone(),
            device: device.id.clone(),
        };
        let callback = callback.clone();
        card.connect_clicked(move |_| {
            if let Some(send) = callback.borrow().as_ref() {
                send(selection.clone());
            }
        });
        flow.insert(&card, -1);
        rows.borrow_mut().push(card.upcast());
    }
}

fn upsert_transfer(
    transfers: &Rc<RefCell<Vec<backend::TransferSnapshot>>>,
    snapshot: backend::TransferSnapshot,
) {
    let mut transfers = transfers.borrow_mut();
    if let Some(existing) = transfers.iter_mut().find(|item| item.id == snapshot.id) {
        *existing = snapshot;
    } else {
        transfers.insert(0, snapshot);
        transfers.truncate(8);
    }
}

fn transfer_state_label(state: &backend::TransferState) -> &'static str {
    match state {
        backend::TransferState::AwaitingApproval => "Awaiting approval",
        backend::TransferState::Queued => "Queued",
        backend::TransferState::InProgress => "Transferring",
        backend::TransferState::Completed => "Completed",
        backend::TransferState::Rejected => "Rejected",
        backend::TransferState::Cancelled => "Cancelled",
        backend::TransferState::Failed { .. } => "Failed",
    }
}

fn transfer_state_description(state: &backend::TransferState) -> String {
    match state {
        backend::TransferState::Failed { reason, .. } => {
            let safe_reason = match reason.as_str() {
                "Peer disconnected" => "Peer disconnected",
                "Device is no longer available" => "Device unavailable",
                "Quick Share could not queue the send request" => {
                    "Could not queue the send request"
                }
                "Quick Share could not submit the decision" => {
                    "Could not submit the incoming-transfer decision"
                }
                "Quick Share stopped during reception" => "Quick Share stopped during reception",
                "Quick Share stopped before the transfer completed" => {
                    "Quick Share stopped before completion"
                }
                _ => "Check the device and try again",
            };
            format!("Failed · {safe_reason}")
        }
        _ => transfer_state_label(state).to_string(),
    }
}

fn transfer_is_retryable(state: &backend::TransferState) -> bool {
    matches!(
        state,
        backend::TransferState::Failed {
            retryable: true,
            ..
        }
    )
}

fn transfer_description(
    backend_id: &backend::BackendId,
    direction: &backend::TransferDirection,
    state: &backend::TransferState,
) -> String {
    if backend_id.0 == "quickshare" && matches!(state, backend::TransferState::Completed) {
        match direction {
            backend::TransferDirection::Incoming => "Completed · digest not verified".into(),
            backend::TransferDirection::Outgoing => {
                "Completed · receiver integrity not verified".into()
            }
        }
    } else {
        transfer_state_description(state)
    }
}

fn connection_label(device: &backend::Device) -> &'static str {
    match device.pairing_state {
        backend::PairingState::IncomingRequest => "Incoming pairing request",
        backend::PairingState::OutgoingRequest => "Outgoing pairing request",
        backend::PairingState::Paired if device.reachable => "Connected",
        backend::PairingState::Paired => "Paired · offline",
        backend::PairingState::Unpaired => "Not connected",
    }
}

fn backend_display_name(registry: &backend::BackendRegistry, id: &backend::BackendId) -> String {
    registry
        .snapshots()
        .into_iter()
        .find(|snapshot| &snapshot.id == id)
        .map(|snapshot| snapshot.display_name)
        .unwrap_or_else(|| id.0.clone())
}

/// Rebuild the Send page's destination picker from the devices currently known
/// to every backend. The selected index is restored by matching the stored
/// backend/device pair, not by relying on row order.
fn refresh_destination_choices(
    devices: &HashMap<backend::DeviceId, backend::Device>,
    registry: &backend::BackendRegistry,
    combo: &adw::ComboRow,
    choices: &Rc<RefCell<Vec<DeviceSelection>>>,
    selected: &SelectedDevice,
    updating: &Rc<RefCell<bool>>,
) {
    let mut entries: Vec<(String, DeviceSelection)> = devices
        .values()
        .map(|device| {
            (
                format!(
                    "{} · {}",
                    backend_display_name(registry, &device.backend),
                    device.name
                ),
                DeviceSelection {
                    backend: device.backend.clone(),
                    device: device.id.clone(),
                },
            )
        })
        .collect();
    entries.sort_by(|left, right| left.0.cmp(&right.0));

    *updating.borrow_mut() = true;
    let labels: Vec<&str> = entries.iter().map(|(label, _)| label.as_str()).collect();
    combo.set_model(Some(&gtk::StringList::new(&labels)));
    *choices.borrow_mut() = entries
        .iter()
        .map(|(_, selection)| selection.clone())
        .collect();
    let index = selected
        .borrow()
        .as_ref()
        .and_then(|current| {
            entries.iter().position(|(_, candidate)| {
                candidate.device == current.device && candidate.backend == current.backend
            })
        })
        .unwrap_or(0);
    combo.set_selected(index as u32);
    *updating.borrow_mut() = false;
}

fn render_device_list(
    device_list: &adw::PreferencesGroup,
    device_rows: &GroupRows,
    known_devices: &HashMap<backend::DeviceId, backend::Device>,
    selected_device: &SelectedDevice,
    selection_status: &adw::ActionRow,
    registry: &backend::BackendRegistry,
) {
    clear_group(device_list, device_rows);
    let mut devices = known_devices.values().cloned().collect::<Vec<_>>();
    devices.sort_by_key(|device| device.name.to_lowercase());

    match prune_selected_device(selected_device, &devices) {
        Some(name) => selection_status.set_subtitle(&format!("Selected destination: {name}")),
        None => selection_status.set_subtitle("No device selected."),
    }

    for device in devices {
        let backend_name = backend_display_name(registry, &device.backend);
        let row = adw::ActionRow::builder()
            .title(&format!("{} ({backend_name})", device.name))
            .subtitle(&format!(
                "{} · {}",
                device_type_label(device.device_type),
                connection_label(&device)
            ))
            .activatable(true)
            .build();

        let selected = selected_device.clone();
        let selection_status = selection_status.clone();
        let selection = DeviceSelection {
            backend: device.backend.clone(),
            device: device.id.clone(),
        };
        let device_name = device.name.clone();
        row.connect_activated(move |_| {
            *selected.borrow_mut() = Some(selection.clone());
            selection_status.set_subtitle(&format!("Selected destination: {device_name}"));
        });
        add_row(device_list, device_rows, &row);
    }
}

fn stop_backends(backends: &BackendSlots) {
    let adapters: Vec<_> = backends
        .borrow_mut()
        .iter_mut()
        .filter_map(|slot| slot.take())
        .collect();
    for mut adapter in adapters {
        glib::MainContext::default().spawn_local(async move {
            let _ = adapter.stop().await;
        });
    }
}

fn start_backends(
    backends: BackendSlots,
    events: std::sync::mpsc::Sender<backend::BackendEvent>,
    refresh_button: gtk::Button,
) {
    diagnostics::record(
        DiagnosticLevel::Info,
        DiagnosticEvent::BackendRefreshStarted,
    );
    let count = backends.borrow().len();
    if count == 0 {
        refresh_button.set_sensitive(true);
        return;
    }

    let pending = Rc::new(RefCell::new(count));
    for index in 0..count {
        let Some(mut adapter) = backends.borrow_mut()[index].take() else {
            *pending.borrow_mut() -= 1;
            if *pending.borrow() == 0 {
                refresh_button.set_sensitive(true);
            }
            continue;
        };
        let backends = backends.clone();
        let events = events.clone();
        let button = refresh_button.clone();
        let pending = pending.clone();
        glib::MainContext::default().spawn_local(async move {
            let result = adapter.start(events).await;
            backends.borrow_mut()[index] = Some(adapter);
            *pending.borrow_mut() -= 1;
            if *pending.borrow() == 0 {
                button.set_sensitive(true);
            }
            if result.is_err() {
                diagnostics::record(
                    DiagnosticLevel::Error,
                    DiagnosticEvent::BackendDiscoveryFailed,
                );
            }
        });
    }
}

fn make_page(title: &str, description: &str) -> adw::PreferencesPage {
    adw::PreferencesPage::builder()
        .title(title)
        .description(description)
        .build()
}

fn make_card(title: &str, body: &str) -> adw::PreferencesGroup {
    adw::PreferencesGroup::builder()
        .title(title)
        .description(body)
        .build()
}

const VALENT_LIMITATIONS_SUMMARY: &str =
    "Experimental backend: one device verified. No receiving, progress, or cancellation.";
const VALENT_LIMITATIONS: &str = "Device discovery and pairing: experimental session-D-Bus integration, verified with one paired Android device. Sending files: experimental via Valent's verified share.uris action; progress and completion are not exposed by this interface, so confirm delivery on the receiving device. Receiving files, cancellation, transfer history, and router-free/hotspot/Wi-Fi Direct/Bluetooth transfers: not implemented or not verified; no support is claimed.";

fn backend_limitations_card() -> adw::PreferencesGroup {
    make_card("Experimental backend", VALENT_LIMITATIONS_SUMMARY)
}

fn backend_limitations_details() -> adw::PreferencesGroup {
    let details = adw::ActionRow::builder()
        .title("What works and what does not")
        .subtitle(VALENT_LIMITATIONS)
        .subtitle_lines(8)
        .build();
    let expander = adw::ExpanderRow::builder()
        .title("Backend limitations")
        .subtitle(VALENT_LIMITATIONS_SUMMARY)
        .build();
    expander.add_row(&details);
    let group = adw::PreferencesGroup::builder().build();
    group.add(&expander);
    group
}

fn empty_state_group(icon: &str, title: &str, description: &str) -> adw::PreferencesGroup {
    let page = adw::StatusPage::builder()
        .icon_name(icon)
        .title(title)
        .description(description)
        .build();
    let group = adw::PreferencesGroup::builder().build();
    group.add(&page);
    group
}

fn backend_capabilities_text(snapshot: &backend::BackendSnapshot) -> String {
    let availability = match &snapshot.state {
        backend::BackendState::Unavailable { .. } => "unavailable",
        backend::BackendState::Stopped => "stopped",
        backend::BackendState::Starting => "starting",
        backend::BackendState::Running => "available",
        backend::BackendState::Stopping => "stopping",
        backend::BackendState::Failed { .. } => "failed",
    };
    let capabilities = snapshot.capabilities;
    let discovery = if capabilities.discovery {
        "experimental"
    } else {
        "unavailable"
    };
    let pairing = if capabilities.pairing {
        "available"
    } else {
        "unavailable in Viloja"
    };
    let sending = if capabilities.send_files {
        "available"
    } else {
        "unavailable"
    };
    let receiving = if capabilities.receive_files {
        "available"
    } else {
        "unavailable"
    };
    let cancellation = if capabilities.cancel_outgoing || capabilities.cancel_incoming {
        "available for supported transfer directions"
    } else {
        "unavailable"
    };
    let router_free = if capabilities.router_free_transfer {
        "available"
    } else {
        "unknown / not provided by this adapter"
    };

    format!(
        "Availability: {availability}. Discovery: {discovery}. Pairing: {pairing}. Send files: {sending}. Receive files: {receiving}. Transfer cancellation: {cancellation}. Router-free transfer: {router_free}."
    )
}

fn backend_capabilities_row(snapshot: &backend::BackendSnapshot) -> adw::ActionRow {
    adw::ActionRow::builder()
        .title(format!("{} backend capabilities", snapshot.display_name))
        .subtitle(backend_capabilities_text(snapshot))
        .subtitle_lines(4)
        .build()
}

fn render_backend_capabilities(
    container: &adw::PreferencesGroup,
    rows: &GroupRows,
    registry: &backend::BackendRegistry,
) {
    clear_group(container, rows);
    for snapshot in registry.snapshots() {
        add_row(container, rows, &backend_capabilities_row(&snapshot));
    }
}

fn build_ui(app: &adw::Application) {
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Viloja")
        .default_width(1000)
        .default_height(700)
        .build();
    install_transfer_styles(&window);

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
    let stack = adw::ViewStack::new();
    stack.set_vexpand(true);
    stack.set_hexpand(true);
    // The title widget is attached after all pages are registered below.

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
        .description("Updates reported by active backends. Submission does not guarantee delivery.")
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
    let send_device_group = gtk::FlowBox::builder()
        .orientation(gtk::Orientation::Horizontal)
        .selection_mode(gtk::SelectionMode::None)
        .row_spacing(12)
        .column_spacing(12)
        .build();
    let nearby_device_flow = gtk::FlowBox::builder()
        .orientation(gtk::Orientation::Horizontal)
        .selection_mode(gtk::SelectionMode::None)
        .row_spacing(12)
        .column_spacing(12)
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
    let send_button = make_action_row("Send to selected device");
    send_button.add_css_class("suggested-action");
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
        .maximum_size(760)
        .margin_start(24)
        .margin_end(24)
        .margin_top(24)
        .margin_bottom(32)
        .build();
    let nearby_content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(20)
        .build();
    let discovery_status = gtk::Label::builder()
        .label(if backends.borrow().is_empty() {
            "No sharing backends available."
        } else {
            "Scanning for nearby devices…"
        })
        .css_classes(["transfer-hint"])
        .xalign(0.0)
        .build();
    let refresh_button = gtk::Button::builder()
        .label("Scan again")
        .css_classes(["suggested-action"])
        .sensitive(false)
        .halign(gtk::Align::Start)
        .build();
    nearby_content.append(&page_heading(
        "Nearby devices",
        "Choose a device to start sharing. Keep both devices nearby and visible.",
    ));
    nearby_content.append(&discovery_status);
    nearby_content.append(&refresh_button);
    nearby_content.append(&nearby_device_flow);
    nearby_clamp.set_child(Some(&nearby_content));
    nearby.set_child(Some(&nearby_clamp));
    render_nearby_devices(
        &nearby_device_flow,
        &nearby_device_rows,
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
        stack_for_nearby.set_visible_child_name("send");
    }));

    let backends_for_refresh = backends.clone();
    let events_for_refresh = event_sender.clone();
    let button_for_refresh = refresh_button.clone();
    let devices_for_refresh = known_devices.clone();
    let selected_for_refresh = selected_device.clone();
    let status_for_refresh = discovery_status.clone();
    let nearby_flow_for_refresh = nearby_device_flow.clone();
    let nearby_rows_for_refresh = nearby_device_rows.clone();
    let registry_for_refresh = backend_registry.clone();
    let nearby_cb_for_refresh = nearby_click.clone();
    refresh_button.connect_clicked(move |_| {
        devices_for_refresh.borrow_mut().clear();
        clear_selected_device(&selected_for_refresh);
        render_nearby_devices(
            &nearby_flow_for_refresh,
            &nearby_rows_for_refresh,
            &devices_for_refresh.borrow(),
            &registry_for_refresh.borrow(),
            &nearby_cb_for_refresh,
        );
        status_for_refresh.set_label("Scanning for nearby devices…");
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
    let registry_for_events = backend_registry.clone();
    let nearby_flow_for_events = nearby_device_flow.clone();
    let nearby_rows_for_events = nearby_device_rows.clone();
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
                        status_for_events.set_label("Scanning…");
                    }
                    backend::BackendState::Running => {
                        let count = devices_for_events.borrow().len();
                        status_for_events.set_label(&if count == 0 {
                            "No devices yet — keep nearby devices visible.".into()
                        } else {
                            format!("{count} device{} found", if count == 1 { "" } else { "s" })
                        });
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
                            &nearby_cb_for_events,
                            &send_devices_for_events,
                            &send_rows_for_events,
                            &files_for_events,
                            &transfers_for_events.borrow(),
                            &send_cb_for_events,
                        );
                        status_for_events.set_label("Backend unavailable — retrying");
                        diagnostics::record(
                            DiagnosticLevel::Error,
                            DiagnosticEvent::BackendUnavailable,
                        );
                    }
                    backend::BackendState::Stopped => {
                        status_for_events.set_label("Discovery stopped");
                    }
                    backend::BackendState::Stopping => {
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
                        &nearby_cb_for_events,
                        &send_devices_for_events,
                        &send_rows_for_events,
                        &files_for_events,
                        &transfers_for_events.borrow(),
                        &send_cb_for_events,
                    );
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
                        &nearby_cb_for_events,
                        &send_devices_for_events,
                        &send_rows_for_events,
                        &files_for_events,
                        &transfers_for_events.borrow(),
                        &send_cb_for_events,
                    );
                    let count = devices_for_events.borrow().len();
                    status_for_events.set_label(&format!(
                        "{count} device{} found",
                        if count == 1 { "" } else { "s" }
                    ));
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

    stack.add_titled(&nearby, Some("nearby"), "Nearby");

    // Send files - transfer workspace, not a settings form
    let send = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .build();
    let clamp = adw::Clamp::builder()
        .maximum_size(760)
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
        "Send files",
        "Select one or more files, then choose a nearby destination.",
    ));

    let choose_button = gtk::Button::builder()
        .css_classes(["transfer-drop"])
        .build();
    let drop_inner = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .build();
    drop_inner.append(
        &gtk::Image::builder()
            .icon_name("document-open-symbolic")
            .pixel_size(48)
            .build(),
    );
    drop_inner.append(
        &gtk::Label::builder()
            .label("Drop files here or click to choose")
            .build(),
    );
    let send_selection_status = gtk::Label::builder()
        .label("No files selected yet")
        .css_classes(["transfer-hint"])
        .build();
    drop_inner.append(&send_selection_status);
    choose_button.set_child(Some(&drop_inner));
    content.append(&choose_button);

    let file_group = gtk::FlowBox::builder()
        .orientation(gtk::Orientation::Horizontal)
        .selection_mode(gtk::SelectionMode::None)
        .row_spacing(12)
        .column_spacing(12)
        .build();
    render_selected_files(&file_group, &file_rows, &selected_files.borrow());
    content.append(&file_group);

    content.append(
        &gtk::Label::builder()
            .label("Choose a destination")
            .css_classes(["section-title"])
            .xalign(0.0)
            .build(),
    );
    content.append(&send_device_group);

    let transfer_card = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(10)
        .css_classes(["transfer-card"])
        .build();
    transfer_card.append(&selection_status);
    transfer_card.append(&send_button);
    transfer_card.append(&send_result_status);
    transfer_card.append(&progress_row);
    content.append(&transfer_card);
    content.append(&recent_group);

    clamp.set_child(Some(&content));
    send.set_child(Some(&clamp));
    stack.add_titled(&send, Some("send"), "Send files");

    // Transfers
    let transfers = make_page(
        "Transfers",
        "Live transfer activity reported by your sharing backends.",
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
    transfers.add(&incoming_group);
    transfers.add(&transfer_activity_group);
    transfers.add(&make_card(
        "About transfer status",
        "A submitted request is not proof of delivery. Progress and completion appear only when a backend reports those events.",
    ));
    stack.add_titled(&transfers, Some("transfers"), "Transfers");

    // History
    let history = make_page("History", "A record of completed and failed transfers.");
    history.add(&empty_state_group(
        "folder-open-symbolic",
        "History is not available yet",
        "Viloja does not persist transfer history yet. This page will become useful when local history storage is implemented.",
    ));
    stack.add_titled(&history, Some("history"), "History");

    // Settings: only expose controls that exist and are wired to real state.
    let settings = make_page(
        "Settings",
        "Backend status, diagnostics, and application information.",
    );
    settings.add(&backend_limitations_details());

    settings.add(&settings_backend_cards);

    let receiving_group = adw::PreferencesGroup::builder()
        .title("Receiving")
        .description("Inbound files require your approval and are saved to this folder.")
        .build();
    let folder_row = adw::ActionRow::builder()
        .title("Download folder")
        .subtitle(backends::download_directory().to_string_lossy().as_ref())
        .build();
    let choose_folder = make_action_row("Change folder…");
    let open_folder = make_action_row("Open folder");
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

    let diagnostics_group = adw::PreferencesGroup::builder()
        .title("Diagnostics")
        .description(
            "Entries use fixed event names and numeric counts only. Device names, addresses, tokens, paths, and raw backend errors are excluded.",
        )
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
    diagnostics_group.add(&verbosity);

    let diagnostic_view = adw::ActionRow::builder()
        .title("Recent diagnostic entries")
        .subtitle(&tail_lines(&diagnostics::export(), 20))
        .subtitle_lines(10)
        .build();
    diagnostics_group.add(&diagnostic_view);

    let refresh_diagnostics = make_action_row("Refresh diagnostics");
    let view_for_refresh = diagnostic_view.clone();
    refresh_diagnostics.connect_activated(move |_| {
        view_for_refresh.set_subtitle(&tail_lines(&diagnostics::export(), 20));
    });
    diagnostics_group.add(&refresh_diagnostics);

    let copy_diagnostics = make_action_row("Copy diagnostics");
    let view_for_copy = diagnostic_view.clone();
    let diagnostic_display = gtk::prelude::WidgetExt::display(&window);
    copy_diagnostics.connect_activated(move |_| {
        let exported = diagnostics::export();
        view_for_copy.set_subtitle(&tail_lines(&exported, 20));
        diagnostic_display.clipboard().set_text(&exported);
    });
    diagnostics_group.add(&copy_diagnostics);

    let clear_diagnostics = make_action_row("Clear diagnostics");
    let view_for_clear = diagnostic_view.clone();
    clear_diagnostics.connect_activated(move |_| {
        diagnostics::clear();
        view_for_clear.set_subtitle("No diagnostic entries.");
    });
    diagnostics_group.add(&clear_diagnostics);
    settings.add(&diagnostics_group);

    let about_group = adw::PreferencesGroup::builder()
        .title("About Viloja")
        .description(
            "A native GNOME application for nearby-device discovery and wireless file sharing.",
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
            .title("Project")
            .subtitle("github.com/SakibShahariar/Viloja")
            .build(),
    );
    settings.add(&about_group);
    stack.add_titled(&settings, Some("settings"), "Settings");
    stack.set_visible_child_name("nearby");

    // Persistent left navigation gives the five destinations a clear,
    // stable home and leaves the header bar uncluttered.
    let navigation = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .css_classes(["app-navigation"])
        .build();
    navigation.append(
        &gtk::Label::builder()
            .label("WORKSPACE")
            .xalign(0.0)
            .css_classes(["page-eyebrow"])
            .margin_start(10)
            .margin_top(10)
            .margin_bottom(8)
            .build(),
    );

    let mut navigation_buttons: Vec<(String, gtk::ToggleButton)> = Vec::new();
    for (name, label, icon_name) in [
        ("nearby", "Nearby", "network-workgroup-symbolic"),
        ("send", "Send files", "document-send-symbolic"),
        ("transfers", "Transfers", "document-open-recent-symbolic"),
        ("history", "History", "view-history-symbolic"),
        ("settings", "Settings", "emblem-system-symbolic"),
    ] {
        let button = gtk::ToggleButton::builder()
            .halign(gtk::Align::Fill)
            .hexpand(true)
            .build();
        let row = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(12)
            .build();
        row.append(&gtk::Image::from_icon_name(icon_name));
        row.append(&gtk::Label::builder().label(label).xalign(0.0).build());
        button.set_child(Some(&row));
        let stack_for_button = stack.clone();
        let page_name = name.to_string();
        button.connect_toggled(move |button| {
            if button.is_active() {
                if let Some(child) = stack_for_button.child_by_name(&page_name) {
                    stack_for_button.set_visible_child(&child);
                }
            }
        });
        navigation.append(&button);
        navigation_buttons.push((name.to_string(), button));
    }

    let buttons_for_sync = navigation_buttons.clone();
    stack.connect_visible_child_notify(move |stack| {
        let current = stack.visible_child_name().map(|name| name.to_string());
        for (name, button) in &buttons_for_sync {
            let should_be_active = current.as_deref() == Some(name.as_str());
            if button.is_active() != should_be_active {
                button.set_active(should_be_active);
            }
        }
    });
    let initial_page = stack.visible_child_name().map(|name| name.to_string());
    for (name, button) in &navigation_buttons {
        button.set_active(initial_page.as_deref() == Some(name.as_str()));
    }

    let workspace = gtk::Paned::builder()
        .orientation(gtk::Orientation::Horizontal)
        .wide_handle(true)
        .position(196)
        .shrink_start_child(false)
        .shrink_end_child(true)
        .build();
    workspace.set_start_child(Some(&navigation));
    workspace.set_end_child(Some(&stack));
    workspace.set_resize_start_child(false);

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&workspace));
    window.set_content(Some(&toolbar));

    let chooser_window = window.clone();
    let status_label = send_selection_status.clone();
    let files_for_chooser = selected_files.clone();
    let device_for_chooser = selected_device.clone();
    let button_for_chooser = send_button.clone();
    let result_for_chooser = send_result_status.clone();
    let file_group_for_chooser = file_group.clone();
    let file_rows_for_chooser = file_rows.clone();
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
                render_selected_files(&group, &rows, &selected);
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
                if count == 0 {
                    status.set_label("No usable local files were selected.");
                } else if count == 1 {
                    status.set_label("1 file selected. Tap a device to send.");
                } else {
                    status.set_label(&format!("{count} files selected. Tap a device to send."));
                }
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
                        render_selected_files(&file_group, &file_rows, &files_check.borrow());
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
            render_selected_files(&file_group, &file_rows, &selected_paths);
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
    send_button.connect_activated(move |_| {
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

fn main() {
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
