// 控制端客户端运行时
use crate::input::EventCapture;
use crate::network::{read_packet, write_packet};
use crate::protocol::{ControlEvent, FrameData, Packet, RemoteEvent};
use anyhow::{Context, Result};
use std::sync::mpsc;
use tokio::net::TcpStream;
use tokio::sync::{mpsc as tokio_mpsc, watch};
use tracing::error;

/// 控制端命令
pub enum ClientCommand {
    Connect(String),
    Disconnect,
    SendControl(ControlEvent),
    Shutdown,
}

/// 控制端事件
pub enum ClientEvent {
    Connected(bool),
    Status(String),
    Log(String),
    Frame(FrameData),
}

pub fn start_client_runtime(
    event_tx: mpsc::Sender<ClientEvent>,
) -> tokio_mpsc::UnboundedSender<ClientCommand> {
    let (cmd_tx, cmd_rx) = tokio_mpsc::unbounded_channel();

    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().expect("Failed to create runtime");
        runtime.block_on(async move {
            client_loop(cmd_rx, event_tx).await;
        });
    });

    cmd_tx
}

async fn client_loop(
    mut cmd_rx: tokio_mpsc::UnboundedReceiver<ClientCommand>,
    event_tx: mpsc::Sender<ClientEvent>,
) {
    let mut session: Option<SessionHandle> = None;

    while let Some(cmd) = cmd_rx.recv().await {
        match cmd {
            ClientCommand::Connect(addr) => {
                if let Some(handle) = session.take() {
                    handle.stop();
                }
                let handle = spawn_session(addr, event_tx.clone());
                session = Some(handle);
            }
            ClientCommand::Disconnect => {
                if let Some(handle) = session.take() {
                    handle.stop();
                }
            }
            ClientCommand::SendControl(control) => {
                if let Some(handle) = session.as_ref() {
                    handle.send_control(control);
                }
            }
            ClientCommand::Shutdown => {
                if let Some(handle) = session.take() {
                    handle.stop();
                }
                break;
            }
        }
    }
}

struct SessionHandle {
    stop_tx: watch::Sender<bool>,
    control_tx: tokio_mpsc::UnboundedSender<ControlEvent>,
}

impl SessionHandle {
    fn stop(self) {
        let _ = self.stop_tx.send(true);
    }

    fn send_control(&self, control: ControlEvent) {
        let _ = self.control_tx.send(control);
    }
}

fn spawn_session(addr: String, event_tx: mpsc::Sender<ClientEvent>) -> SessionHandle {
    let (stop_tx, stop_rx) = watch::channel(false);
    let session_stop_tx = stop_tx.clone();
    let (control_tx, control_rx) = tokio_mpsc::unbounded_channel();

    tokio::spawn(async move {
        if let Err(e) = run_session(addr, stop_rx, event_tx, session_stop_tx, control_rx).await {
            error!("Client session error: {}", e);
        }
    });

    SessionHandle { stop_tx, control_tx }
}

async fn run_session(
    server_addr: String,
    stop_rx: watch::Receiver<bool>,
    event_tx: mpsc::Sender<ClientEvent>,
    stop_tx: watch::Sender<bool>,
    mut control_rx: tokio_mpsc::UnboundedReceiver<ControlEvent>,
) -> Result<()> {
    let stream = TcpStream::connect(&server_addr).await
        .with_context(|| format!("Failed to connect to {}", server_addr))?;

    let _ = event_tx.send(ClientEvent::Connected(true));
    let _ = event_tx.send(ClientEvent::Status(format!("已连接到 {}", server_addr)));
    let _ = event_tx.send(ClientEvent::Log(format!("Connected to {}", server_addr)));

    let (mut reader, mut writer) = stream.into_split();

    // 启动事件捕获
    let (capture, event_rx) = EventCapture::new()?;
    capture.start()?;

    let (input_tx, mut input_rx) = tokio_mpsc::unbounded_channel();
    std::thread::spawn(move || {
        while let Ok(event) = event_rx.recv() {
            let _ = input_tx.send(event);
        }
    });

    let mut read_stop_rx = stop_rx.clone();
    let read_stop_tx = stop_tx.clone();
    let event_tx_read = event_tx.clone();
    let read_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = read_stop_rx.changed() => {
                    if *read_stop_rx.borrow() {
                        break;
                    }
                }
                packet = read_packet(&mut reader) => {
                    match packet {
                        Ok(Packet::Frame(frame)) => {
                            let _ = event_tx_read.send(ClientEvent::Frame(frame));
                        }
                        Ok(_) => {}
                        Err(e) => {
                            let _ = event_tx_read.send(ClientEvent::Log(format!("Read error: {}", e)));
                            let _ = read_stop_tx.send(true);
                            break;
                        }
                    }
                }
            }
        }
    });

    let mut write_stop_rx = stop_rx.clone();
    let write_stop_tx = stop_tx.clone();
    let event_tx_write = event_tx.clone();
    let write_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = write_stop_rx.changed() => {
                    if *write_stop_rx.borrow() {
                        break;
                    }
                }
                Some(event) = input_rx.recv() => {
                    if let Err(e) = write_packet(&mut writer, &Packet::Input(event)).await {
                        let _ = event_tx_write.send(ClientEvent::Log(format!("Write error: {}", e)));
                        let _ = write_stop_tx.send(true);
                        break;
                    }
                }
                Some(control) = control_rx.recv() => {
                    let packet = Packet::Input(RemoteEvent::Control(control));
                    if let Err(e) = write_packet(&mut writer, &packet).await {
                        let _ = event_tx_write.send(ClientEvent::Log(format!("Write error: {}", e)));
                        let _ = write_stop_tx.send(true);
                        break;
                    }
                }
            }
        }
    });

    loop {
        if *stop_rx.borrow() {
            break;
        }
        if read_task.is_finished() || write_task.is_finished() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    capture.stop();
    let _ = event_tx.send(ClientEvent::Connected(false));
    let _ = event_tx.send(ClientEvent::Status("已断开连接".to_string()));
    let _ = event_tx.send(ClientEvent::Log("Disconnected".to_string()));

    Ok(())
}
