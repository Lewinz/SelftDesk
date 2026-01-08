// macOS 控制端 UI
// objc 宏内部使用了旧的 cfg(cargo-clippy)，这里避免无意义警告。
#[cfg(target_os = "macos")]
#[allow(unexpected_cfgs)]
mod macos_ui {
    use cocoa::appkit::{
        NSApp, NSApplication, NSApplicationActivationPolicy, NSButton, NSView, NSWindow,
        NSWindowStyleMask,
    };
    use cocoa::base::{id, nil};
    use cocoa::foundation::{NSPoint, NSRange, NSRect, NSSize, NSString};
    use objc::declare::ClassDecl;
    use objc::runtime::{Class, Object, Sel};
    use objc::{class, msg_send, sel, sel_impl};
    use std::ffi::CStr;
    use std::os::raw::c_char;
    use std::os::raw::c_void;
    use std::sync::mpsc;
    use tokio::sync::watch;

    use crate::display::ScreenRenderer;
    use crate::network::{ClientCommand, ClientEvent, Server, start_client_runtime};
    use crate::protocol::ControlEvent;
    const IMAGE_SCALE_PROPORTIONALLY_UP_OR_DOWN: u64 = 3;
    const BUTTON_TYPE_SWITCH: u64 = 3;
    const CONTROL_STATE_ON: i32 = 1;

    struct UiState {
        address_field: id,
        connect_button: id,
        disconnect_button: id,
        server_toggle: id,
        status_label: id,
        quality_label: id,
        quality_slider: id,
        log_view: id,
        image_view: id,
        renderer: ScreenRenderer,
        event_rx: mpsc::Receiver<ClientEvent>,
        cmd_tx: tokio::sync::mpsc::UnboundedSender<ClientCommand>,
        connected: bool,
        last_size: (u32, u32),
        last_quality: u32,
        server_running: bool,
        server_shutdown: Option<watch::Sender<bool>>,
    }

    extern "C" fn connect_clicked(this: &Object, _: Sel, _: id) {
        unsafe {
            let state = get_state(this);
            let address = get_text_field_string(state.address_field);
            if address.trim().is_empty() {
                append_log(state, "请输入服务器地址");
                return;
            }
            let _ = state.cmd_tx.send(ClientCommand::Connect(address));
            append_log(state, "Connecting...");
        }
    }

    extern "C" fn disconnect_clicked(this: &Object, _: Sel, _: id) {
        unsafe {
            let state = get_state(this);
            let _ = state.cmd_tx.send(ClientCommand::Disconnect);
            append_log(state, "Disconnecting...");
        }
    }

    extern "C" fn quality_changed(this: &Object, _: Sel, _: id) {
        unsafe {
            let state = get_state(this);
            let quality = get_slider_value(state.quality_slider);
            update_quality_label(state, quality);
            if state.connected {
                let _ = state.cmd_tx.send(ClientCommand::SendControl(ControlEvent::Quality {
                    quality: quality as f32 / 100.0,
                }));
            }
            state.last_quality = quality;
        }
    }

    extern "C" fn server_toggle_changed(this: &Object, _: Sel, _: id) {
        unsafe {
            let state = get_state(this);
            apply_server_toggle_state(state);
        }
    }

    extern "C" fn poll_events(this: &Object, _: Sel, _: id) {
        unsafe {
            let state = get_state(this);
            while let Ok(event) = state.event_rx.try_recv() {
                match event {
                    ClientEvent::Connected(connected) => {
                        state.connected = connected;
                        update_button_state(state);
                        if !connected {
                            state.last_size = (0, 0);
                            state.last_quality = 0;
                        }
                    }
                    ClientEvent::Status(text) => {
                        set_label_text(state.status_label, &text);
                    }
                    ClientEvent::Log(text) => {
                        append_log(state, &text);
                    }
                    ClientEvent::Frame(frame) => {
                        if let Err(err) = state.renderer.render_frame(&frame) {
                            append_log(state, &format!("Render error: {}", err));
                        }
                    }
                }
            }

            if state.connected {
                let bounds: NSRect = msg_send![state.image_view, bounds];
                let width = bounds.size.width.max(0.0).round() as u32;
                let height = bounds.size.height.max(0.0).round() as u32;
                if width > 0 && height > 0 && (width, height) != state.last_size {
                    state.last_size = (width, height);
                    let _ = state.cmd_tx.send(ClientCommand::SendControl(ControlEvent::Resize {
                        width,
                        height,
                    }));
                }

                let quality = get_slider_value(state.quality_slider);
                if quality != state.last_quality {
                    state.last_quality = quality;
                    let _ = state.cmd_tx.send(ClientCommand::SendControl(ControlEvent::Quality {
                        quality: quality as f32 / 100.0,
                    }));
                }
            }
        }
    }

