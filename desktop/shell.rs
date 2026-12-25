//! Native tray lifetime and window actions, owned only by the desktop/main thread.
use crate::Tab;
use crate::i18n::{Locale, messages as m};
use eframe::egui;
use huda::error::{Error, Result};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum Action {
    Show,
    /// Shows the window with this area.
    Open(Tab),
    /// Collapses or expands the sidebar.
    Sidebar,
    Startup,
    Quit,
    QuitWithCore,
}
pub struct Tray {
    _icon: TrayIcon,
    events: Receiver<Action>,
    show: MenuItem,
    ask: MenuItem,
    startup: CheckMenuItem,
    quit: MenuItem,
    /// Ends the desktop and the Core behind it, so nothing of Huda keeps running.
    quit_with_core: MenuItem,
}
impl Tray {
    /// Call only from App::logic after the native event loop is running (especially macOS).
    pub fn create(context: &egui::Context, locale: &Locale) -> Result<Self> {
        let menu = Menu::new();
        let show = MenuItem::with_id("show", locale.get(&m::MENU_SHOW), true, None);
        let ask = MenuItem::with_id(Tab::Ask.menu_id(), locale.get(&m::ASK_TITLE), true, None);
        let startup =
            CheckMenuItem::with_id("startup", locale.get(&m::MENU_LOGIN), false, false, None);
        let quit = MenuItem::with_id("quit", locale.get(&m::QUIT), true, None);
        let quit_with_core =
            MenuItem::with_id("quit-with-core", locale.get(&m::QUIT_WITH_CORE), true, None);
        menu.append_items(&[
            &show,
            &ask,
            &PredefinedMenuItem::separator(),
            &startup,
            &PredefinedMenuItem::separator(),
            &quit,
            &quit_with_core,
        ])
        .map_err(|_| Error::new("TRAY_UNAVAILABLE", "Cannot create the desktop tray menu"))?;
        let pixels =
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/huda-64.png"))
                .map_err(|_| Error::new("ICON_INVALID", "Embedded Huda icon is invalid"))?;
        let icon = Icon::from_rgba(pixels.rgba, pixels.width, pixels.height)
            .map_err(|_| Error::new("ICON_INVALID", "Tray icon dimensions are invalid"))?;
        let icon = TrayIconBuilder::new()
            .with_id(huda::APP_ID)
            .with_menu(Box::new(menu))
            .with_icon(icon)
            .with_tooltip(huda::APP_NAME)
            .build()
            .map_err(|_| {
                Error::new(
                    "TRAY_UNAVAILABLE",
                    "No usable desktop tray backend; the window remains accessible",
                )
            })?;
        let (sender, events) = mpsc::sync_channel(32);
        let wake = context.clone();
        let tray_sender = sender.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                } | TrayIconEvent::DoubleClick { .. }
            ) {
                let _ = tray_sender.try_send(Action::Show);
                wake.request_repaint();
            }
        }));
        let wake = context.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let action = match event.id.0.as_str() {
                "show" => Action::Show,
                "sidebar" => Action::Sidebar,
                "startup" => Action::Startup,
                "quit" => Action::Quit,
                "quit-with-core" => Action::QuitWithCore,
                id => match Tab::ORDER.into_iter().find(|tab| tab.menu_id() == id) {
                    Some(tab) => Action::Open(tab),
                    None => return,
                },
            };
            let _ = sender.try_send(action);
            wake.request_repaint();
        })));
        Ok(Self {
            _icon: icon,
            events,
            show,
            ask,
            startup,
            quit,
            quit_with_core,
        })
    }
    /// Shows the menu in another language, keeping the state of its items.
    pub fn relabel(&self, locale: &Locale) {
        self.show.set_text(locale.get(&m::MENU_SHOW));
        self.ask.set_text(locale.get(&m::ASK_TITLE));
        self.startup.set_text(locale.get(&m::MENU_LOGIN));
        self.quit.set_text(locale.get(&m::QUIT));
        self.quit_with_core.set_text(locale.get(&m::QUIT_WITH_CORE));
    }
    pub fn drain(&self) -> Vec<Action> {
        self.events.try_iter().collect()
    }
    pub fn startup_state(&self, state: Option<bool>, busy: bool) {
        self.startup.set_checked(state.unwrap_or(false));
        self.startup.set_enabled(state.is_some() && !busy);
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        TrayIconEvent::set_event_handler(None::<fn(TrayIconEvent)>);
        MenuEvent::set_event_handler(None);
    }
}

