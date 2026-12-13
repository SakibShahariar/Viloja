use crate::{backend, diagnostics};
use adw::prelude::*;
use diagnostics::{DiagnosticEvent, DiagnosticLevel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

pub(super) fn set_help_text_visible(root: &impl IsA<gtk::Widget>, visible: bool) {
    fn visit(widget: &gtk::Widget, visible: bool) {
        if widget.has_css_class("viloja-help-text") {
            widget.set_visible(visible);
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            let next = current.next_sibling();
            visit(&current, visible);
            child = next;
        }
    }
    visit(&root.clone().upcast(), visible);
}

pub(super) fn install_styles() {
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let provider = gtk::CssProvider::new();
    provider.load_from_data(
        ".viloja-device-icon {\
            min-width: 44px;\
            min-height: 44px;\
            padding: 9px;\
            border-radius: 14px;\
            background-color: alpha(@accent_bg_color, 0.16);\
            color: @accent_color;\
        }\
        .viloja-discovery-status {\
            padding: 10px 12px;\
            border-radius: 12px;\
            background-color: alpha(@accent_bg_color, 0.10);\
        }\
        .viloja-device-row {\
            padding-top: 3px;\
            padding-bottom: 3px;\
        }\
        .viloja-device-row-selected {\
            background-color: alpha(@accent_bg_color, 0.18);\
            outline: 2px solid alpha(@accent_color, 0.75);\
            outline-offset: -2px;\
            border-radius: 12px;\
        }",
    );
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

/// A device selection is scoped to the backend that discovered it, so a send
/// request can be routed to the correct adapter.
#[derive(Clone)]
pub(super) struct DeviceSelection {
    pub(super) backend: backend::BackendId,
    pub(super) device: backend::DeviceId,
}

/// Slots for every registered adapter.
///
/// Lifecycle operations take an adapter out of its slot before awaiting, so a
/// `RefCell` borrow is never held across an `.await` point and a refresh cannot
/// panic while a previous discovery is still pending.
/// FIFO of operations waiting for a backend adapter. The active set is
/// separate from the pending queues so an empty queue can transition to idle
/// without leaving a stale worker marker behind.
pub(super) struct BackendOperationQueue<T> {
    pending: HashMap<backend::BackendId, std::collections::VecDeque<T>>,
    active: std::collections::HashSet<backend::BackendId>,
}

impl<T> Default for BackendOperationQueue<T> {
    fn default() -> Self {
        Self {
            pending: HashMap::new(),
            active: std::collections::HashSet::new(),
        }
    }
}

impl<T> BackendOperationQueue<T> {
    /// Add work and return true only when the caller must start the worker.
    pub(super) fn enqueue(&mut self, backend_id: backend::BackendId, operation: T) -> bool {
        self.pending.entry(backend_id.clone()).or_default().push_back(operation);
        self.active.insert(backend_id)
    }

    pub(super) fn pop(&mut self, backend_id: &backend::BackendId) -> Option<T> {
        self.pending.get_mut(backend_id).and_then(|queue| queue.pop_front())
    }

    /// Remove the worker marker only after observing an empty queue.
    pub(super) fn finish_if_empty(&mut self, backend_id: &backend::BackendId) -> bool {
        if self.pending.get(backend_id).is_some_and(|queue| !queue.is_empty()) {
            return false;
        }
        self.pending.remove(backend_id);
        self.active.remove(backend_id);
        true
    }

    pub(super) fn is_active(&self, backend_id: &backend::BackendId) -> bool {
        self.active.contains(backend_id)
    }
}

#[cfg(test)]
mod operation_queue_tests {
    use super::*;

    fn backend(name: &str) -> backend::BackendId {
        backend::BackendId(name.to_string())
    }

    #[test]
    fn operations_are_fifo_and_only_first_enqueue_starts_worker() {
        let id = backend("test");
        let mut queue = BackendOperationQueue::default();

        assert!(queue.enqueue(id.clone(), "send"));
        assert!(!queue.enqueue(id.clone(), "cancel"));
        assert!(!queue.enqueue(id.clone(), "accept"));

        assert_eq!(queue.pop(&id), Some("send"));
        assert_eq!(queue.pop(&id), Some("cancel"));
        assert_eq!(queue.pop(&id), Some("accept"));
        assert_eq!(queue.pop(&id), None);
        assert!(queue.finish_if_empty(&id));
        assert!(!queue.is_active(&id));
    }

    #[test]
    fn independent_backends_can_run_independently() {
        let first = backend("first");
        let second = backend("second");
        let mut queue = BackendOperationQueue::default();

        assert!(queue.enqueue(first.clone(), 1));
        assert!(queue.enqueue(second.clone(), 2));
        assert!(queue.is_active(&first));
        assert!(queue.is_active(&second));
        assert_eq!(queue.pop(&first), Some(1));
        assert_eq!(queue.pop(&second), Some(2));
        assert!(queue.finish_if_empty(&first));
        assert!(queue.is_active(&second));
    }

    #[test]
    fn finishing_after_empty_queue_allows_a_new_worker() {
        let id = backend("test");
        let mut queue = BackendOperationQueue::default();

        assert!(queue.enqueue(id.clone(), 1));
        assert_eq!(queue.pop(&id), Some(1));
        assert!(queue.finish_if_empty(&id));
        assert!(queue.enqueue(id.clone(), 2));
        assert_eq!(queue.pop(&id), Some(2));
    }

    #[test]
    fn enqueue_during_worker_drain_keeps_the_existing_worker_active() {
        let id = backend("test");
        let mut queue = BackendOperationQueue::default();

        assert!(queue.enqueue(id.clone(), "send"));
        assert_eq!(queue.pop(&id), Some("send"));

        // A GLib worker may enqueue more work after its last pop but before it
        // performs the empty-queue transition. That must not start a second
        // worker or let the first worker mark the backend idle.
        assert!(!queue.enqueue(id.clone(), "cancel"));
        assert!(!queue.finish_if_empty(&id));
        assert!(queue.is_active(&id));
        assert_eq!(queue.pop(&id), Some("cancel"));
        assert!(queue.finish_if_empty(&id));
        assert!(!queue.is_active(&id));
    }

    #[test]
    fn empty_pop_does_not_implicitly_release_worker_ownership() {
        let id = backend("test");
        let mut queue = BackendOperationQueue::default();

        assert!(queue.enqueue(id.clone(), "send"));
        assert_eq!(queue.pop(&id), Some("send"));
        assert_eq!(queue.pop(&id), None);

        // The worker explicitly owns the idle transition; pop alone must not
        // clear the active marker and permit a concurrent worker to start.
        assert!(queue.is_active(&id));
        assert!(!queue.enqueue(id.clone(), "accept"));
        assert_eq!(queue.pop(&id), Some("accept"));
        assert!(queue.finish_if_empty(&id));
    }
}

pub(super) type BackendSlots = Rc<RefCell<Vec<Option<Box<dyn backend::SharingBackend>>>>>;
pub(super) type BackendLocks = Rc<Vec<tokio::sync::Mutex<()>>>;
pub(super) type SelectedDevice = Rc<RefCell<Option<DeviceSelection>>>;
pub(super) type RetryRequests =
    Rc<RefCell<HashMap<backend::TransferId, (DeviceSelection, Vec<PathBuf>)>>>;
pub(super) type RetryCallback = Rc<RefCell<Option<Box<dyn Fn(backend::TransferId)>>>>;
pub(super) type CancelCallback =
    Rc<RefCell<Option<Box<dyn Fn(backend::BackendId, backend::TransferId)>>>>;

pub(super) fn prune_selected_device(
    selected: &SelectedDevice,
    devices: &[backend::Device],
) -> Option<String> {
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

pub(super) fn clear_selected_device(selected: &SelectedDevice) -> bool {
    selected.borrow_mut().take().is_some()
}

/// The Send action requires both a destination and at least one selected file.
/// Check this whenever either input changes; relying on only one change signal
/// leaves the button disabled in the common "device first, files second" flow.
pub(super) fn send_is_ready(
    selected: &SelectedDevice,
    files: &Rc<RefCell<Vec<PathBuf>>>,
    destination_available: bool,
) -> bool {
    destination_available && selected.borrow().is_some() && !files.borrow().is_empty()
}

pub(super) fn make_action_row(title: &str) -> adw::ActionRow {
    adw::ActionRow::builder()
        .title(title)
        .activatable(true)
        .build()
}

/// Rows added to a `PreferencesGroup` through `add`, tracked so the group can be
/// cleared without touching its internal header/list widgets.
pub(super) type GroupRows = Rc<RefCell<Vec<adw::PreferencesRow>>>;
pub(super) type FlowRows = Rc<RefCell<Vec<gtk::Widget>>>;
pub(super) type RemoveFileCallback = Rc<RefCell<Option<Box<dyn Fn(PathBuf)>>>>;

pub(super) fn clear_group(group: &adw::PreferencesGroup, rows: &GroupRows) {
    for row in rows.borrow_mut().drain(..) {
        group.remove(&row);
    }
}

pub(super) fn add_row(
    group: &adw::PreferencesGroup,
    rows: &GroupRows,
    row: &impl IsA<adw::PreferencesRow>,
) {
    let row: adw::PreferencesRow = row.clone().upcast();
    group.add(&row);
    rows.borrow_mut().push(row);
}

pub(super) fn render_selected_files(
    list: &gtk::ListBox,
    rows: &FlowRows,
    files: &[PathBuf],
    remove_callback: &RemoveFileCallback,
) {
    clear_list_box(list, rows);
    if files.is_empty() {
        let row = adw::ActionRow::builder()
            .title("No files selected yet")
            .subtitle("Choose files to add them to this list.")
            .build();
        row.add_prefix(&gtk::Image::from_icon_name("document-open-symbolic"));
        list.append(&row);
        rows.borrow_mut().push(row.upcast());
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
        let row = adw::ActionRow::builder()
            .title(&name)
            .subtitle(&size)
            .build();
        row.add_prefix(&gtk::Image::from_icon_name("text-x-generic-symbolic"));
        let remove = gtk::Button::from_icon_name("edit-delete-symbolic");
        remove.add_css_class("flat");
        remove.set_tooltip_text(Some("Remove file"));
        let callback = remove_callback.clone();
        let path = path.clone();
        remove.connect_clicked(move |_| {
            if let Some(remove_file) = callback.borrow().as_ref() {
                remove_file(path.clone());
            }
        });
        row.add_suffix(&remove);
        list.append(&row);
        rows.borrow_mut().push(row.upcast());
    }
}

pub(super) fn render_recent_transfers(
    group: &adw::PreferencesGroup,
    rows: &GroupRows,
    transfers: &[backend::TransferSnapshot],
    retry_requests: &RetryRequests,
    retry_callback: &RetryCallback,
    cancel_callback: &CancelCallback,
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
        let direction = match &transfer.direction {
            backend::TransferDirection::Outgoing => "Outgoing",
            backend::TransferDirection::Incoming => "Incoming",
        };
        let subtitle = match transfer_progress_summary(transfer) {
            Some(progress) => format!("{direction} · {state} · {progress}"),
            None => format!("{direction} · {state}"),
        };
        let row = adw::ActionRow::builder()
            .title(&transfer.id.0)
            .subtitle(&subtitle)
            .build();
        if cancellable(transfer) {
            let cancel = gtk::Button::with_label("Cancel");
            cancel.add_css_class("flat");
            let callback = cancel_callback.clone();
            let backend_id = transfer.backend.clone();
            let transfer_id = transfer.id.clone();
            cancel.connect_clicked(move |button| {
                button.set_sensitive(false);
                if let Some(callback) = callback.borrow().as_ref() {
                    callback(backend_id.clone(), transfer_id.clone());
                }
            });
            row.add_suffix(&cancel);
        }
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

pub(super) fn transfer_progress_summary(transfer: &backend::TransferSnapshot) -> Option<String> {
    let transferred = transfer.bytes_transferred;
    match transfer.total_bytes.filter(|total| *total > 0) {
        Some(total) => Some(format!(
            "{}% · {} of {}",
            transfer.progress_percent().unwrap_or(0),
            format_size(transferred),
            format_size(total)
        )),
        None if transferred > 0 => Some(format!("{} transferred", format_size(transferred))),
        None => None,
    }
}

pub(super) fn cancellable(transfer: &backend::TransferSnapshot) -> bool {
    if transfer.backend.0 != "quickshare" {
        return false;
    }
    matches!(
        transfer.state,
        backend::TransferState::AwaitingApproval
            | backend::TransferState::Queued
            | backend::TransferState::InProgress
    )
}

pub(super) fn render_transfer_activity(
    group: &adw::PreferencesGroup,
    rows: &GroupRows,
    transfers: &[backend::TransferSnapshot],
    cancel_callback: &CancelCallback,
) {
    clear_group(group, rows);
    if transfers.is_empty() {
        add_row(
            group,
            rows,
            &adw::ActionRow::builder()
                .title("No transfer activity yet")
                .subtitle("Progress and outcomes appear here when a backend reports them.")
                .build(),
        );
        return;
    }

    for transfer in transfers {
        let state = transfer_description(&transfer.backend, &transfer.direction, &transfer.state);
        let direction = match &transfer.direction {
            backend::TransferDirection::Outgoing => "Outgoing",
            backend::TransferDirection::Incoming => "Incoming",
        };
        let subtitle = match transfer_progress_summary(transfer) {
            Some(progress) => format!("{direction} · {state} · {progress}"),
            None => format!("{direction} · {state}"),
        };
        let row = adw::ActionRow::builder()
            .title(&transfer.device.name)
            .subtitle(&subtitle)
            .subtitle_lines(2)
            .css_classes(["viloja-transfer-row"])
            .build();
        if matches!(transfer.state, backend::TransferState::InProgress) {
            let spinner = gtk::Spinner::builder()
                .width_request(18)
                .height_request(18)
                .build();
            spinner.start();
            row.add_prefix(&spinner);
        } else {
            let icon = match &transfer.state {
                backend::TransferState::Completed => "emblem-ok-symbolic",
                backend::TransferState::Failed { .. } => "dialog-error-symbolic",
                backend::TransferState::Rejected => "dialog-warning-symbolic",
                backend::TransferState::Cancelled => "process-stop-symbolic",
                backend::TransferState::AwaitingApproval => "mail-unread-symbolic",
                backend::TransferState::Queued => "document-send-symbolic",
                backend::TransferState::InProgress => unreachable!(),
            };
            row.add_prefix(&gtk::Image::from_icon_name(icon));
        }
        if cancellable(transfer) {
            let cancel = gtk::Button::with_label("Cancel");
            cancel.add_css_class("flat");
            let callback = cancel_callback.clone();
            let backend_id = transfer.backend.clone();
            let transfer_id = transfer.id.clone();
            cancel.connect_clicked(move |button| {
                button.set_sensitive(false);
                if let Some(callback) = callback.borrow().as_ref() {
                    callback(backend_id.clone(), transfer_id.clone());
                }
            });
            row.add_suffix(&cancel);
        }
        if let Some(percent) = transfer.progress_percent() {
            let progress = gtk::ProgressBar::builder()
                .fraction(f64::from(percent) / 100.0)
                .width_request(112)
                .valign(gtk::Align::Center)
                .build();
            progress.set_show_text(true);
            progress.set_text(Some(&format!("{percent}%")));
            if let Some(summary) = transfer_progress_summary(transfer) {
                progress.set_tooltip_text(Some(&summary));
            }
            row.add_suffix(&progress);
        }
        add_row(group, rows, &row);
    }
}

/// Insert or refresh a pending request without changing its original arrival
/// position. Duplicate backend events must not move an older request behind newer
/// requests in the approval queue.
pub(super) fn upsert_incoming_request(
    requests: &mut Vec<backend::IncomingTransfer>,
    request: backend::IncomingTransfer,
) -> bool {
    if let Some(existing) = requests.iter_mut().find(|item| item.id == request.id) {
        *existing = request;
        false
    } else {
        requests.push(request);
        true
    }
}

pub(super) fn render_incoming_requests(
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
            "File names unavailable".to_string()
        } else {
            request.file_names.join(", ")
        };
        let file_count = request.file_names.len();
        let file_noun = if file_count == 1 { "file" } else { "files" };
        let size = request
            .total_bytes
            .map(format_size)
            .unwrap_or_else(|| "size unavailable".to_string());
        let backend_name = if request.device.backend.0 == "quickshare" {
            "Quick Share"
        } else if request.device.backend.0 == "valent" {
            "Valent"
        } else {
            request.device.backend.0.as_str()
        };
        let row = adw::ActionRow::builder()
            .title(&request.device.name)
            .subtitle(&format!(
                "{backend_name} · {file_count} {file_noun} · {size}\n{files}"
            ))
            .subtitle_lines(3)
            .build();
        row.add_prefix(&gtk::Image::from_icon_name("mail-inbox-symbolic"));
        let backend_id = request.device.backend.clone();
        let transfer_id = request.id.clone();
        let accept = gtk::Button::builder()
            .label("Accept")
            .css_classes(["suggested-action"])
            .build();
        let reject = gtk::Button::builder()
            .label("Reject")
            .css_classes(["destructive-action"])
            .build();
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
        row.add_suffix(&accept);
        row.add_suffix(&reject);
        add_row(group, rows, &row);
    }
}

pub(super) fn clear_list_box(list: &gtk::ListBox, rows: &FlowRows) {
    for widget in rows.borrow_mut().drain(..) {
        list.remove(&widget);
    }
}

pub(super) fn tail_lines(text: &str, limit: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        return "No diagnostic entries.".to_string();
    }
    let start = lines.len().saturating_sub(limit);
    lines[start..].join("\n")
}

pub(super) fn device_type_label(device_type: backend::DeviceType) -> &'static str {
    match device_type {
        backend::DeviceType::Phone => "Phone",
        backend::DeviceType::Tablet => "Tablet",
        backend::DeviceType::Computer => "Computer",
        backend::DeviceType::Unknown => "Device",
    }
}

