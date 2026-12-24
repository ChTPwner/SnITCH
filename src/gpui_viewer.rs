use crate::configuration::{AppConfig, SkinConfig};
use crate::controller::button_state::ButtonState;
use crate::controller::controller_impl::ControllerData;
use crate::controller::pressed::Pressed;
use crate::controller::usb_polling::{ConnectionStatus, UsbPolling};
use crate::skins::gpui_assets::load_gpui_image;
use crate::skins::skin::{Skin, SkinData};
use crate::APP_NAME;
use gpui::{
    div, img, px, rgb, size, App, AppContext, Bounds, Context, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyUpEvent, ParentElement, QuitMode, Render, Styled, TaskExt,
    Window, WindowBounds, WindowOptions,
};
use gpui_platform::application;
use std::{collections::BTreeMap, error::Error, sync::Arc, time::Duration};

struct SkinImages {
    background: Arc<gpui::Image>,
    buttons: BTreeMap<Pressed, Arc<gpui::Image>>,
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
        change: impl FnOnce(&mut SkinData, &mut SkinConfig) -> Result<(), Box<dyn Error>>,
    ) -> Result<(), Box<dyn Error>> {
        let mut skin = self.skin.clone();
        let mut config = self.config.skin.clone();
        change(&mut skin, &mut config)?;
        let images = SkinImages::load(&skin.current_skin)?;
        self.skin = skin;
        self.images = images;
        self.config.skin = config;
        Ok(())
    }

    fn refresh(&mut self) {
        let snapshot = self.polling.snapshot();
        self.buttons = snapshot.buttons;
        if self.connection_status != snapshot.status {
            if let Some(message) = snapshot.status.message() {
                log::error!("{}", message);
            }
            self.connection_status = snapshot.status;
        }
        if snapshot.status == ConnectionStatus::Connected {
            self.error_message = None;
        }
    }
}

struct GpuiViewer {
    state: ViewerState,
    focus_handle: FocusHandle,
}

#[derive(Debug, PartialEq)]
enum ViewerAction {
    NextLayout,
    PreviousLayout,
    NextBackground,
    PreviousSkin,
    NextSkin,
}

fn viewer_action(key: &str) -> Option<ViewerAction> {
    match key {
        "j" => Some(ViewerAction::NextLayout),
        "k" => Some(ViewerAction::PreviousLayout),
        "b" => Some(ViewerAction::NextBackground),
        "h" => Some(ViewerAction::PreviousSkin),
        "l" => Some(ViewerAction::NextSkin),
        _ => None,
    }
}

impl GpuiViewer {
    fn new(state: ViewerState, cx: &mut Context<Self>) -> Self {
        Self {
            state,
            focus_handle: cx.focus_handle(),
        }
    }

    fn handle_key_up(&mut self, event: &KeyUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(action) = viewer_action(event.keystroke.key.as_str()) else {
            return;
        };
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
                if let Err(error) = self.state.change_skin(|skin, config| {
                    config.skin_background = Some(skin.current_skin.get_next_background()?);
                    *skin = SkinData::new(config)?;
                    Ok(())
                }) {
                    let message = format!("Error changing background: {}", error);
                    self.state.error_message = Some(message.clone());
                    log::error!("{}", message);
                } else {
                    self.resize_for_skin(window);
                }
            }
            ViewerAction::PreviousSkin => {
                if let Err(error) = self
                    .state
                    .change_skin(|skin, config| skin.get_previous_skin(config))
                {
                    let message = format!("Error changing skin: {}", error);
                    self.state.error_message = Some(message.clone());
                    log::error!("{}", message);
                } else {
                    self.resize_for_skin(window);
                }
            }
            ViewerAction::NextSkin => {
                if let Err(error) = self
                    .state
                    .change_skin(|skin, config| skin.get_next_skin(config))
                {
                    let message = format!("Error changing skin: {}", error);
                    self.state.error_message = Some(message.clone());
                    log::error!("{}", message);
                } else {
                    self.resize_for_skin(window);
                }
            }
        }
        cx.notify();
    }

    fn resize_for_skin(&self, window: &mut Window) {
        let background = &self.state.skin.current_skin.background;
        window.resize(size(
            px(background.width as f32),
            px(background.height as f32),
        ));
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
        window.set_window_title(&format!(
            "{} - {}",
            APP_NAME, self.state.controller.layout_name
        ));

        let mut root = div()
            .id("snitch-viewer")
            .track_focus(&self.focus_handle)
            .on_key_up(cx.listener(Self::handle_key_up))
            .relative()
            .size_full()
            .bg(rgb(0x000000))
            .child(
                img(Arc::clone(&self.state.images.background))
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .w(px(background.width as f32))
                    .h(px(background.height as f32)),
            );

        for button in self.state.buttons.iter() {
            let descriptor = &skin.buttons[button];
            root = root.child(
                img(Arc::clone(&self.state.images.buttons[&button]))
                    .absolute()
                    .top(px(descriptor.y))
                    .left(px(descriptor.x))
                    .w(px(descriptor.width as f32))
                    .h(px(descriptor.height as f32)),
            );
        }

        if let Some(message) = self.state.connection_status.message() {
            root = root.child(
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
            root = root.child(
                div()
                    .absolute()
                    .top(px(y))
                    .left(px(0.0))
                    .text_color(rgb(0xff0000))
                    .child(message.clone()),
            );
        }
        root
    }
}

pub fn run(config: AppConfig) -> Result<(), Box<dyn Error>> {
    let state = ViewerState::new(config)?;
    let window_size = size(
        px(state.skin.current_skin.background.width as f32),
        px(state.skin.current_skin.background.height as f32),
    );

    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            let bounds = Bounds::centered(None, window_size, cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                move |window, cx| {
                    let viewer = cx.new(|cx| GpuiViewer::new(state, cx));
                    viewer.read(cx).focus_handle(cx).focus(window, cx);
                    let weak_viewer = viewer.downgrade();
                    cx.spawn(async move |cx| loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(16))
                            .await;
                        if weak_viewer
                            .update(cx, |viewer, cx| {
                                viewer.state.refresh();
                                cx.notify();
                            })
                            .is_err()
                        {
                            break;
                        }
                    })
                    .detach();
                    viewer
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{viewer_action, ViewerAction};

    #[test]
    fn maps_gpui_shortcuts_to_viewer_actions() {
        assert_eq!(viewer_action("j"), Some(ViewerAction::NextLayout));
        assert_eq!(viewer_action("k"), Some(ViewerAction::PreviousLayout));
        assert_eq!(viewer_action("b"), Some(ViewerAction::NextBackground));
        assert_eq!(viewer_action("h"), Some(ViewerAction::PreviousSkin));
        assert_eq!(viewer_action("l"), Some(ViewerAction::NextSkin));
        assert_eq!(viewer_action("x"), None);
    }
}
