//! Read-mostly POC harness for rquickshare (issue #2).
//!
//! This crate is deliberately outside Viloja's package. It uses the library's
//! public API only, writes inbound files to a dedicated temporary directory,
//! and never auto-accepts an inbound transfer unless an operator explicitly
//! passes `--accept-id` for the observed transfer ID.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{anyhow, Result};
use rqs_lib::channel::{ChannelAction, ChannelDirection, ChannelMessage};
use rqs_lib::{EndpointInfo, OutboundPayload, SendInfo, State, Visibility, RQS};
use tokio::sync::broadcast;
use tracing::info;

#[derive(Default)]
struct Args {
    download_dir: Option<PathBuf>,
    accept_id: Option<String>,
    control_file: Option<PathBuf>,
    send_to: Option<String>,
    send_file: Option<PathBuf>,
}

fn parse_args() -> Result<Args> {
    let mut args = Args::default();
    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--download-dir" => {
                args.download_dir = Some(PathBuf::from(
                    iter.next().ok_or_else(|| anyhow!("--download-dir needs a path"))?,
                ));
            }
            "--accept-id" => {
                args.accept_id = Some(
                    iter.next()
                        .ok_or_else(|| anyhow!("--accept-id needs a transfer ID"))?,
                );
            }
            "--control-file" => {
                args.control_file = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| anyhow!("--control-file needs a path"))?,
                ));
            }
            "--send-to" => {
                args.send_to = Some(
                    iter.next()
                        .ok_or_else(|| anyhow!("--send-to needs an endpoint ID"))?,
                );
            }
            "--file" => {
                args.send_file = Some(PathBuf::from(
                    iter.next().ok_or_else(|| anyhow!("--file needs a path"))?,
                ));
            }
            "--help" => {
                println!(
                    "Usage: rquickshare-poc [--download-dir DIR] [--accept-id ID | --control-file PATH] [--send-to ID --file PATH]\n\
                     No flag auto-accepts anything. Write 'accept <id>', 'reject <id>', 'cancel <id>',\n\
                     or 'quit' to the control file after observing the transfer ID in the log."
                );
                std::process::exit(0);
            }
            other => return Err(anyhow!("unknown argument: {other}")),
        }
    }
    if args.send_to.is_some() != args.send_file.is_some() {
        return Err(anyhow!("--send-to and --file must be used together"));
    }
    Ok(args)
}

fn decision_message(id: String, action: ChannelAction) -> ChannelMessage {
    ChannelMessage {
        id,
        direction: ChannelDirection::FrontToLib,
        action: Some(action),
        state: None,
        meta: None,
        rtype: None,
    }
}

fn describe_endpoint(endpoint: &EndpointInfo) -> String {
    format!(
        "id={} name={:?} type={:?} reachable={:?}",
        endpoint.id, endpoint.name, endpoint.rtype, endpoint.present
    )
}