pub(super) fn device_icon_name(device_type: backend::DeviceType) -> &'static str {
    match device_type {
        backend::DeviceType::Phone => "phone-symbolic",
        backend::DeviceType::Tablet => "computer-tablet-symbolic",
        backend::DeviceType::Computer => "computer-symbolic",
        backend::DeviceType::Unknown => "computer-symbolic",
    }
}

pub(in crate::ui) fn page_heading(title: &str, description: &str) -> gtk::Box {
    let heading = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .build();
    heading.append(
        &gtk::Label::builder()
            .label(title)
            .css_classes(["title-1"])
            .xalign(0.0)
            .wrap(true)
            .build(),
    );
    heading.append(
        &gtk::Label::builder()
            .label(description)
            .css_classes(["dim-label", "viloja-help-text"])
            .xalign(0.0)
            .wrap(true)
            .build(),
    );
    heading
}

pub(super) fn make_content_page(title: &str, description: &str) -> (gtk::ScrolledWindow, gtk::Box) {
    let page = gtk::ScrolledWindow::builder()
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
    content.append(&page_heading(title, description));
    clamp.set_child(Some(&content));
    page.set_child(Some(&clamp));
    (page, content)
}

pub(super) fn selected_files_summary(files: &[PathBuf]) -> String {
    let count = files.len();
    if count == 0 {
        return "No files selected yet".to_string();
    }

    let total_size = files.iter().try_fold(0u64, |total, path| {
        let size = std::fs::metadata(path).ok()?.len();
        Some(total.saturating_add(size))
    });
    let noun = if count == 1 { "file" } else { "files" };

    match total_size {
        Some(bytes) => format!("{count} {noun} · {}", format_size(bytes)),
        None => format!("{count} {noun} · total size unavailable"),
    }
}

