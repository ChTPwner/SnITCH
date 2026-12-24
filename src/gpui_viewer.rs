use crate::configuration::{AppConfig, SkinConfig};
use crate::controller::button_state::ButtonState;
use crate::controller::controller_impl::ControllerData;
use crate::controller::pressed::Pressed;
use crate::controller::usb_polling::{ConnectionStatus, UsbPolling};
use crate::skins::gpui_assets::load_gpui_image;
use crate::skins::skin::{Skin, SkinData};
use crate::APP_NAME;
use gpui::{
    div, img, px, rgb, size, App, AppContext, Bounds, Context, Decorations, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyUpEvent, MouseButton, ParentElement, Pixels, QuitMode,
    Render, RenderImage, Size, StatefulInteractiveElement, Styled, Window, WindowBounds,
    WindowOptions,
};
use gpui_platform::application;
use std::{collections::BTreeMap, error::Error, sync::Arc, time::Duration};

/// Height of the title bar drawn when the desktop provides none, as on GNOME Wayland.
const TITLE_BAR_HEIGHT: f32 = 32.0;

struct SkinImages {
    background: Arc<RenderImage>,
    buttons: BTreeMap<Pressed, Arc<RenderImage>>,
}

impl SkinImages {
    fn load(skin: &Skin) -> Result<Self, Box<dyn Error>> {
        let background = &skin.background;
        let background = load_gpui_image(
            &background.image_path,
            (background.width, background.height),
        )?;
        let mut buttons = BTreeMap::new();
        for button in &skin.buttons.0 {
            let image = load_gpui_image(&button.image_path, (button.width, button.height))?;
            buttons.insert(button.name, image);
        }
        Ok(Self {
            background,
            buttons,
        })
    }

    /// Frees the textures GPUI keeps for these images.
    fn release(self, window: &mut Window) {
        for image in std::iter::once(self.background).chain(self.buttons.into_values()) {
            if let Err(error) = window.drop_image(image) {
                log::warn!("Failed to release skin image: {}", error);
            }
        }
    }
}

struct ViewerState {
    config: AppConfig,
    controller: ControllerData,
    skin: SkinData,
    images: SkinImages,
    polling: UsbPolling,
    buttons: ButtonState,
    connection_status: ConnectionStatus,
    error_message: Option<String>,
}

impl ViewerState {
    fn new(config: AppConfig) -> Result<Self, Box<dyn Error>> {
        let controller = ControllerData::new(&config.controller)?;
        let skin = SkinData::new(&config.skin)?;
        let images = SkinImages::load(&skin.current_skin)?;
        let endpoint = config.usb2snes.clone().unwrap_or_default();
        let polling = UsbPolling::start(endpoint, controller.current_addresses)?;

        Ok(Self {
            config,
            controller,
            skin,
            images,
            polling,
            buttons: ButtonState::default(),
            connection_status: ConnectionStatus::Connecting,
            error_message: None,
        })
    }

    fn change_skin(
        &mut self,
        change: impl FnOnce(&mut SkinData, &mut SkinConfig) -> Result<SkinImages, Box<dyn Error>>,
    ) -> Result<SkinImages, Box<dyn Error>> {
        let mut skin = self.skin.clone();
        let mut config = self.config.skin.clone();
        let images = change(&mut skin, &mut config)?;
        self.skin = skin;
        self.config.skin = config;
        Ok(std::mem::replace(&mut self.images, images))
    }

    /// Returns whether anything visible changed.
    fn refresh(&mut self) -> bool {
        let snapshot = self.polling.snapshot();
        let changed = self.buttons != snapshot.buttons || self.connection_status != snapshot.status;
        self.buttons = snapshot.buttons;
        if self.connection_status != snapshot.status {
            if let Some(message) = snapshot.status.message() {
                log::error!("{}", message);
            }
            self.connection_status = snapshot.status;
        }
        changed
    }
}

/// Skin sizes and coordinates are physical pixels, so window captures keep the skin's native size.
fn skin_px(value: f32, scale_factor: f32) -> Pixels {
    px(value / scale_factor)
}

fn window_size(background: (u32, u32), scale_factor: f32, title_bar: f32) -> Size<Pixels> {
    size(
        skin_px(background.0 as f32, scale_factor),
        skin_px(background.1 as f32, scale_factor) + px(title_bar),
    )
}