/// Harness-level mitigation for upstream issue #451: remove partial files that
/// remain after a non-successful transfer. Only files inside the dedicated
/// download directory with a single safe path component are considered.
fn cleanup_partial(
    root: &std::path::Path,
    destination: Option<&str>,
    files: &[String],
) -> Result<()> {
    let Some(destination) = destination else {
        return Ok(());
    };
    let destination = std::path::Path::new(destination);
    if !destination.starts_with(root) {
        info!("refusing cleanup outside the dedicated download directory");
        return Ok(());
    }
    for name in files {
        let single_component = std::path::Path::new(name).components().count() == 1
            && std::path::Path::new(name).file_name().is_some();
        if !single_component {
            info!("refusing cleanup for an unsafe file name");
            continue;
        }
        let path = destination.join(name);
        if path.is_file() {
            std::fs::remove_file(&path)?;
            info!("removed partial file after unsuccessful transfer");
        }
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    if std::env::var("RUST_LOG").is_err() {
        std::env::set_var("RUST_LOG", "INFO,rqs_lib=INFO,mdns_sd=WARN");
    }
    tracing_subscriber::fmt::init();

    let args = parse_args()?;
    let download_dir = args
        .download_dir
        .unwrap_or_else(|| std::env::temp_dir().join("viloja-rquickshare-poc-downloads"));
    std::fs::create_dir_all(&download_dir)?;
    info!("inbound files will be written to {}", download_dir.display());
    let cleanup_root = download_dir.clone();

    let mut rqs = RQS::new(Visibility::Visible, None, Some(download_dir));
    let mut messages = rqs.message_sender.subscribe();
    let (send_file, _ble_receiver) = rqs.run().await?;
    let (discovery_sender, mut discovery_receiver) = broadcast::channel::<EndpointInfo>(32);
    rqs.discovery(discovery_sender)?;
    info!("service running; waiting for endpoints and transfer events");

    let mut sent = false;
    let mut acted: HashSet<String> = HashSet::new();
    let mut states: HashMap<String, State> = HashMap::new();
    let mut terminal: HashSet<String> = HashSet::new();
    let mut transfer_meta: HashMap<String, (Option<String>, Vec<String>)> = HashMap::new();
    let mut pending_inbound: Option<String> = None;
    let mut stop_requested = false;
    let mut control_tick = tokio::time::interval(Duration::from_millis(200));

    loop {
        if stop_requested {
            break;
        }
        tokio::select! {
            endpoint = discovery_receiver.recv() => {
                match endpoint {
                    Ok(endpoint) => {
                        info!("endpoint: {}", describe_endpoint(&endpoint));
                        if !sent {
                            if let (Some(target), Some(file)) = (&args.send_to, &args.send_file) {
                                if &endpoint.id == target {
                                    let (Some(ip), Some(port)) = (endpoint.ip.clone(), endpoint.port.clone()) else {
                                        info!("endpoint has no address; cannot send yet");
                                        continue;
                                    };
                                    let payload = OutboundPayload::Files(vec![file.to_string_lossy().into_owned()]);
                                    send_file.send(SendInfo {
                                        id: endpoint.id.clone(),
                                        name: endpoint.name.clone().unwrap_or_else(|| "Unknown".into()),
                                        addr: format!("{ip}:{port}"),
                                        ob: payload,
                                    }).await?;
                                    sent = true;
                                    info!("submitted outbound file to {}", endpoint.id);
                                }
                            }
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(n)) => info!("discovery lagged by {n} events"),
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            message = messages.recv() => {
                match message {
                    Ok(message) => {
                        if message.direction != ChannelDirection::LibToFront {
                            continue;
                        }
                        let id = message.id.clone();
                        let state = message.state.clone().unwrap_or(State::Initial);
                        info!("transfer {id}: state={state:?}");
                        states.insert(id.clone(), state.clone());
                        if state == State::WaitingForUserConsent {
                            let files = message
                                .meta
                                .as_ref()
                                .and_then(|meta| meta.files.clone())
                                .unwrap_or_default();
                            let destination = message
                                .meta
                                .as_ref()
                                .and_then(|meta| meta.destination.clone());
                            transfer_meta.insert(id.clone(), (destination, files.clone()));
                            info!("inbound request {id}: files={files:?}");
                            pending_inbound = Some(id.clone());
                            info!("awaiting explicit authorization via control file or --accept-id");
                        }
                        if matches!(state, State::Cancelled | State::Rejected) {
                            if let Some((destination, files)) = transfer_meta.get(&id) {
                                cleanup_partial(&cleanup_root, destination.as_deref(), files)?;
                            }
                            terminal.insert(id.clone());
                        }
                        if state == State::Finished {
                            terminal.insert(id.clone());
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(n)) => info!("messages lagged by {n} events"),
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            _ = control_tick.tick() => {
                let Some(control_path) = &args.control_file else {
                    continue;
                };
                let Ok(contents) = tokio::fs::read_to_string(control_path).await else {
                    continue;
                };
                let mut commands: Vec<(&str, String)> = Vec::new();
                for line in contents.lines() {
                    let line = line.trim();
                    for verb in ["accept", "reject", "cancel"] {
                        if let Some(id) = line.strip_prefix(verb) {
                            commands.push((verb, id.trim().to_string()));
                            break;
                        }
                    }
                    if line == "quit" {
                        stop_requested = true;
                    }
                }

                if args.accept_id.is_some() {
                    if let (Some(pending), Some(accept_id)) =
                        (pending_inbound.as_deref(), args.accept_id.as_deref())
                    {
                        if pending == accept_id {
                            commands.push(("accept", pending.to_string()));
                        }
                    }
                }

                for (verb, id) in commands {
                    let key = format!("{verb}:{id}");
                    if acted.contains(&key) {
                        continue;
                    }
                    let current_state = states.get(&id);
                    let allowed = match verb {
                        "accept" => {
                            pending_inbound.as_deref() == Some(id.as_str())
                                && current_state == Some(&State::WaitingForUserConsent)
                        }
                        "reject" => {
                            pending_inbound.as_deref() == Some(id.as_str())
                                && current_state == Some(&State::WaitingForUserConsent)
                        }
                        "cancel" => matches!(
                            current_state,
                            Some(State::WaitingForUserConsent)
                                | Some(State::SendingFiles)
                                | Some(State::ReceivingFiles)
                        ),
                        _ => false,
                    };
                    if !allowed {
                        info!("ignoring {verb} for {id}: no matching transfer state");
                        continue;
                    }
                    let action = match verb {
                        "accept" => ChannelAction::AcceptTransfer,
                        "reject" => ChannelAction::RejectTransfer,
                        "cancel" => ChannelAction::CancelTransfer,
                        _ => unreachable!(),
                    };
                    rqs.message_sender.send(decision_message(id.clone(), action))?;
                    acted.insert(key);
                    info!("executed {verb} for {id} after explicit authorization");
                }
            }
            _ = tokio::signal::ctrl_c() => {
                info!("Ctrl-C received; stopping service");
                break;
            }
        }
    }

    for (id, (destination, files)) in &transfer_meta {
        if !terminal.contains(id) {
            cleanup_partial(&cleanup_root, destination.as_deref(), files)?;
        }
    }

    rqs.stop().await;
    info!("harness stopped cleanly");
    Ok(())
}