    fn register_delegate_class() -> *const Class {
        let superclass = class!(NSObject);
        let mut decl = ClassDecl::new("SelftDeskAppDelegate", superclass).unwrap();
        decl.add_ivar::<*mut c_void>("state");
        unsafe {
            decl.add_method(sel!(connectClicked:), connect_clicked as extern "C" fn(&Object, Sel, id));
            decl.add_method(sel!(disconnectClicked:), disconnect_clicked as extern "C" fn(&Object, Sel, id));
            decl.add_method(sel!(qualityChanged:), quality_changed as extern "C" fn(&Object, Sel, id));
            decl.add_method(sel!(serverToggleChanged:), server_toggle_changed as extern "C" fn(&Object, Sel, id));
            decl.add_method(sel!(pollEvents:), poll_events as extern "C" fn(&Object, Sel, id));
        }
        decl.register()
    }

    unsafe fn get_state(this: &Object) -> &mut UiState {
        let ptr: *mut c_void = *this.get_ivar("state");
        &mut *(ptr as *mut UiState)
    }

    unsafe fn set_label_text(label: id, text: &str) {
        let ns_text = NSString::alloc(nil).init_str(text);
        let _: () = msg_send![label, setStringValue: ns_text];
        let _: () = msg_send![ns_text, release];
    }

    unsafe fn append_log(state: &mut UiState, text: &str) {
        let ns_text = NSString::alloc(nil).init_str(&format!("{}\n", text));
        let text_storage: id = msg_send![state.log_view, textStorage];
        let string: id = msg_send![text_storage, mutableString];
        let _: () = msg_send![string, appendString: ns_text];
        let length: u64 = msg_send![string, length];
        let _: () = msg_send![state.log_view, scrollRangeToVisible: NSRange::new(length, 0)];
        let _: () = msg_send![ns_text, release];
    }

    unsafe fn update_button_state(state: &mut UiState) {
        let connect_enabled = !state.connected;
        let disconnect_enabled = state.connected;
        let _: () = msg_send![state.connect_button, setEnabled: connect_enabled];
        let _: () = msg_send![state.disconnect_button, setEnabled: disconnect_enabled];
        if state.connected {
            set_label_text(state.status_label, "已连接");
        } else {
            set_label_text(state.status_label, "未连接");
        }
    }

    unsafe fn get_slider_value(slider: id) -> u32 {
        let value: f64 = msg_send![slider, doubleValue];
        value.round().clamp(10.0, 100.0) as u32
    }

    unsafe fn update_quality_label(state: &mut UiState, quality: u32) {
        set_label_text(state.quality_label, &format!("质量 {}%", quality));
    }

    unsafe fn apply_server_toggle_state(state: &mut UiState) {
        let enabled = is_toggle_on(state.server_toggle);
        if enabled && !state.server_running {
            start_server_for_state(state);
        } else if !enabled && state.server_running {
            stop_server_for_state(state);
        }
    }

    unsafe fn is_toggle_on(button: id) -> bool {
        let state: i32 = msg_send![button, state];
        state == CONTROL_STATE_ON
    }

    unsafe fn start_server_for_state(state: &mut UiState) {
        let bind_addr = std::env::var("SELFTDESK_BIND")
            .unwrap_or_else(|_| "0.0.0.0:9999".to_string());
        let shutdown = start_server_in_background(bind_addr.clone());
        state.server_shutdown = Some(shutdown);
        state.server_running = true;
        append_log(state, &format!("被控端服务已启动: {}", bind_addr));
    }

    unsafe fn stop_server_for_state(state: &mut UiState) {
        if let Some(shutdown) = state.server_shutdown.take() {
            let _ = shutdown.send(true);
        }
        state.server_running = false;
        append_log(state, "被控端服务已停止");
    }

    fn start_server_in_background(bind_addr: String) -> watch::Sender<bool> {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        std::thread::spawn(move || {
            let runtime = match tokio::runtime::Runtime::new() {
                Ok(runtime) => runtime,
                Err(err) => {
                    eprintln!("SelftDesk server runtime error: {}", err);
                    return;
                }
            };

            let server = Server::new(&bind_addr);
            if let Err(err) = runtime.block_on(server.start_with_shutdown(shutdown_rx)) {
                eprintln!("SelftDesk server failed: {}", err);
            }
        });
        shutdown_tx
    }

