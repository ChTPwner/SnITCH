use gpui::{
    div, px, rgb, size, App, AppContext, Bounds, Context, IntoElement, ParentElement, QuitMode,
    Render, Styled, TaskExt, Window, WindowBounds, WindowOptions,
};
use gpui_platform::application;

struct Prototype;

impl Render for Prototype {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .justify_center()
            .items_center()
            .bg(rgb(0x303030))
            .text_color(rgb(0xffffff))
            .child("GPUI macOS prototype")
    }
}

fn main() {
    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(500.0), px(200.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |_, cx| cx.new(|_| Prototype),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
