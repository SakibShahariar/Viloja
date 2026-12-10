//! Quick Share adapter built on the runtime-verified rquickshare public API.
//!
//! The library runs on its own Tokio thread because it is a Tokio service;
//! Viloja consumes results through the shared `SharingBackend` event channel on
//! the GTK main context. Only the verified outbound send path is exposed.
//! Inbound reception and cancellation stay unsupported until the UI has an
//! approval flow and the library's partial-file bug is fixed upstream.

use gio::prelude::SettingsExt;
use std::collections::{HashMap, VecDeque};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use rqs_lib::channel::{ChannelAction, ChannelDirection, ChannelMessage, TransferType};
use rqs_lib::{
    DeviceType as RemoteDeviceType, EndpointInfo, OutboundPayload, SendInfo, State as RemoteState,
    Visibility, RQS,
};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::sync::{broadcast, oneshot};

use crate::backend::{
    BackendCapabilities, BackendError, BackendErrorKind, BackendEvent, BackendFuture, BackendId,
    BackendSnapshot, BackendState, Device, DeviceId, DeviceType, IncomingDecision,
    IncomingTransfer, PairingState, SendRequest, SharingBackend, TransferDirection, TransferId,
    TransferSnapshot, TransferState,
};

pub(crate) const BACKEND_ID: &str = "quickshare";

enum Command {
    Send {
        request: SendInfo,
        transfer_id: String,
    },
    Decide {
        remote_id: String,
        local_id: String,
        decision: IncomingDecision,
    },
    Cancel {
        remote_id: String,
        local_id: String,
        device: Device,
        direction: TransferDirection,
    },
    Stop(oneshot::Sender<()>),
}

#[derive(Clone)]
struct OutgoingTransfer {
    id: String,
    device: Device,
}

#[derive(Clone, Default)]
struct IncomingMeta {
    device: Option<Device>,
    destination: Option<PathBuf>,
    partial_files: Vec<String>,
    total_bytes: Option<u64>,
    accepted: bool,
    finished: bool,
}

const MAX_INCOMING_FILES: usize = 256;
const MAX_INCOMING_BYTES: u64 = 1 << 40;
const MAX_FILE_NAME_BYTES: usize = 255;

fn safe_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_FILE_NAME_BYTES
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains('\\')
        && !name.chars().any(|character| character.is_control())
}

fn incoming_request_is_safe(files: &[String], total_bytes: u64) -> bool {
    !files.is_empty()
        && files.len() <= MAX_INCOMING_FILES
        && total_bytes <= MAX_INCOMING_BYTES
        && files.iter().all(|name| safe_file_name(name))
}

fn prepare_download_directory(path: &Path) -> Result<(), std::io::Error> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match std::fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "Quick Share download path is not a real directory",
                ));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let mut builder = std::fs::DirBuilder::new();
            builder.mode(0o700);
            match builder.create(path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(error) => return Err(error),
    }

    let metadata = std::fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Quick Share download path is not a real directory",
        ));
    }
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
    Ok(())
}

