//! Read-mostly POC harness for rquickshare (issue #2).
//!
//! This crate is deliberately outside Viloja's package. It uses the library's
//! public API only, writes inbound files to a dedicated temporary directory,
//! and never auto-accepts an inbound transfer unless an operator explicitly
//! passes `--accept-id` for the observed transfer ID.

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
                     No flag auto-accepts anything. Write 'accept <id>' to the control file after\n\
                     observing a transfer ID in the log."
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

    let mut rqs = RQS::new(Visibility::Visible, None, Some(download_dir));
    let mut messages = rqs.message_sender.subscribe();
    let (send_file, _ble_receiver) = rqs.run().await?;
    let (discovery_sender, mut discovery_receiver) = broadcast::channel::<EndpointInfo>(32);
    rqs.discovery(discovery_sender)?;
    info!("service running; waiting for endpoints and transfer events");

    let mut sent = false;
    let mut accepted: Vec<String> = Vec::new();
    let mut pending_inbound: Option<String> = None;
    let mut control_tick = tokio::time::interval(Duration::from_millis(500));

    loop {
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
                        if state == State::WaitingForUserConsent {
                            let files = message
                                .meta
                                .as_ref()
                                .and_then(|meta| meta.files.clone())
                                .unwrap_or_default();
                            info!("inbound request {id}: files={files:?}");
                            pending_inbound = Some(id.clone());
                            if args.accept_id.as_deref() == Some(id.as_str()) && !accepted.contains(&id) {
                                rqs.message_sender.send(decision_message(
                                    id.clone(),
                                    ChannelAction::AcceptTransfer,
                                ))?;
                                accepted.push(id);
                                info!("accepted explicitly authorized transfer");
                            } else {
                                info!("not accepting {id}: no explicit --accept-id authorization");
                            }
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
                if let (Some(pending), Some(authorized)) = (pending_inbound.as_deref(), contents.lines()
                    .find_map(|line| line.trim().strip_prefix("accept ")))
                {
                    if authorized.trim() == pending && !accepted.iter().any(|id| id == pending) {
                        rqs.message_sender.send(decision_message(
                            pending.to_string(),
                            ChannelAction::AcceptTransfer,
                        ))?;
                        accepted.push(pending.to_string());
                        info!("accepted transfer {pending} after explicit control-file authorization");
                    }
                }
            }
            _ = tokio::signal::ctrl_c() => {
                info!("Ctrl-C received; stopping service");
                break;
            }
        }
    }

    rqs.stop().await;
    info!("harness stopped cleanly");
    Ok(())
}