pub(super) fn format_size(bytes: u64) -> String {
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

pub(super) fn redraw_device_views(
    devices: &HashMap<backend::DeviceId, backend::Device>,
    registry: &backend::BackendRegistry,
    nearby_flow: &gtk::ListBox,
    nearby_rows: &FlowRows,
    nearby_empty_state: &adw::StatusPage,
    selected: &SelectedDevice,
    nearby_callback: &Rc<RefCell<Option<Box<dyn Fn(DeviceSelection)>>>>,
    send_flow: &gtk::ListBox,
    send_rows: &FlowRows,
    files: &Rc<RefCell<Vec<PathBuf>>>,
    transfers: &[backend::TransferSnapshot],
    send_callback: &Rc<RefCell<Option<Box<dyn Fn(DeviceSelection)>>>>,
) {
    render_nearby_devices(
        nearby_flow,
        nearby_rows,
        nearby_empty_state,
        devices,
        registry,
        selected,
        nearby_callback,
    );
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

/// Reachable devices are more useful as the first choices in the Nearby view.
pub(super) fn sorted_nearby_devices(
    devices: &HashMap<backend::DeviceId, backend::Device>,
) -> Vec<backend::Device> {
    let mut entries: Vec<backend::Device> = devices.values().cloned().collect();
    entries.sort_by_key(|device| (!device.reachable, device.name.to_lowercase()));
    entries
}

pub(in crate::ui) fn render_nearby_devices(
    list: &gtk::ListBox,
    rows: &FlowRows,
    empty_state: &adw::StatusPage,
    devices: &HashMap<backend::DeviceId, backend::Device>,
    registry: &backend::BackendRegistry,
    selected: &SelectedDevice,
    callback: &Rc<RefCell<Option<Box<dyn Fn(DeviceSelection)>>>>,
) {
    clear_list_box(list, rows);
    let current_selection = selected.borrow().clone();
    let entries = sorted_nearby_devices(devices);
    empty_state.set_visible(entries.is_empty());
    list.set_visible(!entries.is_empty());
    if entries.is_empty() {
        return;
    }
    for device in entries {
        let backend_name = backend_display_name(registry, &device.backend);
        let row = adw::ActionRow::builder()
            .title(&device.name)
            .subtitle(&format!(
                "{} · {backend_name} · {}",
                device_type_label(device.device_type),
                connection_label(&device)
            ))
            .activatable(true)
            .css_classes(["viloja-device-row"])
            .build();
        let icon = gtk::Box::builder()
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .css_classes(["viloja-device-icon"])
            .build();
        icon.append(
            &gtk::Image::builder()
                .icon_name(device_icon_name(device.device_type))
                .pixel_size(24)
                .build(),
        );
        row.add_prefix(&icon);
        row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
        let selection = DeviceSelection {
            backend: device.backend.clone(),
            device: device.id.clone(),
        };
        if current_selection.as_ref().is_some_and(|current| {
            current.device == selection.device && current.backend == selection.backend
        }) {
            row.add_css_class("viloja-device-row-selected");
        }
        let callback = callback.clone();
        let list_for_selection = list.clone();
        let row_for_selection = row.clone();
        row.connect_activated(move |_| {
            if let Some(open) = callback.borrow().as_ref() {
                open(selection.clone());
            }
            let mut sibling = list_for_selection.first_child();
            while let Some(widget) = sibling {
                widget.remove_css_class("viloja-device-row-selected");
                sibling = widget.next_sibling();
            }
            row_for_selection.add_css_class("viloja-device-row-selected");
        });
        list.append(&row);
        rows.borrow_mut().push(row.upcast());
    }
}

pub(super) fn render_send_devices(
    list: &gtk::ListBox,
    rows: &FlowRows,
    devices: &HashMap<backend::DeviceId, backend::Device>,
    registry: &backend::BackendRegistry,
    _files: &Rc<RefCell<Vec<PathBuf>>>,
    transfers: &[backend::TransferSnapshot],
    callback: &Rc<RefCell<Option<Box<dyn Fn(DeviceSelection)>>>>,
) {
    clear_list_box(list, rows);
    let mut entries: Vec<backend::Device> = devices.values().cloned().collect();
    entries.sort_by_key(|device| device.name.to_lowercase());
    if entries.is_empty() {
        let row = adw::ActionRow::builder()
            .title("No destination available")
            .subtitle("Nearby devices will appear here when discovery finds them.")
            .build();
        list.append(&row);
        rows.borrow_mut().push(row.upcast());
        return;
    }

    for device in entries {
        let backend_name = backend_display_name(registry, &device.backend);
        let state = transfers
            .iter()
            .find(|transfer| transfer.device.id == device.id)
            .map(|transfer| match transfer.progress_percent() {
                Some(percent) => format!(
                    "{} · {percent}%",
                    transfer_description(&transfer.backend, &transfer.direction, &transfer.state)
                ),
                None => {
                    transfer_description(&transfer.backend, &transfer.direction, &transfer.state)
                }
            })
            .unwrap_or_else(|| connection_label(&device).to_string());
        let row = adw::ActionRow::builder()
            .title(&device.name)
            .subtitle(&format!("{backend_name} · {state}"))
            .activatable(true)
            .build();
        let icon = gtk::Box::builder()
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .css_classes(["viloja-device-icon"])
            .build();
        icon.append(
            &gtk::Image::builder()
                .icon_name(device_icon_name(device.device_type))
                .pixel_size(24)
                .build(),
        );
        row.add_prefix(&icon);
        row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));

        let selection = DeviceSelection {
            backend: device.backend.clone(),
            device: device.id.clone(),
        };
        let callback = callback.clone();
        row.connect_activated(move |_| {
            if let Some(send) = callback.borrow().as_ref() {
                send(selection.clone());
            }
        });
        list.append(&row);
        rows.borrow_mut().push(row.upcast());
    }
}

