//! DEP-02 candidate D: the owner's design (docs/design/agent-ui) as HTML in WebView2.
//! Two windows: the popup (no frame, topmost) and the history window. Measures what a
//! web-view UI costs; no tray icon (same Shell_NotifyIcon code as the other candidates).
#![cfg_attr(windows, windows_subsystem = "windows")]

use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let el = EventLoop::new();
    let mon = el.primary_monitor().ok_or("no monitor")?;
    let sf = mon.scale_factor();
    let ms = mon.size().to_logical::<f64>(sf);
    let popup = WindowBuilder::new()
        .with_title("hostspd: hosts answered api.example.com")
        .with_decorations(false)
        .with_always_on_top(true)
        .with_inner_size(LogicalSize::new(380.0, 310.0))
        .with_position(LogicalPosition::new(
            ms.width - 392.0,
            ms.height - 48.0 - 322.0,
        ))
        .build(&el)?;
    let history = WindowBuilder::new()
        .with_title("hostspd: recent detections")
        .with_inner_size(LogicalSize::new(620.0, 380.0))
        .build(&el)?;
    let _p = WebViewBuilder::new()
        .with_html(include_str!("../web/popup.html"))
        .build(&popup)?;
    let _h = WebViewBuilder::new()
        .with_html(include_str!("../web/history.html"))
        .build(&history)?;
    el.run(move |ev, _, cf| {
        *cf = ControlFlow::Wait;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = ev
        {
            *cf = ControlFlow::Exit;
        }
    });
}
