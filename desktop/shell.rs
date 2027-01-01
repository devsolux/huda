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
    About,
    /// Collapses or expands the sidebar.
    Sidebar,
    Startup,
    Quit,
    QuitWithCore,
}
pub struct Tray {
    _icon: TrayIcon,
    #[cfg(target_os = "macos")]
    _reopen: reopen::Reopen,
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
        #[cfg(target_os = "macos")]
        let reopen = reopen::Reopen::new(context.clone(), sender.clone());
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
                "about" => Action::About,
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
            #[cfg(target_os = "macos")]
            _reopen: reopen,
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

/// macOS starts no second process for an app that runs. Opening Huda in the Dock, the Finder or
/// Spotlight sends this event instead, and AppKit's own answer leaves a hidden window hidden.
#[cfg(target_os = "macos")]
mod reopen {
    use super::Action;
    use eframe::egui;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{AnyThread, DefinedClass, class, define_class, msg_send, sel};
    use std::sync::mpsc::SyncSender;

    const CORE_SUITE: u32 = u32::from_be_bytes(*b"aevt");
    const REOPEN: u32 = u32::from_be_bytes(*b"rapp");

    struct Window {
        context: egui::Context,
        events: SyncSender<Action>,
    }

    define_class!(
        // SAFETY: NSObject asks nothing of its subclasses, and `Handler` has no `Drop`.
        #[unsafe(super(NSObject))]
        #[name = "HudaReopenHandler"]
        #[ivars = Window]
        struct Handler;

        impl Handler {
            #[unsafe(method(reopen:reply:))]
            fn reopen(&self, _event: Option<&AnyObject>, _reply: Option<&AnyObject>) {
                let window = self.ivars();
                let _ = window.events.try_send(Action::Show);
                window.context.request_repaint();
            }
        }
    );

    /// Shows the window on that event for as long as it lives. The event manager does not keep
    /// its handlers alive.
    pub struct Reopen {
        _handler: Retained<Handler>,
    }
    impl Reopen {
        pub fn new(context: egui::Context, events: SyncSender<Action>) -> Self {
            let handler = Handler::alloc().set_ivars(Window { context, events });
            // SAFETY: the signature of `init` of NSObject.
            let handler: Retained<Handler> = unsafe { msg_send![super(handler), init] };
            // SAFETY: the handler has a method of this name with the two arguments the manager
            // gives, and it is registered only while it lives.
            unsafe {
                let _: () = msg_send![
                    manager(),
                    setEventHandler: &*handler,
                    andSelector: sel!(reopen:reply:),
                    forEventClass: CORE_SUITE,
                    andEventID: REOPEN,
                ];
            }
            Self { _handler: handler }
        }
    }
    impl Drop for Reopen {
        fn drop(&mut self) {
            // SAFETY: the signature of this method of NSAppleEventManager.
            unsafe {
                let _: () = msg_send![
                    manager(),
                    removeEventHandlerForEventClass: CORE_SUITE,
                    andEventID: REOPEN,
                ];
            }
        }
    }
    fn manager() -> &'static AnyObject {
        // SAFETY: the one manager of the process, which is never released.
        unsafe { msg_send![class!(NSAppleEventManager), sharedAppleEventManager] }
    }

    #[test]
    fn opening_huda_again_asks_for_its_window() {
        // A process that sends an event to itself gets it at once, without another process.
        let open_again = || unsafe {
            let event = class!(NSAppleEventDescriptor);
            let this: Retained<AnyObject> = msg_send![event, currentProcessDescriptor];
            let event: Retained<AnyObject> = msg_send![
                event,
                appleEventWithEventClass: CORE_SUITE,
                eventID: REOPEN,
                targetDescriptor: &*this,
                returnID: -1_i16,
                transactionID: 0_i32,
            ];
            let wait_for_reply = 3_usize;
            let _: Option<Retained<AnyObject>> = msg_send![
                &*event,
                sendEventWithOptions: wait_for_reply,
                timeout: 5.0_f64,
                error: std::ptr::null_mut::<*mut AnyObject>(),
            ];
        };
        let (sender, events) = std::sync::mpsc::sync_channel(4);
        let reopen = Reopen::new(egui::Context::default(), sender);
        open_again();
        assert!(matches!(events.try_recv(), Ok(Action::Show)));
        drop(reopen);
        open_again();
        assert!(events.try_recv().is_err());
    }
}

/// The macOS menu bar. Without one of its own, an app's menu is named after its executable file,
/// which would read "Quit huda-desktop". About opens Huda's own window, because the system's panel has
/// no room for the notes of a release. View goes to every area, and Window has the system's own
/// commands. Other systems have no application menu bar, so there is nothing to build there; the
/// sidebar has About instead.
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
            use tray_icon::menu::{Submenu, accelerator::Accelerator};
            let failed = |_| Error::new("MENU_UNAVAILABLE", "Cannot create the application menu");
            let about = MenuItem::with_id("about", locale.get(&m::MENU_ABOUT), true, None);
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
                    &about,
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