pub(super) fn upsert_transfer(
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

pub(super) fn transfer_state_label(state: &backend::TransferState) -> &'static str {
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

pub(super) fn transfer_state_description(state: &backend::TransferState) -> String {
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

pub(super) fn transfer_is_retryable(state: &backend::TransferState) -> bool {
    matches!(
        state,
        backend::TransferState::Failed {
            retryable: true,
            ..
        }
    )
}

pub(super) fn transfer_description(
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

pub(super) fn connection_label(device: &backend::Device) -> &'static str {
    match device.pairing_state {
        backend::PairingState::IncomingRequest => "Incoming pairing request",
        backend::PairingState::OutgoingRequest => "Outgoing pairing request",
        backend::PairingState::Paired if device.reachable => "Connected",
        backend::PairingState::Paired => "Paired · offline",
        backend::PairingState::Unpaired => "Not connected",
    }
}

pub(super) fn backend_display_name(
    registry: &backend::BackendRegistry,
    id: &backend::BackendId,
) -> String {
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
pub(super) fn refresh_destination_choices(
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

pub(super) fn render_device_list(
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

pub(super) fn stop_backends(backends: BackendSlots, locks: BackendLocks) {
    let count = backends.borrow().len();
    for index in 0..count {
        let backends = backends.clone();
        let locks = locks.clone();
        glib::MainContext::default().spawn_local(async move {
            let _guard = locks[index].lock().await;
            let adapter = backends.borrow_mut()[index].take();
            if let Some(mut adapter) = adapter {
                let _ = adapter.stop().await;
                backends.borrow_mut()[index] = Some(adapter);
            }
        });
    }
}

/// Restart discovery while holding the same per-backend gate used by transfers.
pub(super) fn restart_backends(
    backends: BackendSlots,
    locks: BackendLocks,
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
        let backends = backends.clone();
        let locks = locks.clone();
        let events = events.clone();
        let button = refresh_button.clone();
        let pending = pending.clone();
        glib::MainContext::default().spawn_local(async move {
            let _guard = locks[index].lock().await;
            let adapter = backends.borrow_mut()[index].take();
            if let Some(mut adapter) = adapter {
                let stop_result = adapter.stop().await;
                let start_result = adapter.start(events).await;
                backends.borrow_mut()[index] = Some(adapter);
                if stop_result.is_err() || start_result.is_err() {
                    diagnostics::record(
                        DiagnosticLevel::Error,
                        DiagnosticEvent::BackendDiscoveryFailed,
                    );
                }
            }
            *pending.borrow_mut() -= 1;
            if *pending.borrow() == 0 {
                button.set_sensitive(true);
            }
        });
    }
}

pub(super) fn start_backends(
    backends: BackendSlots,
    locks: BackendLocks,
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
        let backends = backends.clone();
        let locks = locks.clone();
        let events = events.clone();
        let button = refresh_button.clone();
        let pending = pending.clone();
        glib::MainContext::default().spawn_local(async move {
            let _guard = locks[index].lock().await;
            let adapter = backends.borrow_mut()[index].take();
            if let Some(mut adapter) = adapter {
                let result = adapter.start(events).await;
                backends.borrow_mut()[index] = Some(adapter);
                if result.is_err() {
                    diagnostics::record(
                        DiagnosticLevel::Error,
                        DiagnosticEvent::BackendDiscoveryFailed,
                    );
                }
            }
            *pending.borrow_mut() -= 1;
            if *pending.borrow() == 0 {
                button.set_sensitive(true);
            }
        });
    }
}

pub(super) fn make_page(title: &str, description: &str) -> adw::PreferencesPage {
    adw::PreferencesPage::builder()
        .title(title)
        .description(description)
        .build()
}

pub(super) fn make_card(title: &str, body: &str) -> adw::PreferencesGroup {
    adw::PreferencesGroup::builder()
        .title(title)
        .description(body)
        .build()
}

pub(super) const VALENT_LIMITATIONS_SUMMARY: &str =
    "Experimental backend: one device verified. No receiving, progress, or cancellation.";
pub(super) const VALENT_LIMITATIONS: &str = "Device discovery and pairing: experimental session-D-Bus integration, verified with one paired Android device. Sending files: experimental via Valent's verified share.uris action; progress and completion are not exposed by this interface, so confirm delivery on the receiving device. Receiving files, cancellation, transfer history, and router-free/hotspot/Wi-Fi Direct/Bluetooth transfers: not implemented or not verified; no support is claimed.";

pub(super) fn backend_limitations_card() -> adw::PreferencesGroup {
    make_card("Experimental backend", VALENT_LIMITATIONS_SUMMARY)
}

pub(super) fn backend_limitations_details() -> adw::PreferencesGroup {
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

pub(super) fn backend_availability_label(state: &backend::BackendState) -> &'static str {
    match state {
        backend::BackendState::Unavailable { .. } => "unavailable",
        backend::BackendState::Stopped => "stopped",
        backend::BackendState::Starting => "starting",
        backend::BackendState::Running => "available",
        backend::BackendState::Stopping => "stopping",
        backend::BackendState::Failed { .. } => "failed",
    }
}

pub(super) fn backend_capability_summary(snapshot: &backend::BackendSnapshot) -> String {
    let capabilities = snapshot.capabilities;
    let supported = [
        capabilities.discovery,
        capabilities.pairing,
        capabilities.send_files,
        capabilities.receive_files,
        capabilities.cancel_outgoing,
        capabilities.cancel_incoming,
        capabilities.router_free_transfer,
    ]
    .into_iter()
    .filter(|supported| *supported)
    .count();
    let noun = if supported == 1 {
        "capability"
    } else {
        "capabilities"
    };
    format!(
        "{} · {supported} {noun} reported",
        backend_availability_label(&snapshot.state)
    )
}

pub(super) fn backend_capabilities_text(snapshot: &backend::BackendSnapshot) -> String {
    let availability = backend_availability_label(&snapshot.state);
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

pub(super) fn backend_capabilities_row(snapshot: &backend::BackendSnapshot) -> adw::ExpanderRow {
    let capabilities = snapshot.capabilities;
    let row = adw::ExpanderRow::builder()
        .title(&snapshot.display_name)
        .subtitle(backend_capability_summary(snapshot))
        .build();

    let details = [
        (
            "Discovery",
            if capabilities.discovery {
                "Experimental"
            } else {
                "Unavailable"
            },
        ),
        (
            "Pairing",
            if capabilities.pairing {
                "Available"
            } else {
                "Unavailable in Viloja"
            },
        ),
        (
            "Send files",
            if capabilities.send_files {
                "Available"
            } else {
                "Unavailable"
            },
        ),
        (
            "Receive files",
            if capabilities.receive_files {
                "Available"
            } else {
                "Unavailable"
            },
        ),
        (
            "Cancel outgoing transfers",
            if capabilities.cancel_outgoing {
                "Available"
            } else {
                "Unavailable"
            },
        ),
        (
            "Cancel incoming transfers",
            if capabilities.cancel_incoming {
                "Available"
            } else {
                "Unavailable"
            },
        ),
        (
            "Router-free transfer",
            if capabilities.router_free_transfer {
                "Available"
            } else {
                "Not reported by this backend"
            },
        ),
    ];

    row.add_row(
        &adw::ActionRow::builder()
            .title("Service status")
            .subtitle(backend_availability_label(&snapshot.state))
            .build(),
    );
    for (title, value) in details {
        row.add_row(
            &adw::ActionRow::builder()
                .title(title)
                .subtitle(value)
                .build(),
        );
    }
    row
}

pub(super) fn render_backend_capabilities(
    container: &adw::PreferencesGroup,
    rows: &GroupRows,
    registry: &backend::BackendRegistry,
) {
    clear_group(container, rows);
    for snapshot in registry.snapshots() {
        add_row(container, rows, &backend_capabilities_row(&snapshot));
    }
}