fn title_bar(title: String) -> impl IntoElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .h(px(TITLE_BAR_HEIGHT))
        .px(px(8.0))
        .overflow_hidden()
        .bg(rgb(0x2e2e2e))
        .text_color(rgb(0xffffff))
        .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
        .child(div().overflow_hidden().child(title))
        .child(
            div()
                .id("close")
                .flex_none()
                .px(px(8.0))
                .text_xl()
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(|_, window, _| window.remove_window())
                .child("×"),
        )
}

struct GpuiViewer {
    state: ViewerState,
    focus_handle: FocusHandle,
    requested_size: Option<Size<Pixels>>,
}

#[derive(Debug, PartialEq)]
enum ViewerAction {
    NextLayout,
    PreviousLayout,
    NextBackground,
    PreviousSkin,
    NextSkin,
    Quit,
}

fn viewer_action(key: &str) -> Option<ViewerAction> {
    match key {
        "j" => Some(ViewerAction::NextLayout),
        "k" => Some(ViewerAction::PreviousLayout),
        "b" => Some(ViewerAction::NextBackground),
        "h" => Some(ViewerAction::PreviousSkin),
        "l" => Some(ViewerAction::NextSkin),
        "escape" => Some(ViewerAction::Quit),
        _ => None,
    }
}

impl GpuiViewer {
    fn new(state: ViewerState, cx: &mut Context<Self>) -> Self {
        Self {
            state,
            focus_handle: cx.focus_handle(),
            requested_size: None,
        }
    }

    fn handle_key_up(&mut self, event: &KeyUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(action) = viewer_action(event.keystroke.key.as_str()) else {
            return;
        };
        // An error stays visible until the next action.
        self.state.error_message = None;
        match action {
            ViewerAction::NextLayout => {
                self.state.controller.get_next_layout();
                if let Err(error) = self
                    .state
                    .polling
                    .set_addresses(self.state.controller.current_addresses)
                {
                    self.state.error_message = Some(error.to_string());
                    log::error!("{}", error);
                }
            }
            ViewerAction::PreviousLayout => {
                self.state.controller.get_prev_layout();
                if let Err(error) = self
                    .state
                    .polling
                    .set_addresses(self.state.controller.current_addresses)
                {
                    self.state.error_message = Some(error.to_string());
                    log::error!("{}", error);
                }
            }
            ViewerAction::NextBackground => {
                let result = self.state.change_skin(|skin, config| {
                    config.skin_background = Some(skin.current_skin.get_next_background()?);
                    *skin = SkinData::new(config)?;
                    SkinImages::load(&skin.current_skin)
                });
                self.finish_skin_change("background", result, window);
            }
            ViewerAction::PreviousSkin => {
                let result = self
                    .state
                    .change_skin(|skin, config| skin.get_previous_skin(config, SkinImages::load));
                self.finish_skin_change("skin", result, window);
            }
            ViewerAction::NextSkin => {
                let result = self
                    .state
                    .change_skin(|skin, config| skin.get_next_skin(config, SkinImages::load));
                self.finish_skin_change("skin", result, window);
            }
            ViewerAction::Quit => cx.quit(),
        }
        cx.notify();
    }

    fn finish_skin_change(
        &mut self,
        what: &str,
        result: Result<SkinImages, Box<dyn Error>>,
        window: &mut Window,
    ) {
        match result {
            Ok(previous) => {
                previous.release(window);
                // Restores the native size even if the user resized the window.
                self.requested_size = None;
            }
            Err(error) => {
                let message = format!("Error changing {}: {}", what, error);
                log::error!("{}", message);
                self.state.error_message = Some(message);
            }
        }
    }
}

impl Focusable for GpuiViewer {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for GpuiViewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = &self.state.skin.current_skin;
        let background = &skin.background;
        let title = format!("{} - {}", APP_NAME, self.state.controller.layout_name);
        window.set_window_title(&title);

        let client_decorations = matches!(window.window_decorations(), Decorations::Client { .. });
        let scale = window.scale_factor();
        let wanted_size = window_size(
            (background.width, background.height),
            scale,
            if client_decorations {
                TITLE_BAR_HEIGHT
            } else {
                0.0
            },
        );
        if self.requested_size != Some(wanted_size) {
            window.resize(wanted_size);
            self.requested_size = Some(wanted_size);
        }