fn cleanup_partial_files(root: &Path, meta: &IncomingMeta) -> Result<(), std::io::Error> {
    if !meta.accepted {
        return Ok(());
    }
    let Some(destination) = meta.destination.as_deref() else {
        return Ok(());
    };
    if destination != root {
        return Ok(());
    }
    for name in &meta.partial_files {
        if !safe_file_name(name) {
            continue;
        }
        let path = destination.join(name);
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_file() => std::fs::remove_file(path)?,
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn pop_outgoing_transfer(
    transfers: &Arc<Mutex<HashMap<String, VecDeque<OutgoingTransfer>>>>,
    remote_id: &str,
) -> Option<OutgoingTransfer> {
    let mut transfers = transfers.lock().expect("outgoing transfer lock poisoned");
    let (transfer, empty) = {
        let queue = transfers.get_mut(remote_id)?;
        let transfer = queue.pop_front();
        (transfer, queue.is_empty())
    };
    if empty {
        transfers.remove(remote_id);
    }
    transfer
}

fn remove_outgoing_transfer(
    transfers: &Arc<Mutex<HashMap<String, VecDeque<OutgoingTransfer>>>>,
    remote_id: &str,
    transfer_id: &str,
) -> Option<OutgoingTransfer> {
    let mut transfers = transfers.lock().expect("outgoing transfer lock poisoned");
    let (transfer, empty) = {
        let queue = transfers.get_mut(remote_id)?;
        let position = queue.iter().position(|item| item.id == transfer_id);
        let transfer = position.and_then(|index| queue.remove(index));
        (transfer, queue.is_empty())
    };
    if empty {
        transfers.remove(remote_id);
    }
    transfer
}

pub(crate) fn backend_snapshot(state: BackendState) -> BackendSnapshot {
    BackendSnapshot {
        id: BackendId(BACKEND_ID.into()),
        display_name: "Quick Share".into(),
        state,
        capabilities: BackendCapabilities {
            discovery: true,
            send_files: true,
            receive_files: true,
            cancel_outgoing: true,
            cancel_incoming: true,
            pairing: false,
            router_free_transfer: false,
        },
    }
}

fn to_device(endpoint: &EndpointInfo) -> Device {
    let device_type = match endpoint.rtype {
        Some(RemoteDeviceType::Phone) => DeviceType::Phone,
        Some(RemoteDeviceType::Tablet) => DeviceType::Tablet,
        Some(RemoteDeviceType::Laptop) => DeviceType::Computer,
        Some(RemoteDeviceType::Unknown) | None => DeviceType::Unknown,
    };
    Device {
        id: DeviceId(endpoint.id.clone()),
        backend: BackendId(BACKEND_ID.into()),
        name: endpoint
            .name
            .clone()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| {
                endpoint
                    .ip
                    .clone()
                    .map(|ip| format!("Quick Share device ({ip})"))
                    .unwrap_or_else(|| "Nearby device".into())
            }),
        device_type,
        pairing_state: PairingState::Paired,
        paired: true,
        reachable: endpoint.present.unwrap_or(true),
    }
}

fn endpoint_for_message(
    endpoints: &HashMap<String, EndpointInfo>,
    message_id: &str,
) -> Option<EndpointInfo> {
    if let Some(endpoint) = endpoints.get(message_id) {
        return Some(endpoint.clone());
    }
    let ip = message_id
        .parse::<std::net::SocketAddr>()
        .map(|address| address.ip().to_string())
        .unwrap_or_else(|_| {
            message_id
                .split(':')
                .next()
                .unwrap_or(message_id)
                .to_owned()
        });
    endpoints
        .values()
        .find(|endpoint| endpoint.ip.as_deref() == Some(ip.as_str()))
        .cloned()
}

fn download_directory_for_home(home: Option<PathBuf>) -> PathBuf {
    home.filter(|path| path.is_absolute())
        .map(|home| home.join("Downloads").join("Viloja"))
        .unwrap_or_else(|| std::env::temp_dir().join("viloja-quickshare-downloads"))
}

static DOWNLOAD_DIR: std::sync::OnceLock<Mutex<PathBuf>> = std::sync::OnceLock::new();

pub(crate) fn default_download_directory() -> PathBuf {
    download_directory_for_home(std::env::var_os("HOME").map(PathBuf::from))
}

pub(crate) fn download_directory() -> PathBuf {
    DOWNLOAD_DIR
        .get()
        .map(|path| {
            path.lock()
                .expect("download directory lock poisoned")
                .clone()
        })
        .unwrap_or_else(default_download_directory)
}

/// Load the persisted download folder at startup. Empty or invalid stored
/// values fall back to the default without failing application startup.
pub(crate) fn initialize_download_directory_from_settings() -> Result<(), std::io::Error> {
    let settings = gio::Settings::new("io.github.SakibShahariar.Viloja");
    let stored = settings.string("download-folder");
    let stored = stored.trim();
    if stored.is_empty() {
        return Ok(());
    }
    let path = PathBuf::from(stored);
    match set_download_directory(path) {
        Ok(()) => Ok(()),
        Err(_) => Ok(()),
    }
}

pub(crate) fn persist_download_directory(path: &Path) -> Result<(), std::io::Error> {
    let settings = gio::Settings::new("io.github.SakibShahariar.Viloja");
    let value = path.to_string_lossy();
    if settings.set_string("download-folder", &value).is_ok() {
        Ok(())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "could not persist download folder",
        ))
    }
}

/// Set and persist the inbound download folder for the Quick Share adapter.
/// The adapter must be restarted for the new path to take effect.
pub(crate) fn set_download_directory(path: PathBuf) -> Result<(), std::io::Error> {
    let path = if path.is_absolute() {
        path
    } else {
        std::env::current_dir()?.join(path)
    };
    prepare_download_directory(&path)?;
    let slot = DOWNLOAD_DIR.get_or_init(|| {
        Mutex::new(download_directory_for_home(
            std::env::var_os("HOME").map(PathBuf::from),
        ))
    });
    *slot.lock().expect("download directory lock poisoned") = path.clone();
    // Persist best-effort here; the Settings caller surfaces persistence errors
    // through its own explicit persist call before restarting backends.
    let _ = persist_download_directory(&path);
    Ok(())
}

fn publish_state(
    state: &Arc<Mutex<BackendState>>,
    events: &std::sync::mpsc::Sender<BackendEvent>,
    next: BackendState,
) {
    *state.lock().expect("backend state lock poisoned") = next.clone();
    let _ = events.send(BackendEvent::StateChanged(next));
    let _ = events.send(BackendEvent::BackendSnapshotChanged(backend_snapshot(
        state.lock().expect("backend state lock poisoned").clone(),
    )));
}

fn transfer_state(remote: &RemoteState) -> Option<TransferState> {
    match remote {
        RemoteState::WaitingForUserConsent => Some(TransferState::AwaitingApproval),
        RemoteState::SendingFiles | RemoteState::ReceivingFiles => Some(TransferState::InProgress),
        RemoteState::Finished => Some(TransferState::Completed),
        RemoteState::Rejected => Some(TransferState::Rejected),
        RemoteState::Cancelled => Some(TransferState::Cancelled),
        RemoteState::Disconnected => Some(TransferState::Failed {
            reason: "Peer disconnected".into(),
            retryable: true,
        }),
        _ => None,
    }
}

