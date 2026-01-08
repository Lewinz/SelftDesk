# SelftDesk

一个用 Rust 编写的跨平台桌面远程控制系统。

## 功能特性

- ✅ Mac 控制 Mac
- 🎯 全局快捷键和鼠标事件透传
- 🚪 退出快捷键机制 (Command+Option+Escape)
- 📡 TCP 网络通信
- 🖥️ 屏幕捕获和传输 (基础实现)
- 🔒 需要辅助功能权限

## 系统要求

### 被控端
- macOS 10.12+ (理论上支持，实际测试需要更新版本)
- 公网 IP + 端口映射或内网穿透
- 辅助功能权限

### 控制端
- macOS (当前实现)
- 鸿蒙 (计划中)

## 安装

### 1. 安装 Rust

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### 2. 编译项目

```bash
# 克隆项目
cd SelftDesk

# 编译被控端
cargo build --release --bin server

# 编译控制端
cargo build --release --bin client
```

## 使用方法

### 被控端 (服务器)

```bash
# 默认监听 0.0.0.0:9999
./target/release/server

# 或者指定端口
SELFTDESK_BIND=0.0.0.0:8888 ./target/release/server
```

### 控制端 (客户端)

```bash
# 连接到默认端口
./target/release/client 127.0.0.1:9999

# 或者使用环境变量
SELFTDESK_SERVER=your.server.ip:9999 ./target/release/client
```

## 权限设置

### 辅助功能权限

在使用之前，需要授予应用辅助功能权限：

1. 打开 "系统偏好设置" > "安全性与隐私" > "隐私"
2. 选择 "辅助功能"
3. 点击锁图标并输入密码
4. 添加 `server` 和 `client` 应用
5. 勾选相应的应用

## 退出控制

在控制端按 **Command+Option+Escape** 退出远程控制模式。

## 项目结构

```
SelftDesk/
├── Cargo.toml              # 项目配置
├── src/
│   ├── lib.rs              # 库入口
│   ├── protocol/           # 通信协议
│   ├── input/              # 输入事件处理
│   │   ├── capture.rs      # 事件捕获（控制端）
│   │   └── inject.rs       # 事件注入（被控端）
│   ├── network/            # 网络通信
│   │   ├── server.rs       # 被控端服务器
│   │   └── client.rs       # 控制端客户端
│   ├── display/            # 屏幕显示
│   │   ├── capture.rs      # 屏幕捕获
│   │   └── render.rs       # 屏幕渲染
│   └── bin/
│       ├── server.rs       # 被控端程序
│       └── client.rs       # 控制端程序
```

## 技术栈

- **Rust** - 主要编程语言
- **tokio** - 异步运行时
- **core-graphics** - macOS 图形和输入处理
- **serde** - 序列化/反序列化
- **cocoa** - macOS 框架绑定

## 后续计划

- [ ] 完善屏幕捕获和压缩
- [ ] 实现视频编码 (H.264/VP9)
- [ ] 添加鸿蒙控制端
- [ ] 实现文件传输
- [ ] 添加剪贴板同步
- [ ] 实现多显示器支持
- [ ] 添加音频传输

## 参考

- [RustDesk](https://github.com/rustdesk/rustdesk) - 开源远程桌面软件

## 许可证

MIT License

## 免责声明

本项目仅用于学习和研究目的。使用本项目产生的任何后果由使用者自行承担。
