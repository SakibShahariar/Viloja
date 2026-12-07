//! Quick Share adapter built on the runtime-verified rquickshare public API.
//!
//! The library runs on its own Tokio thread because it is a Tokio service;
//! Viloja consumes results through the shared `SharingBackend` event channel on
//! the GTK main context. Only the verified outbound send path is exposed.
//! Inbound reception and cancellation stay unsupported until the UI has an
//! approval flow and the library's partial-file bug is fixed upstream.

use std::collections::HashMap;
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
    Send(SendInfo),
    Decide {
        remote_id: String,
        decision: IncomingDecision,
    },
    Stop(oneshot::Sender<()>),
}

#[derive(Clone, Default)]
struct IncomingMeta {
    destination: Option<PathBuf>,
    files: Vec<String>,
    finished: bool,
}

fn safe_file_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains('\\')
        && !name.chars().any(|character| character.is_control())
}

fn cleanup_partial_files(root: &Path, meta: &IncomingMeta) -> Result<(), std::io::Error> {
    let Some(destination) = meta.destination.as_deref() else {
        return Ok(());
    };
    if !destination.starts_with(root) {
        return Ok(());
    }
    for name in &meta.files {
        if safe_file_name(name) {
            let path = destination.join(name);
            if path.is_file() {
                std::fs::remove_file(path)?;
            }
        }
    }
    Ok(())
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
            cancel_outgoing: false,
            cancel_incoming: false,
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
    let ip = message_id.split(':').next().unwrap_or(message_id);
    endpoints
        .values()
        .find(|endpoint| endpoint.ip.as_deref() == Some(ip))
        .cloned()
}

fn download_directory() -> PathBuf {
    std::env::temp_dir().join("viloja-quickshare-downloads")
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
        }),
        _ => None,
    }
}

fn runtime_loop(
    download_dir: PathBuf,
    endpoints: Arc<Mutex<HashMap<String, EndpointInfo>>>,
    transfer_ids: Arc<Mutex<HashMap<String, String>>>,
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
            return;
        }
        publish_state(&state, &events, BackendState::Running);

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
                            endpoints
                                .lock()
                                .expect("endpoint lock poisoned")
                                .remove(&endpoint.id);
                            let _ = events.send(BackendEvent::DeviceLost(DeviceId(endpoint.id)));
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
                                let files = message
                                    .meta
                                    .as_ref()
                                    .and_then(|meta| meta.files.clone())
                                    .unwrap_or_default();
                                let unsafe_files = files.iter().any(|name| !safe_file_name(name));
                                let local_id = format!("quickshare-incoming-{}", incoming_meta.lock().expect("incoming lock poisoned").len() + 1);
                                transfer_ids
                                    .lock()
                                    .expect("transfer id lock poisoned")
                                    .insert(remote_id.clone(), local_id.clone());
                                if let (Some(device), Some(meta)) = (
                                    endpoint_for_message(
                                        &endpoints.lock().expect("endpoint lock poisoned"),
                                        &remote_id,
                                    )
                                    .map(|endpoint| to_device(&endpoint)),
                                    message.meta.as_ref(),
                                ) {
                                    incoming_meta
                                        .lock()
                                        .expect("incoming lock poisoned")
                                        .insert(
                                            local_id.clone(),
                                            IncomingMeta {
                                                destination: meta.destination.clone().map(PathBuf::from),
                                                files: files.clone(),
                                                finished: false,
                                            },
                                        );
                                    if unsafe_files {
                                        let _ = service.message_sender.send(ChannelMessage {
                                            id: remote_id.clone(),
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
                                            total_bytes: None,
                                        }));
                                    } else {
                                        let activity_device = device.clone();
                                        let total_bytes = Some(meta.total_bytes).filter(|total| *total > 0);
                                        let _ = events.send(BackendEvent::IncomingTransfer(IncomingTransfer {
                                            id: TransferId(local_id.clone()),
                                            device,
                                            file_names: files,
                                            total_bytes,
                                        }));
                                        let _ = events.send(BackendEvent::TransferUpdated(TransferSnapshot {
                                            id: TransferId(local_id),
                                            backend: BackendId(BACKEND_ID.into()),
                                            device: activity_device,
                                            direction: TransferDirection::Incoming,
                                            state: TransferState::AwaitingApproval,
                                            bytes_transferred: 0,
                                            total_bytes,
                                        }));
                                    }
                                }
                            }
                            let local_id = transfer_ids
                                .lock()
                                .expect("transfer id lock poisoned")
                                .get(&message.id)
                                .cloned();
                            if let (Some(local_id), Some(remote_state), Some(device)) = (
                                local_id,
                                message.state.as_ref(),
                                endpoint_for_message(
                                    &endpoints.lock().expect("endpoint lock poisoned"),
                                    &message.id,
                                )
                                .map(|endpoint| to_device(&endpoint)),
                            ) {
                                if let Some(state) = transfer_state(remote_state) {
                                    let meta = message.meta.as_ref();
                                    let snapshot = TransferSnapshot {
                                        id: TransferId(local_id),
                                        backend: BackendId(BACKEND_ID.into()),
                                        device,
                                        direction: if message.rtype == Some(TransferType::Inbound) {
                                            TransferDirection::Incoming
                                        } else {
                                            TransferDirection::Outgoing
                                        },
                                        state,
                                        bytes_transferred: meta.map(|meta| meta.ack_bytes).unwrap_or(0),
                                        total_bytes: meta
                                            .map(|meta| meta.total_bytes)
                                            .filter(|total| *total > 0),
                                    };
                                    if snapshot.state == TransferState::Completed {
                                        if let Some(meta) = incoming_meta
                                            .lock()
                                            .expect("incoming lock poisoned")
                                            .get_mut(&snapshot.id.0)
                                        {
                                            meta.finished = true;
                                        }
                                    }
                                    if matches!(
                                        snapshot.state,
                                        TransferState::Rejected
                                            | TransferState::Cancelled
                                            | TransferState::Failed { .. }
                                    ) {
                                        let mut incoming = incoming_meta
                                            .lock()
                                            .expect("incoming lock poisoned");
                                        if let Some(meta) = incoming.get_mut(&snapshot.id.0) {
                                            meta.finished = true;
                                            let _ = cleanup_partial_files(&download_dir, meta);
                                        }
                                    }
                                    let _ = events.send(BackendEvent::TransferUpdated(snapshot));
                                }
                            }
                            if matches!(
                                message.state,
                                Some(RemoteState::Disconnected) | Some(RemoteState::Rejected)
                            ) {
                                let id = message.id.clone();
                                let _ = events.send(BackendEvent::DeviceLost(DeviceId(id.clone())));
                                endpoints
                                    .lock()
                                    .expect("endpoint lock poisoned")
                                    .remove(&id);
                            }
                        }
                        Ok(_) => {}
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
                command = commands.recv() => {
                    match command {
                        Some(Command::Send(request)) => {
                            let _ = sender.send(request).await;
                        }
                        Some(Command::Decide { remote_id, decision }) => {
                            let action = match decision {
                                IncomingDecision::Accept => ChannelAction::AcceptTransfer,
                                IncomingDecision::Reject => ChannelAction::RejectTransfer,
                            };
                            let _ = service.message_sender.send(ChannelMessage {
                                id: remote_id,
                                direction: ChannelDirection::FrontToLib,
                                action: Some(action),
                                state: None,
                                meta: None,
                                rtype: None,
                            });
                        }
                        Some(Command::Stop(ack)) => {
                            let pending: Vec<IncomingMeta> = incoming_meta
                                .lock()
                                .expect("incoming lock poisoned")
                                .values()
                                .filter(|meta| !meta.finished)
                                .cloned()
                                .collect();
                            for meta in pending {
                                let _ = cleanup_partial_files(&download_dir, &meta);
                            }
                            service.stop().await;
                            let _ = ack.send(());
                            break;
                        }
                        None => break,
                    }
                }
            }
        }

        publish_state(&state, &events, BackendState::Stopped);
    });
}