    unsafe fn get_text_field_string(field: id) -> String {
        let ns_string: id = msg_send![field, stringValue];
        let c_str: *const c_char = msg_send![ns_string, UTF8String];
        if c_str.is_null() {
            return String::new();
        }
        CStr::from_ptr(c_str).to_string_lossy().to_string()
    }

    pub fn run() {
        unsafe {
            let app = NSApp();
            app.setActivationPolicy_(NSApplicationActivationPolicy::NSApplicationActivationPolicyRegular);

            let window_rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1200.0, 800.0));
            let window = NSWindow::alloc(nil).initWithContentRect_styleMask_backing_defer_(
                window_rect,
                NSWindowStyleMask::NSTitledWindowMask
                    | NSWindowStyleMask::NSClosableWindowMask
                    | NSWindowStyleMask::NSResizableWindowMask
                    | NSWindowStyleMask::NSMiniaturizableWindowMask,
                cocoa::appkit::NSBackingStoreType::NSBackingStoreBuffered,
                false,
            );
            let title = NSString::alloc(nil).init_str("SelftDesk 控制端");
            let _: () = msg_send![window, setTitle: title];
            let _: () = msg_send![title, release];

            let content_view = window.contentView();

            let top_bar_height = 48.0;
            let padding = 20.0;

            let address_field: id = msg_send![class!(NSTextField), alloc];
            let address_field: id = msg_send![address_field, initWithFrame: NSRect::new(
                NSPoint::new(padding, 800.0 - top_bar_height + 12.0),
                NSSize::new(360.0, 24.0),
            )];
            let address_value = NSString::alloc(nil).init_str("127.0.0.1:9999");
            let _: () = msg_send![address_field, setStringValue: address_value];
            let _: () = msg_send![address_value, release];
            content_view.addSubview_(address_field);

            let connect_button: id = msg_send![class!(NSButton), alloc];
            let connect_button: id = msg_send![connect_button, initWithFrame: NSRect::new(
                NSPoint::new(390.0, 800.0 - top_bar_height + 10.0),
                NSSize::new(90.0, 28.0),
            )];
            let connect_title = NSString::alloc(nil).init_str("连接");
            let _: () = msg_send![connect_button, setTitle: connect_title];
            let _: () = msg_send![connect_title, release];
            content_view.addSubview_(connect_button);

            let disconnect_button: id = msg_send![class!(NSButton), alloc];
            let disconnect_button: id = msg_send![disconnect_button, initWithFrame: NSRect::new(
                NSPoint::new(490.0, 800.0 - top_bar_height + 10.0),
                NSSize::new(90.0, 28.0),
            )];
            let disconnect_title = NSString::alloc(nil).init_str("断开");
            let _: () = msg_send![disconnect_button, setTitle: disconnect_title];
            let _: () = msg_send![disconnect_title, release];
            content_view.addSubview_(disconnect_button);

            let server_toggle: id = msg_send![class!(NSButton), alloc];
            let server_toggle: id = msg_send![server_toggle, initWithFrame: NSRect::new(
                NSPoint::new(600.0, 800.0 - top_bar_height + 10.0),
                NSSize::new(120.0, 28.0),
            )];
            let _: () = msg_send![server_toggle, setButtonType: BUTTON_TYPE_SWITCH];
            let server_title = NSString::alloc(nil).init_str("被控端");
            let _: () = msg_send![server_toggle, setTitle: server_title];
            let _: () = msg_send![server_title, release];
            let _: () = msg_send![server_toggle, setState: CONTROL_STATE_ON];
            content_view.addSubview_(server_toggle);

            let status_label: id = msg_send![class!(NSTextField), alloc];
            let status_label: id = msg_send![status_label, initWithFrame: NSRect::new(
                NSPoint::new(720.0, 800.0 - top_bar_height + 12.0),
                NSSize::new(100.0, 24.0),
            )];
            let _: () = msg_send![status_label, setBezeled: false];
            let _: () = msg_send![status_label, setEditable: false];
            let _: () = msg_send![status_label, setDrawsBackground: false];
            let status_value = NSString::alloc(nil).init_str("未连接");
            let _: () = msg_send![status_label, setStringValue: status_value];
            let _: () = msg_send![status_value, release];
            content_view.addSubview_(status_label);