        let mut content = div().relative().flex_1().w_full().child(
            img(Arc::clone(&self.state.images.background))
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .w(skin_px(background.width as f32, scale))
                .h(skin_px(background.height as f32, scale)),
        );

        for button in self.state.buttons.iter() {
            let descriptor = &skin.buttons[button];
            content = content.child(
                img(Arc::clone(&self.state.images.buttons[&button]))
                    .absolute()
                    .top(skin_px(descriptor.y, scale))
                    .left(skin_px(descriptor.x, scale))
                    .w(skin_px(descriptor.width as f32, scale))
                    .h(skin_px(descriptor.height as f32, scale)),
            );
        }

        if let Some(message) = self.state.connection_status.message() {
            content = content.child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .text_color(rgb(0xff0000))
                    .child(message),
            );
        }
        if let Some(message) = &self.state.error_message {
            let y = if self.state.connection_status.message().is_some() {
                24.0
            } else {
                0.0
            };
            content = content.child(
                div()
                    .absolute()
                    .top(px(y))
                    .left(px(0.0))
                    .text_color(rgb(0xff0000))
                    .child(message.clone()),
            );
        }

        div()
            .id("snitch-viewer")
            .track_focus(&self.focus_handle)
            .on_key_up(cx.listener(Self::handle_key_up))
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(0x000000))
            .children(client_decorations.then(|| title_bar(title)))
            .child(content)
    }
}

pub fn run(config: AppConfig) -> Result<(), Box<dyn Error>> {
    let state = ViewerState::new(config)?;
    let background = &state.skin.current_skin.background;
    // The scale factor is unknown until the window exists; the first render corrects the size.
    let initial_size = window_size((background.width, background.height), 1.0, 0.0);
    // Desktops match the window to its .desktop file, and icon, through this identifier.
    let app_id = std::env::var("FLATPAK_ID").unwrap_or_else(|_| APP_NAME.to_string());

    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            let bounds = Bounds::centered(None, initial_size, cx);
            let window = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    app_id: Some(app_id),
                    ..Default::default()
                },
                move |window, cx| {
                    let viewer = cx.new(|cx| {
                        cx.observe_window_appearance(window, |_, _, cx| cx.notify())
                            .detach();
                        GpuiViewer::new(state, cx)
                    });
                    viewer.read(cx).focus_handle(cx).focus(window, cx);
                    let weak_viewer = viewer.downgrade();
                    cx.spawn(async move |cx| loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(16))
                            .await;
                        if weak_viewer
                            .update(cx, |viewer, cx| {
                                if viewer.state.refresh() {
                                    cx.notify();
                                }
                            })
                            .is_err()
                        {
                            break;
                        }
                    })
                    .detach();
                    viewer
                },
            );
            cx.spawn(async move |_| {
                if let Err(error) = window.await {
                    log::error!("Failed to open the window: {:#}", error);
                    // Quitting would exit successfully, or leave a process without a window.
                    std::process::exit(1);
                }
            })
            .detach();
            cx.activate(true);
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{viewer_action, window_size, ViewerAction};
    use gpui::{px, size};

    #[test]
    fn maps_gpui_shortcuts_to_viewer_actions() {
        assert_eq!(viewer_action("j"), Some(ViewerAction::NextLayout));
        assert_eq!(viewer_action("k"), Some(ViewerAction::PreviousLayout));
        assert_eq!(viewer_action("b"), Some(ViewerAction::NextBackground));
        assert_eq!(viewer_action("h"), Some(ViewerAction::PreviousSkin));
        assert_eq!(viewer_action("l"), Some(ViewerAction::NextSkin));
        assert_eq!(viewer_action("escape"), Some(ViewerAction::Quit));
        assert_eq!(viewer_action("x"), None);
    }

    #[test]
    fn window_keeps_the_skin_size_in_physical_pixels() {
        assert_eq!(window_size((320, 120), 2.0, 0.0), size(px(160.0), px(60.0)));
        assert_eq!(
            window_size((320, 120), 1.25, 32.0),
            size(px(256.0), px(128.0))
        );
    }
}