fn runtime_loop(
    download_dir: PathBuf,
    endpoints: Arc<Mutex<HashMap<String, EndpointInfo>>>,
    outgoing_transfers: Arc<Mutex<HashMap<String, VecDeque<OutgoingTransfer>>>>,
    incoming_transfer_ids: Arc<Mutex<HashMap<String, String>>>,
    incoming_meta: Arc<Mutex<HashMap<String, IncomingMeta>>>,
    state: Arc<Mutex<BackendState>>,
    events: std::sync::mpsc::Sender<BackendEvent>,
    mut commands: UnboundedReceiver<Command>,
) {
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(_) => {
            publish_state(
                &state,
                &events,
                BackendState::Failed {
                    reason: "Tokio runtime unavailable".into(),
                },
            );
            return;
        }
    };

    runtime.block_on(async move {
        let mut service = RQS::new(Visibility::Visible, None, Some(download_dir.clone()));
        let mut messages = service.message_sender.subscribe();
        let (sender, _ble) = match service.run().await {
            Ok(parts) => parts,
            Err(error) => {
                publish_state(
                    &state,
                    &events,
                    BackendState::Failed {
                        reason: error.to_string(),
                    },
                );
                return;
            }
        };

        let (discovery_sender, mut discovery_receiver) = broadcast::channel::<EndpointInfo>(32);
        if let Err(error) = service.discovery(discovery_sender) {
            publish_state(
                &state,
                &events,
                BackendState::Failed {
                    reason: error.to_string(),
                },
            );
            service.stop().await;
            return;
        }
        publish_state(&state, &events, BackendState::Running);

        let mut next_incoming_transfer_id = 1_u64;
        let mut stop_ack = None;

        loop {
            tokio::select! {
                discovered = discovery_receiver.recv() => {
                    match discovered {
                        Ok(endpoint) if endpoint.present != Some(false) => {
                            let device = to_device(&endpoint);
                            let previous = endpoints
                                .lock()
                                .expect("endpoint lock poisoned")
                                .insert(endpoint.id.clone(), endpoint);
                            let event = if previous.is_some() {
                                BackendEvent::DeviceUpdated(device)
                            } else {
                                BackendEvent::DeviceDiscovered(device)
                            };
                            let _ = events.send(event);
                        }
                        Ok(endpoint) => {
                            let removed = endpoints
                                .lock()
                                .expect("endpoint lock poisoned")
                                .remove(&endpoint.id);
                            if let Some(removed) = removed {
                                let device = to_device(&removed);
                                let _ = events.send(BackendEvent::DeviceLost(device.id.clone()));
                                let pending = outgoing_transfers
                                    .lock()
                                    .expect("outgoing transfer lock poisoned")
                                    .remove(&endpoint.id)
                                    .unwrap_or_default();
                                for transfer in pending {
                                    let _ = events.send(BackendEvent::TransferUpdated(TransferSnapshot {
                                        id: TransferId(transfer.id),
                                        backend: BackendId(BACKEND_ID.into()),
                                        device: transfer.device,
                                        direction: TransferDirection::Outgoing,
                                        state: TransferState::Failed {
                                            reason: "Peer disconnected".into(),
                                            retryable: true,
                                        },
                                        bytes_transferred: 0,
                                        total_bytes: None,
                                    }));
                                }
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => {}
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
                message = messages.recv() => {
                    match message {
                        Ok(message) if message.direction == ChannelDirection::LibToFront => {
                            let is_inbound = message.rtype == Some(TransferType::Inbound);
                            let waiting = message.state == Some(RemoteState::WaitingForUserConsent);

                            if is_inbound && waiting {
                                let remote_id = message.id.clone();
                                let local_id = format!("quickshare-incoming-{next_incoming_transfer_id}");
                                next_incoming_transfer_id = next_incoming_transfer_id.saturating_add(1);

                                let meta = message.meta.as_ref();
                                let device = endpoint_for_message(
                                    &endpoints.lock().expect("endpoint lock poisoned"),
                                    &remote_id,
                                ).map(|endpoint| to_device(&endpoint));

                                if let (Some(meta), Some(device)) = (meta, device) {
                                    let files = meta.files.clone().unwrap_or_default();
                                    if !incoming_request_is_safe(&files, meta.total_bytes) {
                                        let _ = service.message_sender.send(ChannelMessage {
                                            id: remote_id,
                                            direction: ChannelDirection::FrontToLib,
                                            action: Some(ChannelAction::RejectTransfer),
                                            state: None,
                                            meta: None,
                                            rtype: None,
                                        });
                                        let _ = events.send(BackendEvent::TransferUpdated(TransferSnapshot {
                                            id: TransferId(local_id),
                                            backend: BackendId(BACKEND_ID.into()),
                                            device,
                                            direction: TransferDirection::Incoming,
                                            state: TransferState::Rejected,
                                            bytes_transferred: 0,
                                            total_bytes: Some(meta.total_bytes).filter(|total| *total > 0),
                                        }));
                                    } else {
                                        incoming_transfer_ids
                                            .lock()
                                            .expect("incoming transfer lock poisoned")
                                            .insert(remote_id.clone(), local_id.clone());
                                        incoming_meta
                                            .lock()
                                            .expect("incoming metadata lock poisoned")
                                            .insert(
                                                local_id.clone(),
                                                IncomingMeta {
                                                    device: Some(device.clone()),
                                                    destination: meta.destination.clone().map(PathBuf::from),
                                                    partial_files: meta.partial_files.clone().unwrap_or_default(),
                                                    total_bytes: Some(meta.total_bytes).filter(|total| *total > 0),
                                                    accepted: false,
                                                    finished: false,
                                                },
                                            );
                                        let total_bytes = Some(meta.total_bytes).filter(|total| *total > 0);
                                        let _ = events.send(BackendEvent::IncomingTransfer(IncomingTransfer {
                                            id: TransferId(local_id.clone()),
                                            device: device.clone(),
                                            file_names: files,
                                            total_bytes,
                                        }));
                                        let _ = events.send(BackendEvent::TransferUpdated(TransferSnapshot {
                                            id: TransferId(local_id),
                                            backend: BackendId(BACKEND_ID.into()),
                                            device,
                                            direction: TransferDirection::Incoming,
                                            state: TransferState::AwaitingApproval,
                                            bytes_transferred: 0,
                                            total_bytes,
                                        }));
                                    }
                                } else {
                                    let _ = service.message_sender.send(ChannelMessage {
                                        id: remote_id,
                                        direction: ChannelDirection::FrontToLib,
                                        action: Some(ChannelAction::RejectTransfer),
                                        state: None,
                                        meta: None,
                                        rtype: None,
                                    });
                                }
                                continue;
                            }

                            let local_transfer = if is_inbound {
                                let local_id = incoming_transfer_ids
                                    .lock()
                                    .expect("incoming transfer lock poisoned")
                                    .get(&message.id)
                                    .cloned();
                                local_id.and_then(|local_id| {
                                    let device = incoming_meta
                                        .lock()
                                        .expect("incoming metadata lock poisoned")
                                        .get(&local_id)
                                        .and_then(|meta| meta.device.clone());
                                    device.map(|device| (local_id, device))
                                })
                            } else if message.rtype == Some(TransferType::Outbound) {
                                outgoing_transfers
                                    .lock()
                                    .expect("outgoing transfer lock poisoned")
                                    .get(&message.id)
                                    .and_then(|queue| queue.front())
                                    .map(|transfer| (transfer.id.clone(), transfer.device.clone()))
                            } else {
                                None
                            };

                            if let (Some((local_id, device)), Some(remote_state)) =
                                (local_transfer, message.state.as_ref())
                            {
                                if let Some(state_value) = transfer_state(remote_state) {
                                    if is_inbound && *remote_state == RemoteState::ReceivingFiles {
                                        if let Some(meta) = incoming_meta
                                            .lock()
                                            .expect("incoming metadata lock poisoned")
                                            .get_mut(&local_id)
                                        {
                                            meta.accepted = true;
                                        }
                                    }

                                    let meta = message.meta.as_ref();
                                    let snapshot = TransferSnapshot {
                                        id: TransferId(local_id.clone()),
                                        backend: BackendId(BACKEND_ID.into()),
                                        device,
                                        direction: if is_inbound {
                                            TransferDirection::Incoming
                                        } else {
                                            TransferDirection::Outgoing
                                        },
                                        state: state_value,
                                        bytes_transferred: meta.map(|meta| meta.ack_bytes).unwrap_or(0),
                                        total_bytes: meta
                                            .map(|meta| meta.total_bytes)
                                            .filter(|total| *total > 0),
                                    };

                                    let terminal = matches!(
                                        snapshot.state,
                                        TransferState::Completed
                                            | TransferState::Rejected
                                            | TransferState::Cancelled
                                            | TransferState::Failed { .. }
                                    );
                                    if terminal {
                                        if is_inbound {
                                            let removed = incoming_meta
                                                .lock()
                                                .expect("incoming metadata lock poisoned")
                                                .remove(&local_id);
                                            if let Some(removed) = removed {
                                                if matches!(
                                                    snapshot.state,
                                                    TransferState::Cancelled | TransferState::Failed { .. }
                                                ) {
                                                    let _ = cleanup_partial_files(&download_dir, &removed);
                                                }
                                            }
                                            incoming_transfer_ids
                                                .lock()
                                                .expect("incoming transfer lock poisoned")
                                                .remove(&message.id);
                                        } else {
                                            let _ = pop_outgoing_transfer(&outgoing_transfers, &message.id);
                                        }
                                    }
                                    let _ = events.send(BackendEvent::TransferUpdated(snapshot));
                                }
                            }
                        }
                        Ok(_) => {}
                        Err(broadcast::error::RecvError::Lagged(_)) => {}
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
                command = commands.recv() => {
                    match command {
                        Some(Command::Send { request, transfer_id }) => {
                            let remote_id = request.id.clone();
                            let available = endpoints
                                .lock()
                                .expect("endpoint lock poisoned")
                                .contains_key(&remote_id);
                            if !available {
                                if let Some(transfer) = remove_outgoing_transfer(
                                    &outgoing_transfers,
                                    &remote_id,
                                    &transfer_id,
                                ) {
                                    let _ = events.send(BackendEvent::TransferUpdated(TransferSnapshot {
                                        id: TransferId(transfer.id),
                                        backend: BackendId(BACKEND_ID.into()),
                                        device: transfer.device,
                                        direction: TransferDirection::Outgoing,
                                        state: TransferState::Failed {
                                            reason: "Device is no longer available".into(),
                                            retryable: true,
                                        },
                                        bytes_transferred: 0,
                                        total_bytes: None,
                                    }));
                                }
                            } else if sender.send(request).await.is_err() {
                                if let Some(transfer) = remove_outgoing_transfer(
                                    &outgoing_transfers,
                                    &remote_id,
                                    &transfer_id,
                                ) {
                                    let _ = events.send(BackendEvent::TransferUpdated(TransferSnapshot {
                                        id: TransferId(transfer.id),
                                        backend: BackendId(BACKEND_ID.into()),
                                        device: transfer.device,
                                        direction: TransferDirection::Outgoing,
                                        state: TransferState::Failed {
                                            reason: "Quick Share could not queue the send request".into(),
                                            retryable: true,
                                        },
                                        bytes_transferred: 0,
                                        total_bytes: None,
                                    }));
                                }
                            }
                        }
                        Some(Command::Decide { remote_id, local_id, decision }) => {
                            let action = match decision {
                                IncomingDecision::Accept => ChannelAction::AcceptTransfer,
                                IncomingDecision::Reject => ChannelAction::RejectTransfer,
                            };
                            if service.message_sender.send(ChannelMessage {
                                id: remote_id.clone(),
                                direction: ChannelDirection::FrontToLib,
                                action: Some(action),
                                state: None,
                                meta: None,
                                rtype: None,
                            }).is_err() {
                                let removed = incoming_meta
                                    .lock()
                                    .expect("incoming metadata lock poisoned")
                                    .remove(&local_id);
                                incoming_transfer_ids
                                    .lock()
                                    .expect("incoming transfer lock poisoned")
                                    .remove(&remote_id);
                                if let Some(removed) = removed {
                                    let _ = cleanup_partial_files(&download_dir, &removed);
                                    if let Some(device) = removed.device {
                                        let _ = events.send(BackendEvent::TransferUpdated(TransferSnapshot {
                                            id: TransferId(local_id),
                                            backend: BackendId(BACKEND_ID.into()),
                                            device,
                                            direction: TransferDirection::Incoming,
                                            state: TransferState::Failed {
                                                reason: "Quick Share could not submit the decision".into(),
                                                retryable: true,
                                            },
                                            bytes_transferred: 0,
                                            total_bytes: removed.total_bytes,
                                        }));
                                    }
                                }
                            }
                        }
                        Some(Command::Cancel {
                            remote_id,
                            local_id,
                            device,
                            direction,
                        }) => {
                            let failed = service.message_sender.send(ChannelMessage {
                                id: remote_id.clone(),
                                direction: ChannelDirection::FrontToLib,
                                action: Some(ChannelAction::CancelTransfer),
                                state: None,
                                meta: None,
                                rtype: None,
                            }).is_err();
                            let removed_meta = if direction == TransferDirection::Incoming {
                                incoming_transfer_ids
                                    .lock()
                                    .expect("incoming transfer lock poisoned")
                                    .remove(&remote_id);
                                incoming_meta
                                    .lock()
                                    .expect("incoming metadata lock poisoned")
                                    .remove(&local_id)
                            } else {
                                let _ = remove_outgoing_transfer(
                                    &outgoing_transfers,
                                    &remote_id,
                                    &local_id,
                                );
                                None
                            };
                            if let Some(meta) = removed_meta.as_ref() {
                                let _ = cleanup_partial_files(&download_dir, meta);
                            }
                            let _ = events.send(BackendEvent::TransferUpdated(TransferSnapshot {
                                id: TransferId(local_id),
                                backend: BackendId(BACKEND_ID.into()),
                                device,
                                direction,
                                state: if failed {
                                    TransferState::Failed {
                                        reason: "Quick Share could not cancel the transfer".into(),
                                        retryable: true,
                                    }
                                } else {
                                    TransferState::Cancelled
                                },
                                bytes_transferred: 0,
                                total_bytes: removed_meta
                                    .as_ref()
                                    .and_then(|meta| meta.total_bytes),
                            }));
                        }
                        Some(Command::Stop(ack)) => {
                            stop_ack = Some(ack);
                            break;
                        }
                        None => break,
                    }
                }
            }
        }

        service.stop().await;

        let pending_incoming = incoming_meta
            .lock()
            .expect("incoming metadata lock poisoned")
            .drain()
            .map(|(id, meta)| (id, meta))
            .collect::<Vec<_>>();
        for (id, meta) in pending_incoming {
            if meta.accepted {
                let _ = cleanup_partial_files(&download_dir, &meta);
            }
            if let Some(device) = meta.device {
                let state = if meta.accepted {
                    TransferState::Failed {
                        reason: "Quick Share stopped during reception".into(),
                        retryable: false,
                    }
                } else {
                    TransferState::Cancelled
                };
                let _ = events.send(BackendEvent::TransferUpdated(TransferSnapshot {
                    id: TransferId(id),
                    backend: BackendId(BACKEND_ID.into()),
                    device,
                    direction: TransferDirection::Incoming,
                    state,
                    bytes_transferred: 0,
                    total_bytes: meta.total_bytes,
                }));
            }
        }
        incoming_transfer_ids
            .lock()
            .expect("incoming transfer lock poisoned")
            .clear();

        let pending_outgoing = outgoing_transfers
            .lock()
            .expect("outgoing transfer lock poisoned")
            .drain()
            .flat_map(|(_, queue)| queue.into_iter())
            .collect::<Vec<_>>();
        for transfer in pending_outgoing {
            let _ = events.send(BackendEvent::TransferUpdated(TransferSnapshot {
                id: TransferId(transfer.id),
                backend: BackendId(BACKEND_ID.into()),
                device: transfer.device,
                direction: TransferDirection::Outgoing,
                state: TransferState::Failed {
                    reason: "Quick Share stopped before the transfer completed".into(),
                    retryable: false,
                },
                bytes_transferred: 0,
                total_bytes: None,
            }));
        }

        if let Some(ack) = stop_ack {
            let _ = ack.send(());
        }
        publish_state(&state, &events, BackendState::Stopped);
    });
}

pub(crate) struct QuickShareBackend {
    state: Arc<Mutex<BackendState>>,
    endpoints: Arc<Mutex<HashMap<String, EndpointInfo>>>,
    outgoing_transfers: Arc<Mutex<HashMap<String, VecDeque<OutgoingTransfer>>>>,
    incoming_transfer_ids: Arc<Mutex<HashMap<String, String>>>,
    incoming_meta: Arc<Mutex<HashMap<String, IncomingMeta>>>,
    commands: Option<UnboundedSender<Command>>,
    thread: Option<JoinHandle<()>>,
    next_transfer_id: u64,
}

impl QuickShareBackend {
    pub(crate) fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(BackendState::Stopped)),
            endpoints: Arc::new(Mutex::new(HashMap::new())),
            outgoing_transfers: Arc::new(Mutex::new(HashMap::new())),
            incoming_transfer_ids: Arc::new(Mutex::new(HashMap::new())),
            incoming_meta: Arc::new(Mutex::new(HashMap::new())),
            commands: None,
            thread: None,
            next_transfer_id: 1,
        }
    }

    fn unsupported(&self) -> BackendError {
        BackendError::new(
            self.id(),
            BackendErrorKind::Unsupported,
            "not implemented by the Quick Share adapter",
            false,
        )
    }
}

impl SharingBackend for QuickShareBackend {
    fn id(&self) -> BackendId {
        BackendId(BACKEND_ID.into())
    }

    fn snapshot(&self) -> BackendSnapshot {
        backend_snapshot(
            self.state
                .lock()
                .expect("backend state lock poisoned")
                .clone(),
        )
    }

    fn pair_device<'a>(
        &'a mut self,
        _device_id: &'a DeviceId,
    ) -> BackendFuture<'a, Result<(), BackendError>> {
        Box::pin(async move { Err(self.unsupported()) })
    }

    fn unpair_device<'a>(
        &'a mut self,
        _device_id: &'a DeviceId,
    ) -> BackendFuture<'a, Result<(), BackendError>> {
        Box::pin(async move { Err(self.unsupported()) })
    }

    fn start(
        &mut self,
        events: std::sync::mpsc::Sender<BackendEvent>,
    ) -> BackendFuture<'_, Result<(), BackendError>> {
        if self.commands.is_some() {
            return Box::pin(async { Ok(()) });
        }

        let download_dir = download_directory();
        if let Err(error) = prepare_download_directory(&download_dir) {
            return Box::pin(async move {
                Err(BackendError::new(
                    BackendId(BACKEND_ID.into()),
                    BackendErrorKind::PermissionDenied,
                    error.to_string(),
                    false,
                ))
            });
        }
        let (command_tx, command_rx) = mpsc::unbounded_channel();
        let endpoints = Arc::clone(&self.endpoints);
        let outgoing_transfers = Arc::clone(&self.outgoing_transfers);
        let incoming_transfer_ids = Arc::clone(&self.incoming_transfer_ids);
        let incoming_meta = Arc::clone(&self.incoming_meta);
        let state = Arc::clone(&self.state);
        let thread_events = events.clone();
        publish_state(&state, &events, BackendState::Starting);
        let thread = match std::thread::Builder::new()
            .name("viloja-quickshare".into())
            .spawn(move || {
                runtime_loop(
                    download_dir,
                    endpoints,
                    outgoing_transfers,
                    incoming_transfer_ids,
                    incoming_meta,
                    state,
                    thread_events,
                    command_rx,
                );
            }) {
            Ok(thread) => thread,
            Err(error) => {
                publish_state(
                    &self.state,
                    &events,
                    BackendState::Failed {
                        reason: "Quick Share worker could not start".into(),
                    },
                );
                return Box::pin(async move {
                    Err(BackendError::new(
                        BackendId(BACKEND_ID.into()),
                        BackendErrorKind::ServiceUnavailable,
                        error.to_string(),
                        true,
                    ))
                });
            }
        };
        self.commands = Some(command_tx);
        self.thread = Some(thread);

        Box::pin(async { Ok(()) })
    }

    fn stop(&mut self) -> BackendFuture<'_, Result<(), BackendError>> {
        let Some(commands) = self.commands.take() else {
            return Box::pin(async { Ok(()) });
        };
        let thread = self.thread.take();
        Box::pin(async move {
            let (ack_tx, ack_rx) = oneshot::channel();
            if commands.send(Command::Stop(ack_tx)).is_ok() {
                let _ = ack_rx.await;
            }
            if let Some(thread) = thread {
                thread.join().map_err(|_| {
                    BackendError::new(
                        BackendId(BACKEND_ID.into()),
                        BackendErrorKind::Unknown,
                        "Quick Share worker thread panicked",
                        false,
                    )
                })?;
            }
            Ok(())
        })
    }

    fn send_files(
        &mut self,
        request: SendRequest,
    ) -> BackendFuture<'_, Result<TransferId, BackendError>> {
        Box::pin(async move {
            let backend_id = self.id();
            if request.files.is_empty() {
                return Err(BackendError::new(
                    backend_id,
                    BackendErrorKind::InvalidRequest,
                    "empty file selection",
                    false,
                ));
            }
            for path in &request.files {
                let metadata = std::fs::metadata(path).map_err(|error| {
                    BackendError::new(
                        backend_id.clone(),
                        BackendErrorKind::PermissionDenied,
                        error.to_string(),
                        false,
                    )
                })?;
                if !metadata.is_file() {
                    return Err(BackendError::new(
                        backend_id.clone(),
                        BackendErrorKind::InvalidRequest,
                        "selection contains a non-file entry",
                        false,
                    ));
                }
            }

            let endpoint = {
                let endpoints = self.endpoints.lock().expect("endpoint lock poisoned");
                endpoints
                    .get(&request.device_id.0)
                    .cloned()
                    .ok_or_else(|| {
                        BackendError::new(
                            backend_id.clone(),
                            BackendErrorKind::DeviceUnavailable,
                            "device is no longer discovered",
                            true,
                        )
                    })?
            };
            let (Some(ip), Some(port)) = (endpoint.ip.clone(), endpoint.port.clone()) else {
                return Err(BackendError::new(
                    backend_id,
                    BackendErrorKind::DeviceUnavailable,
                    "device has no advertised address",
                    true,
                ));
            };
            let commands = self.commands.as_ref().ok_or_else(|| {
                BackendError::new(
                    backend_id.clone(),
                    BackendErrorKind::ServiceUnavailable,
                    "adapter is not running",
                    true,
                )
            })?;
            let files: Vec<String> = request
                .files
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect();
            let transfer_id = TransferId(format!("quickshare-send-{}", self.next_transfer_id));
            self.next_transfer_id += 1;
            let remote_id = endpoint.id.clone();
            self.outgoing_transfers
                .lock()
                .expect("outgoing transfer lock poisoned")
                .entry(remote_id.clone())
                .or_default()
                .push_back(OutgoingTransfer {
                    id: transfer_id.0.clone(),
                    device: to_device(&endpoint),
                });

            if commands
                .send(Command::Send {
                    request: SendInfo {
                        id: endpoint.id.clone(),
                        name: endpoint.name.clone().unwrap_or_else(|| "Unknown".into()),
                        addr: format!("{ip}:{port}"),
                        ob: OutboundPayload::Files(files),
                    },
                    transfer_id: transfer_id.0.clone(),
                })
                .is_err()
            {
                let _ =
                    remove_outgoing_transfer(&self.outgoing_transfers, &remote_id, &transfer_id.0);
                return Err(BackendError::new(
                    backend_id,
                    BackendErrorKind::ServiceUnavailable,
                    "adapter stopped while sending",
                    true,
                ));
            }
            Ok(transfer_id)
        })
    }

    fn decide_incoming<'a>(
        &'a mut self,
        transfer_id: &'a TransferId,
        decision: IncomingDecision,
    ) -> BackendFuture<'a, Result<(), BackendError>> {
        let backend_id = self.id();
        let remote_id = self
            .incoming_transfer_ids
            .lock()
            .expect("incoming transfer lock poisoned")
            .iter()
            .find(|(_, local)| *local == &transfer_id.0)
            .map(|(remote, _)| remote.clone());
        let commands = self.commands.clone();
        Box::pin(async move {
            let Some(remote_id) = remote_id else {
                return Err(BackendError::new(
                    backend_id,
                    BackendErrorKind::InvalidRequest,
                    "incoming transfer is no longer available",
                    false,
                ));
            };
            let commands = commands.ok_or_else(|| {
                BackendError::new(
                    backend_id.clone(),
                    BackendErrorKind::ServiceUnavailable,
                    "adapter is not running",
                    true,
                )
            })?;
            commands
                .send(Command::Decide {
                    remote_id,
                    local_id: transfer_id.0.clone(),
                    decision,
                })
                .map_err(|_| {
                    BackendError::new(
                        backend_id,
                        BackendErrorKind::ServiceUnavailable,
                        "adapter stopped while deciding",
                        true,
                    )
                })?;
            Ok(())
        })
    }

    fn cancel_transfer<'a>(
        &'a mut self,
        transfer_id: &'a TransferId,
    ) -> BackendFuture<'a, Result<(), BackendError>> {
        let backend_id = self.id();
        let local_id = transfer_id.0.clone();
        let outgoing = self
            .outgoing_transfers
            .lock()
            .expect("outgoing transfer lock poisoned")
            .values()
            .flat_map(|queue| queue.iter())
            .find(|transfer| transfer.id == local_id)
            .cloned();
        let incoming = self
            .incoming_meta
            .lock()
            .expect("incoming metadata lock poisoned")
            .get(&local_id)
            .cloned();
        let remote_id = if outgoing.is_some() {
            self.outgoing_transfers
                .lock()
                .expect("outgoing transfer lock poisoned")
                .iter()
                .find_map(|(remote, queue)| {
                    queue
                        .iter()
                        .find(|transfer| transfer.id == local_id)
                        .map(|_| remote.clone())
                })
        } else {
            self.incoming_transfer_ids
                .lock()
                .expect("incoming transfer lock poisoned")
                .iter()
                .find(|(_, local)| **local == local_id)
                .map(|(remote, _)| remote.clone())
        };
        let commands = self.commands.clone();
        Box::pin(async move {
            let direction = if outgoing.is_some() {
                TransferDirection::Outgoing
            } else {
                TransferDirection::Incoming
            };
            let device = if let Some(transfer) = outgoing {
                transfer.device
            } else if let Some(device) = incoming.as_ref().and_then(|meta| meta.device.clone()) {
                device
            } else {
                return Err(BackendError::new(
                    backend_id,
                    BackendErrorKind::InvalidRequest,
                    "transfer is not cancellable",
                    false,
                ));
            };
            let Some(remote_id) = remote_id else {
                return Err(BackendError::new(
                    backend_id,
                    BackendErrorKind::InvalidRequest,
                    "transfer is not cancellable",
                    false,
                ));
            };
            let commands = commands.ok_or_else(|| {
                BackendError::new(
                    backend_id.clone(),
                    BackendErrorKind::ServiceUnavailable,
                    "adapter is not running",
                    true,
                )
            })?;
            commands
                .send(Command::Cancel {
                    remote_id,
                    local_id: local_id.clone(),
                    device,
                    direction,
                })
                .map_err(|_| {
                    BackendError::new(
                        backend_id,
                        BackendErrorKind::ServiceUnavailable,
                        "adapter stopped while cancelling",
                        true,
                    )
                })?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint() -> EndpointInfo {
        EndpointInfo {
            fullname: "test._FC9F5ED42C8A._tcp.local.".into(),
            id: "192.0.2.1:1234".into(),
            name: Some("Test phone".into()),
            ip: Some("192.0.2.1".into()),
            port: Some("1234".into()),
            rtype: Some(RemoteDeviceType::Phone),
            present: Some(true),
        }
    }

    #[test]
    fn endpoint_maps_to_shared_device() {
        let device = to_device(&endpoint());
        assert_eq!(device.id, DeviceId("192.0.2.1:1234".into()));
        assert_eq!(device.name, "Test phone");
        assert_eq!(device.device_type, DeviceType::Phone);
        assert!(device.reachable);
    }

    #[test]
    fn endpoint_without_name_uses_address_fallback() {
        let mut endpoint = endpoint();
        endpoint.name = None;
        let device = to_device(&endpoint);
        assert_eq!(device.name, "Quick Share device (192.0.2.1)");
    }

    #[test]
    fn incoming_file_names_are_validated() {
        assert!(safe_file_name("photo.jpg"));
        assert!(safe_file_name(".viloja-partial-123.part"));
        assert!(!safe_file_name(&"x".repeat(MAX_FILE_NAME_BYTES + 1)));
        assert!(!safe_file_name("../escape.txt"));
        assert!(!safe_file_name("/etc/passwd"));
        assert!(!safe_file_name("a/b.txt"));
        assert!(!safe_file_name(".."));
        assert!(!safe_file_name("bad\nname"));
    }

    #[test]
    fn incoming_request_limits_reject_empty_oversized_and_excessive_requests() {
        assert!(incoming_request_is_safe(&["photo.jpg".into()], 0));
        assert!(!incoming_request_is_safe(&[], 0));
        assert!(!incoming_request_is_safe(
            &["photo.jpg".into()],
            MAX_INCOMING_BYTES + 1
        ));
        let too_many = (0..=MAX_INCOMING_FILES)
            .map(|index| format!("file-{index}.txt"))
            .collect::<Vec<_>>();
        assert!(!incoming_request_is_safe(&too_many, 1));
    }

    #[test]
    fn cleanup_removes_only_known_partial_regular_files() {
        use std::os::unix::fs::symlink;
        use std::time::{SystemTime, UNIX_EPOCH};

        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("viloja-cleanup-{}-{unique}", std::process::id()));
        prepare_download_directory(&root).unwrap();
        assert_eq!(
            std::fs::metadata(&root).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let partial = root.join(".partial.part");
        let final_file = root.join("received.txt");
        let target = root.join("target.txt");
        let link = root.join(".partial-link.part");
        std::fs::write(&partial, b"partial").unwrap();
        std::fs::write(&final_file, b"complete").unwrap();
        std::fs::write(&target, b"target").unwrap();
        symlink(&target, &link).unwrap();

        let meta = IncomingMeta {
            destination: Some(root.clone()),
            partial_files: vec![".partial.part".into(), ".partial-link.part".into()],
            accepted: true,
            ..Default::default()
        };
        cleanup_partial_files(&root, &meta).unwrap();

        assert!(!partial.exists());
        assert!(final_file.exists());
        assert!(target.exists());
        assert!(std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn download_directory_uses_the_persistent_user_downloads_folder() {
        assert_eq!(
            download_directory_for_home(Some(PathBuf::from("/home/test"))),
            PathBuf::from("/home/test/Downloads/Viloja")
        );
        assert_eq!(
            download_directory_for_home(None),
            std::env::temp_dir().join("viloja-quickshare-downloads")
        );
    }

    #[test]
    fn download_directory_rejects_a_symlink_root() {
        use std::os::unix::fs::symlink;
        use std::time::{SystemTime, UNIX_EPOCH};

        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!("viloja-dir-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let target = base.join("target");
        std::fs::create_dir(&target).unwrap();
        let link = base.join("link");
        symlink(&target, &link).unwrap();
        assert!(prepare_download_directory(&link).is_err());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn outgoing_transfer_queue_preserves_order_for_one_device() {
        let transfers = Arc::new(Mutex::new(HashMap::new()));
        let device = to_device(&endpoint());
        transfers.lock().unwrap().insert(
            "192.0.2.1:1234".into(),
            VecDeque::from([
                OutgoingTransfer {
                    id: "first".into(),
                    device: device.clone(),
                },
                OutgoingTransfer {
                    id: "second".into(),
                    device,
                },
            ]),
        );
        assert_eq!(
            pop_outgoing_transfer(&transfers, "192.0.2.1:1234")
                .unwrap()
                .id,
            "first"
        );
        assert_eq!(
            pop_outgoing_transfer(&transfers, "192.0.2.1:1234")
                .unwrap()
                .id,
            "second"
        );
        assert!(pop_outgoing_transfer(&transfers, "192.0.2.1:1234").is_none());
    }

    #[test]
    fn snapshot_only_advertises_verified_capabilities() {
        let snapshot = backend_snapshot(BackendState::Stopped);
        assert!(snapshot.capabilities.discovery);
        assert!(snapshot.capabilities.send_files);
        assert!(snapshot.capabilities.receive_files);
        assert!(!snapshot.capabilities.pairing);
        assert!(snapshot.capabilities.cancel_outgoing);
        assert!(snapshot.capabilities.cancel_incoming);
        assert!(!snapshot.capabilities.router_free_transfer);
    }
}