pub(crate) struct QuickShareBackend {
    state: Arc<Mutex<BackendState>>,
    endpoints: Arc<Mutex<HashMap<String, EndpointInfo>>>,
    transfer_ids: Arc<Mutex<HashMap<String, String>>>,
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
            transfer_ids: Arc::new(Mutex::new(HashMap::new())),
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
        if let Err(error) = std::fs::create_dir_all(&download_dir) {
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
        let transfer_ids = Arc::clone(&self.transfer_ids);
        let incoming_meta = Arc::clone(&self.incoming_meta);
        let state = Arc::clone(&self.state);
        let thread_events = events.clone();
        publish_state(&state, &events, BackendState::Starting);
        self.commands = Some(command_tx);
        self.thread = Some(std::thread::spawn(move || {
            runtime_loop(
                download_dir,
                endpoints,
                transfer_ids,
                incoming_meta,
                state,
                thread_events,
                command_rx,
            );
        }));

        Box::pin(async { Ok(()) })
    }

    fn stop(&mut self) -> BackendFuture<'_, Result<(), BackendError>> {
        let Some(commands) = self.commands.take() else {
            return Box::pin(async { Ok(()) });
        };
        self.thread.take();
        Box::pin(async move {
            let (ack_tx, ack_rx) = oneshot::channel();
            if commands.send(Command::Stop(ack_tx)).is_err() {
                return Ok(());
            }
            let _ = ack_rx.await;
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
            commands
                .send(Command::Send(SendInfo {
                    id: endpoint.id.clone(),
                    name: endpoint.name.clone().unwrap_or_else(|| "Unknown".into()),
                    addr: format!("{ip}:{port}"),
                    ob: OutboundPayload::Files(files),
                }))
                .map_err(|_| {
                    BackendError::new(
                        backend_id.clone(),
                        BackendErrorKind::ServiceUnavailable,
                        "adapter stopped while sending",
                        true,
                    )
                })?;

            let transfer_id = TransferId(format!("quickshare-send-{}", self.next_transfer_id));
            self.next_transfer_id += 1;
            self.transfer_ids
                .lock()
                .expect("transfer id lock poisoned")
                .insert(endpoint.id.clone(), transfer_id.0.clone());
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
            .transfer_ids
            .lock()
            .expect("transfer id lock poisoned")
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
        _transfer_id: &'a TransferId,
    ) -> BackendFuture<'a, Result<(), BackendError>> {
        Box::pin(async move { Err(self.unsupported()) })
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
        assert!(!safe_file_name("../escape.txt"));
        assert!(!safe_file_name("/etc/passwd"));
        assert!(!safe_file_name("a/b.txt"));
        assert!(!safe_file_name(".."));
        assert!(!safe_file_name("bad\nname"));
    }

    #[test]
    fn snapshot_only_advertises_verified_capabilities() {
        let snapshot = backend_snapshot(BackendState::Stopped);
        assert!(snapshot.capabilities.discovery);
        assert!(snapshot.capabilities.send_files);
        assert!(snapshot.capabilities.receive_files);
        assert!(!snapshot.capabilities.pairing);
        assert!(!snapshot.capabilities.cancel_outgoing);
        assert!(!snapshot.capabilities.cancel_incoming);
        assert!(!snapshot.capabilities.router_free_transfer);
    }
}