/// The macOS menu bar. Without one of its own, an app's menu is named after its executable file,
/// which would read "Quit huda-desktop". The About panel says what Huda is, View goes to every
/// area, and Window has the system's own commands. Other systems have no application menu bar, so
/// there is nothing to build there.
pub struct AppMenu {
    #[cfg(target_os = "macos")]
    _menu: Menu,
    #[cfg(target_os = "macos")]
    sidebar: MenuItem,
}
/// What the sidebar's command does next.
fn sidebar_title(locale: &Locale, collapsed: bool) -> &str {
    locale.get(if collapsed {
        &m::NAV_EXPAND
    } else {
        &m::NAV_COLLAPSE
    })
}
impl AppMenu {
    /// Call only from App::logic, once the native event loop is running, and again to replace the
    /// menu with one in another language.
    pub fn create(locale: &Locale, collapsed: bool) -> Result<Option<Self>> {
        #[cfg(target_os = "macos")]
        {
            use tray_icon::menu::{AboutMetadata, Submenu, accelerator::Accelerator};
            let failed = |_| Error::new("MENU_UNAVAILABLE", "Cannot create the application menu");
            let about = AboutMetadata {
                name: Some(huda::APP_NAME.to_owned()),
                version: Some(huda::VERSION.to_owned()),
                short_version: Some(huda::VERSION.to_owned()),
                copyright: Some(huda::COPYRIGHT.to_owned()),
                credits: Some(locale.known(huda::DESCRIPTION).to_owned()),
                ..Default::default()
            };
            let settings = MenuItem::with_id(
                Tab::Settings.menu_id(),
                locale.get(&m::MENU_SETTINGS),
                true,
                "CmdOrCtrl+Comma".parse::<Accelerator>().ok(),
            );
            let application = Submenu::with_items(
                huda::APP_NAME,
                true,
                &[
                    &PredefinedMenuItem::about(Some(locale.get(&m::MENU_ABOUT)), Some(about)),
                    &PredefinedMenuItem::separator(),
                    &settings,
                    &PredefinedMenuItem::separator(),
                    &PredefinedMenuItem::services(Some(locale.get(&m::MENU_SERVICES))),
                    &PredefinedMenuItem::separator(),
                    &PredefinedMenuItem::hide(Some(locale.get(&m::MENU_HIDE))),
                    &PredefinedMenuItem::hide_others(Some(locale.get(&m::MENU_HIDE_OTHERS))),
                    &PredefinedMenuItem::show_all(Some(locale.get(&m::MENU_SHOW_ALL))),
                    &PredefinedMenuItem::separator(),
                    &PredefinedMenuItem::quit(Some(locale.get(&m::QUIT))),
                ],
            )
            .map_err(failed)?;
            let view = Submenu::new(locale.get(&m::MENU_VIEW), true);
            for (index, tab) in Tab::ORDER.into_iter().enumerate() {
                let key = format!("CmdOrCtrl+Digit{}", index + 1).parse::<Accelerator>();
                let item =
                    MenuItem::with_id(tab.menu_id(), locale.get(tab.title()), true, key.ok());
                view.append(&item).map_err(failed)?;
            }
            let sidebar = MenuItem::with_id(
                "sidebar",
                sidebar_title(locale, collapsed),
                true,
                "Ctrl+Cmd+KeyS".parse::<Accelerator>().ok(),
            );
            view.append_items(&[
                &PredefinedMenuItem::separator(),
                &sidebar,
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::fullscreen(Some(locale.get(&m::MENU_FULL_SCREEN))),
            ])
            .map_err(failed)?;
            let window = Submenu::with_items(
                locale.get(&m::MENU_WINDOW),
                true,
                &[
                    &PredefinedMenuItem::minimize(Some(locale.get(&m::MENU_MINIMIZE))),
                    &PredefinedMenuItem::maximize(Some(locale.get(&m::MENU_ZOOM))),
                    &PredefinedMenuItem::separator(),
                    &PredefinedMenuItem::close_window(Some(locale.get(&m::MENU_CLOSE))),
                ],
            )
            .map_err(failed)?;
            let menu = Menu::with_items(&[&application, &view, &window]).map_err(failed)?;
            menu.init_for_nsapp();
            window.set_as_windows_menu_for_nsapp();
            Ok(Some(Self {
                _menu: menu,
                sidebar,
            }))
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (locale, collapsed);
            Ok(None)
        }
    }
    /// Names the sidebar's command after what it does next.
    pub fn sidebar(&self, locale: &Locale, collapsed: bool) {
        let title = sidebar_title(locale, collapsed);
        #[cfg(target_os = "macos")]
        self.sidebar.set_text(title);
        #[cfg(not(target_os = "macos"))]
        let _ = title;
    }
}

pub fn show(context: &egui::Context) {
    context.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    context.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    context.send_viewport_cmd(egui::ViewportCommand::Focus);
}
pub fn background(context: &egui::Context) {
    // A Linux SNI service may exist without a shell actually showing it. Never make
    // the only window unreachable; retain a taskbar entry even on GNOME without a tray host.
    #[cfg(target_os = "linux")]
    context.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    #[cfg(not(target_os = "linux"))]
    context.send_viewport_cmd(egui::ViewportCommand::Visible(false));
}
