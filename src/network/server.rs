// 被控端服务器
use crate::protocol::{ControlEvent, Packet, RemoteEvent};
use crate::display::ScreenCapture;
use crate::input::EventInjector;
use crate::network::{read_packet, write_packet};
use anyhow::{Context, Result};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::time::{sleep, Duration};
use tracing::{info, error};
use std::sync::{Arc, atomic::{AtomicBool, AtomicU64, Ordering}};
use std::time::{SystemTime, UNIX_EPOCH};

/// 被控端服务器
pub struct Server {
    bind_addr: String,
    injector: EventInjector,
}

impl Server {
    /// 创建新服务器
    pub fn new(bind_addr: &str) -> Self {
        Self {
            bind_addr: bind_addr.to_string(),
            injector: EventInjector::new(),
        }
    }

    /// 启动服务器
    pub async fn start(&self) -> Result<()> {
        let (_tx, rx) = watch::channel(false);
        self.start_with_shutdown(rx).await
    }

    /// 启动服务器（支持关闭信号）
    pub async fn start_with_shutdown(&self, mut shutdown: watch::Receiver<bool>) -> Result<()> {
        let listener = TcpListener::bind(&self.bind_addr).await
            .with_context(|| format!("Failed to bind to {}", self.bind_addr))?;

        info!("Server listening on {}", self.bind_addr);

        loop {
            tokio::select! {
                _ = shutdown.changed() => {
                    if *shutdown.borrow() {
                        break;
                    }
                }
                accept_res = listener.accept() => {
                    match accept_res {
                        Ok((socket, addr)) => {
                            info!("New connection from {}", addr);

                            let injector = self.injector.clone();
                            let capture = ScreenCapture::new();
                            let running = Arc::new(AtomicBool::new(true));
                            let last_input_ms = Arc::new(AtomicU64::new(now_millis()));
                            let quality_percent = Arc::new(AtomicU64::new(60));
                            let desired_size = Arc::new(AtomicU64::new(0));
                            let reader_running = running.clone();
                            let writer_running = running.clone();
                            let reader_last_input = last_input_ms.clone();
                            let writer_last_input = last_input_ms.clone();
                            let reader_desired_size = desired_size.clone();
                            let writer_desired_size = desired_size.clone();
                            let reader_quality = quality_percent.clone();
                            let writer_quality = quality_percent.clone();
                            let mut reader_shutdown = shutdown.clone();
                            let writer_shutdown = shutdown.clone();
                            let (mut reader, mut writer) = socket.into_split();

                            tokio::spawn(async move {
                                loop {
                                    if !reader_running.load(Ordering::SeqCst) {
                                        break;
                                    }

                                    tokio::select! {
                                        _ = reader_shutdown.changed() => {
                                            if *reader_shutdown.borrow() {
                                                reader_running.store(false, Ordering::SeqCst);
                                                break;
                                            }
                                        }
                                        packet_res = read_packet(&mut reader) => {
                                            match packet_res {
                                                Ok(Packet::Input(event)) => match event {
                                                    RemoteEvent::Control(ControlEvent::Resize { width, height }) => {
                                                        let packed = ((width as u64) << 32) | (height as u64);
                                                        reader_desired_size.store(packed, Ordering::Relaxed);
                                                    }
                                                    RemoteEvent::Control(ControlEvent::Quality { quality }) => {
                                                        let percent = (quality * 100.0).round().clamp(10.0, 100.0) as u64;
                                                        reader_quality.store(percent, Ordering::Relaxed);
                                                    }
                                                    _ => {
                                                        reader_last_input.store(now_millis(), Ordering::Relaxed);
                                                        if let Err(e) = injector.inject(&event) {
                                                            error!("Failed to inject event: {}", e);
                                                        }
                                                    }
                                                },
                                                Ok(_) => {}
                                                Err(e) => {
                                                    info!("Client {} disconnected: {}", addr, e);
                                                    reader_running.store(false, Ordering::SeqCst);
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                }
                            });

                            tokio::spawn(async move {
                                while writer_running.load(Ordering::SeqCst) {
                                    if *writer_shutdown.borrow() {
                                        writer_running.store(false, Ordering::SeqCst);
                                        break;
                                    }

                                    let (target_w, target_h) = unpack_size(writer_desired_size.load(Ordering::Relaxed));
                                    let target = if target_w > 0 && target_h > 0 {
                                        Some((target_w, target_h))
                                    } else {
                                        None
                                    };
                                    match capture.capture_screen_scaled(target) {
                                        Ok(frame) => {
                                            let quality = (writer_quality.load(Ordering::Relaxed) as f32) / 100.0;
                                            let frame = match capture.encode_jpeg(&frame, quality) {
                                                Ok(compressed) => compressed,
                                                Err(e) => {
                                                    error!("Failed to encode JPEG: {}", e);
                                                    writer_running.store(false, Ordering::SeqCst);
                                                    break;
                                                }
                                            };
                                            if let Err(e) = write_packet(&mut writer, &Packet::Frame(frame)).await {
                                                error!("Failed to send frame: {}", e);
                                                writer_running.store(false, Ordering::SeqCst);
                                                break;
                                            }
                                        }
                                        Err(e) => {
                                            error!("Failed to capture screen: {}", e);
                                            writer_running.store(false, Ordering::SeqCst);
                                            break;
                                        }
                                    }

                                    let idle_ms = now_millis().saturating_sub(writer_last_input.load(Ordering::Relaxed));
                                    let interval_ms = if idle_ms < 1_000 {
                                        33
                                    } else if idle_ms < 5_000 {
                                        100
                                    } else {
                                        333
                                    };
                                    sleep(Duration::from_millis(interval_ms)).await;
                                }
                            });
                        }
                        Err(e) => {
                            error!("Failed to accept connection: {}", e);
                        }
                    }
                }
            }
        }

        Ok(())
    }
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn unpack_size(packed: u64) -> (u32, u32) {
    let width = (packed >> 32) as u32;
    let height = (packed & 0xFFFF_FFFF) as u32;
    (width, height)
}

// 让 EventInjector 可以被克隆
impl Clone for EventInjector {
    fn clone(&self) -> Self {
        Self::new()
    }
}