            let quality_label: id = msg_send![class!(NSTextField), alloc];
            let quality_label: id = msg_send![quality_label, initWithFrame: NSRect::new(
                NSPoint::new(820.0, 800.0 - top_bar_height + 12.0),
                NSSize::new(120.0, 24.0),
            )];
            let _: () = msg_send![quality_label, setBezeled: false];
            let _: () = msg_send![quality_label, setEditable: false];
            let _: () = msg_send![quality_label, setDrawsBackground: false];
            let quality_value = NSString::alloc(nil).init_str("质量 60%");
            let _: () = msg_send![quality_label, setStringValue: quality_value];
            let _: () = msg_send![quality_value, release];
            content_view.addSubview_(quality_label);

            let quality_slider: id = msg_send![class!(NSSlider), alloc];
            let quality_slider: id = msg_send![quality_slider, initWithFrame: NSRect::new(
                NSPoint::new(940.0, 800.0 - top_bar_height + 8.0),
                NSSize::new(200.0, 28.0),
            )];
            let _: () = msg_send![quality_slider, setMinValue: 10.0];
            let _: () = msg_send![quality_slider, setMaxValue: 100.0];
            let _: () = msg_send![quality_slider, setDoubleValue: 60.0];
            content_view.addSubview_(quality_slider);

            let image_view: id = msg_send![class!(NSImageView), alloc];
            let image_view: id = msg_send![image_view, initWithFrame: NSRect::new(
                NSPoint::new(padding, padding),
                NSSize::new(780.0, 800.0 - top_bar_height - 2.0 * padding),
            )];
            let _: () = msg_send![image_view, setImageScaling: IMAGE_SCALE_PROPORTIONALLY_UP_OR_DOWN];
            content_view.addSubview_(image_view);

            let scroll_view: id = msg_send![class!(NSScrollView), alloc];
            let scroll_view: id = msg_send![scroll_view, initWithFrame: NSRect::new(
                NSPoint::new(820.0, padding),
                NSSize::new(360.0, 800.0 - top_bar_height - 2.0 * padding),
            )];
            let log_view: id = msg_send![class!(NSTextView), alloc];
            let log_view: id = msg_send![log_view, initWithFrame: NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(360.0, 800.0 - top_bar_height - 2.0 * padding),
            )];
            let _: () = msg_send![log_view, setEditable: false];
            let _: () = msg_send![scroll_view, setHasVerticalScroller: true];
            let _: () = msg_send![scroll_view, setDocumentView: log_view];
            content_view.addSubview_(scroll_view);

            let (event_tx, event_rx) = mpsc::channel();
            let cmd_tx = start_client_runtime(event_tx);

            let renderer = ScreenRenderer::new(image_view);
            let mut state = Box::new(UiState {
                address_field,
                connect_button,
                disconnect_button,
                server_toggle,
                status_label,
                quality_label,
                quality_slider,
                log_view,
                image_view,
                renderer,
                event_rx,
                cmd_tx,
                connected: false,
                last_size: (0, 0),
                last_quality: 0,
                server_running: false,
                server_shutdown: None,
            });

            let delegate_class = register_delegate_class();
            let delegate: id = msg_send![delegate_class, new];
            let state_ptr: *mut UiState = &mut *state;
            (*delegate).set_ivar("state", state_ptr as *mut c_void);

            connect_button.setTarget_(delegate);
            connect_button.setAction_(sel!(connectClicked:));
            disconnect_button.setTarget_(delegate);
            disconnect_button.setAction_(sel!(disconnectClicked:));
            let _: () = msg_send![server_toggle, setTarget: delegate];
            let _: () = msg_send![server_toggle, setAction: sel!(serverToggleChanged:)];
            let _: () = msg_send![quality_slider, setTarget: delegate];
            let _: () = msg_send![quality_slider, setAction: sel!(qualityChanged:)];

            update_button_state(&mut state);
            apply_server_toggle_state(&mut state);

            let _: () = msg_send![class!(NSTimer), scheduledTimerWithTimeInterval:0.1
                target:delegate
                selector:sel!(pollEvents:)
                userInfo:nil
                repeats:true];

            app.setDelegate_(delegate);
            window.makeKeyAndOrderFront_(nil);
            app.activateIgnoringOtherApps_(true);
            app.run();
        }
    }
}

#[cfg(target_os = "macos")]
pub use macos_ui::run;

#[cfg(not(target_os = "macos"))]
pub fn run() {
    eprintln!("UI only supported on macOS");
}
