// 被控端服务器程序
use selftdesk::network::Server;
use anyhow::Result;
use tracing::{info, error};
use tracing_subscriber;

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt::init();

    info!("Starting SelftDesk Server...");

    // 检查权限
    if !check_accessibility_permission() {
        error!("Error: Accessibility permission is required!");
        error!("Please grant Accessibility permission in System Preferences > Security & Privacy > Privacy");
        error!("Then restart the application.");
        return Err(anyhow::anyhow!("Accessibility permission not granted"));
    }

    // 从环境变量或命令行参数获取监听地址
    let bind_addr = std::env::var("SELFTDESK_BIND")
        .unwrap_or_else(|_| "0.0.0.0:9999".to_string());

    info!("Server will bind to {}", bind_addr);

    // 创建并启动服务器
    let server = Server::new(&bind_addr);

    // 启动服务器
    server.start().await?;

    Ok(())
}

/// 检查是否有辅助功能权限
#[cfg(target_os = "macos")]
fn check_accessibility_permission() -> bool {
    // 简化检查 - 实际使用时需要完整实现
    true
}

#[cfg(not(target_os = "macos"))]
fn check_accessibility_permission() -> bool {
    true
}
