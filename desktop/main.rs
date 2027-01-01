#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
//! Native client: no SQLite connection, publication policy, model, or provider logic in the UI.
mod about;
mod bidi;
#[cfg(test)]
mod changelog;
mod clients;
mod graph;
mod i18n;
mod release_notes;
mod results;
mod shell;
mod startup;
mod theme;
mod widgets;

use clap::Parser;
use eframe::egui;
use huda::runtime::{
    Profile,
    ipc::{Client, Credential},
};
use i18n::{Language, Languages, Text, messages as m};
use serde_json::{Value, json};
use startup::Registration;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Space,
    Ask,
    Editor,
    Sources,
    Integrations,
    Clients,
    Diagnostics,
    Settings,
}
impl Tab {
    /// The sidebar: two levels at most, and nothing critical at its bottom.
    const GROUPS: [(&'static m::Message, &'static [Tab]); 3] = [
        (&m::NAV_KNOWLEDGE, &[Tab::Space, Tab::Ask, Tab::Editor]),
        (
            &m::NAV_CONNECTIONS,
            &[Tab::Sources, Tab::Integrations, Tab::Clients],
        ),
        (&m::NAV_SYSTEM, &[Tab::Diagnostics, Tab::Settings]),
    ];
    /// In sidebar order, which Command and a digit follow.
    const ORDER: [Tab; 8] = [
        Tab::Space,
        Tab::Ask,
        Tab::Editor,
        Tab::Sources,
        Tab::Integrations,
        Tab::Clients,
        Tab::Diagnostics,
        Tab::Settings,
    ];
    const fn title(self) -> &'static m::Message {
        match self {
            Tab::Space => &m::SPACE_TITLE,
            Tab::Ask => &m::ASK_TITLE,
            Tab::Editor => &m::EDITOR_TITLE,
            Tab::Sources => &m::SOURCES_TITLE,
            Tab::Integrations => &m::INTEGRATIONS_TITLE,
            Tab::Clients => &m::CLIENTS_TITLE,
            Tab::Diagnostics => &m::DIAGNOSTICS_TITLE,
            Tab::Settings => &m::SETTINGS_TITLE,
        }
    }
    const fn subtitle(self) -> &'static m::Message {
        match self {
            Tab::Space => &m::SPACE_SUBTITLE,
            Tab::Ask => &m::ASK_SUBTITLE,
            Tab::Editor => &m::EDITOR_SUBTITLE,
            Tab::Sources => &m::SOURCES_SUBTITLE,
            Tab::Integrations => &m::INTEGRATIONS_SUBTITLE,
            Tab::Clients => &m::CLIENTS_SUBTITLE,
            Tab::Diagnostics => &m::DIAGNOSTICS_SUBTITLE,
            Tab::Settings => &m::SETTINGS_SUBTITLE,
        }
    }
    /// What the native menus call it.
    const fn menu_id(self) -> &'static str {
        self.title().id
    }
    /// The others ask the Core nothing, so they have neither an answer nor a need for setup.
    const fn asks_the_core(self) -> bool {
        !matches!(self, Tab::Clients | Tab::Settings)
    }
    const fn icon(self) -> widgets::Icon {
        match self {
            Tab::Space => widgets::Icon::Relation,
            Tab::Ask => widgets::Icon::Ask,
            Tab::Editor => widgets::Icon::Editor,
            Tab::Sources => widgets::Icon::Sources,
            Tab::Integrations => widgets::Icon::Integrations,
            Tab::Clients => widgets::Icon::Clients,
            Tab::Diagnostics => widgets::Icon::Diagnostics,
            Tab::Settings => widgets::Icon::Settings,
        }
    }
}
/// Below this width the sidebar keeps only its icons, so the content keeps its room.
const COMPACT_WIDTH: f32 = 760.0;
/// The sidebar with names, and with icons only. On macOS the narrow one still holds all three
/// window controls.
const SIDEBAR: f32 = 216.0;
const SIDEBAR_ICONS: f32 = if cfg!(target_os = "macos") {
    84.0
} else {
    60.0
};
/// How often a window that rests looks at the system's languages and for a second launch.
const TICK: std::time::Duration = std::time::Duration::from_secs(1);
/// A window with its title bar overlaid leaves this much for the window controls.
const TITLE_BAR: f32 = if cfg!(target_os = "macos") {
    30.0
} else {
    10.0
};
/// Says which language a window is in and which way it runs. Everything in it inherits both, its
/// dialogs and menus too.
fn describe_window(context: &egui::Context, language: Language) {
    context.accesskit_node_builder(egui::accesskit_root_id(), |node| {
        node.set_language(language.id());
        node.set_text_direction(if language.is_rtl() {
            egui::accesskit::TextDirection::RightToLeft
        } else {
            egui::accesskit::TextDirection::LeftToRight
        });
    });
}
/// What an area that runs operations holds. Each has its own, so an input written for one area is
/// never run from another.
struct Form {
    operation: String,
    draft: String,
    /// The authorization of this operation with this input. It lasts for one request.
    confirmed: bool,
}
impl Form {
    fn new(operation: &str) -> Self {
        Self {
            operation: operation.to_owned(),
            draft: "{}".to_owned(),
            confirmed: false,
        }
    }
    fn writes(&self) -> bool {
        huda::api::contracts::OPERATIONS
            .iter()
            .any(|op| op.name == self.operation && !op.read_only)
    }
}
/// What Sources and Integrations offer. The Editor has every operation.
const SOURCE_OPERATIONS: [&str; 9] = [
    "get_knowledge_providers",
    "set_provider_policy",
    "admit_source",
    "ingest_source",
    "get_source",
    "withdraw_source",
    "expand_knowledge",
    "get_job",
    "cancel_job",
];
const INTEGRATION_OPERATIONS: [&str; 8] = [
    "bridge_status",
    "configure_bridge",
    "capture_bridge",
    "status",
    "set_offline",
    "add_principal",
    "revoke_principal",
    "set_storage_quota",
];
struct Desktop {
    client: Client,
    clients: clients::Panel,
    about: about::About,
    tab: Tab,
    /// The person chose the sidebar without its names.
    sidebar_collapsed: bool,
    editor: Form,
    sources: Form,
    integrations: Form,
    question: String,
    language: String,
    expansion: String,
    results: results::Results,
    pending: Option<mpsc::Receiver<Answer>>,
    cancellation: Arc<AtomicBool>,
    /// The setup step the helper is running; requests, unlike setup, can be cancelled.
    pending_setup: Option<Setup>,
    /// The pending request adds an entity's relations to the answer on screen.
    pending_expansion: bool,
    /// The step a request or an earlier step found this profile to need: a credential is missing
    /// or no longer accepted, or an earlier Huda made the database. The app offers that step
    /// rather than a reason with no way forward.
    needs: Option<Setup>,
    tray: Option<shell::Tray>,
    /// Kept for the process: macOS drops a menu bar whose owner is gone.
    app_menu: Option<shell::AppMenu>,
    shell_started: bool,
    background_requested: bool,
    keep_running: bool,
    quitting: bool,
    /// The Core is being stopped; the desktop quits once it has.
    stopping: Option<mpsc::Receiver<huda::error::Result<()>>>,
    /// Why the Core was not stopped the last time.
    stop_failed: Option<huda::error::Error>,
    startup_state: Option<Registration>,
    startup_pending: Option<mpsc::Receiver<huda::error::Result<Registration>>>,
    shell_status: Text,
    languages: Languages,
    language_checked: std::time::Instant,
    /// Why the last choice of a language is not saved.
    language_error: Option<huda::error::Error>,
    /// A relaunch marker that cannot be read is reported once, not every second.
    activation_failed: bool,
    context: egui::Context,
    /// Held for the process lifetime so repeated launches do not create duplicate trays.
    _instance: huda::runtime::profile::Lease,
}
impl Desktop {
    fn new(
        profile: Profile,
        background: bool,
        context: egui::Context,
        instance: huda::runtime::profile::Lease,
        system: fn() -> Vec<String>,
    ) -> Self {
        let languages = Languages::load(Some(&profile), system);
        i18n::show(&context, languages.locale());
        Self {
            clients: clients::Panel::new(profile.clone(), context.clone()),
            client: Client::new(profile, "owner", true),
            about: about::About::default(),
            tab: Tab::Space,
            sidebar_collapsed: false,
            editor: Form::new("explore_relations"),
            sources: Form::new(SOURCE_OPERATIONS[0]),
            integrations: Form::new(INTEGRATION_OPERATIONS[0]),
            question: String::new(),
            language: "en".into(),
            expansion: "off".into(),
            results: results::Results::new(),
            pending: None,
            cancellation: Arc::new(AtomicBool::new(false)),
            pending_setup: None,
            pending_expansion: false,
            needs: None,
            tray: None,
            app_menu: None,
            shell_started: false,
            background_requested: background,
            keep_running: background,
            quitting: false,
            stopping: None,
            stop_failed: None,
            startup_state: None,
            startup_pending: None,
            shell_status: Text::from(&m::LOGIN_UNCHECKED),
            languages,
            language_checked: std::time::Instant::now(),
            language_error: None,
            activation_failed: false,
            context,
            _instance: instance,
        }
    }
    /// Nothing in the Core can answer before setup, so a request would only fail with a reason
    /// about the secret store, which is not where the problem is.
    fn setup(&self) -> Option<Setup> {
        if !self.client.profile.database().exists() {
            Some(Setup::Initialize)
        } else {
            self.needs
        }
    }
    fn needs_setup(&self) -> bool {
        self.setup().is_some()
    }
    fn submit(&mut self, operation: &str, input: Value) {
        if self.pending.is_some() {
            return;
        }
        if !self.client.profile.database().exists() {
            self.results.attention(&m::SETUP_NEEDED);
            return;
        }
        self.pending_setup = None;
        self.pending_expansion = false;
        let (sender, receiver) = mpsc::sync_channel(1);
        let client = self.client.clone();
        let operation = operation.to_owned();
        self.cancellation = Arc::new(AtomicBool::new(false));
        let cancel = self.cancellation.clone();
        let context = self.context.clone();
        std::thread::spawn(move || {
            let _ = sender.send(request(&client, &operation, input, cancel));
            context.request_repaint();
        });
        self.pending = Some(receiver);
        self.withdraw_authorizations();
    }
    /// An authorization is for one request. Whatever is sent next needs its own, in every area.
    fn withdraw_authorizations(&mut self) {
        for form in [&mut self.editor, &mut self.sources, &mut self.integrations] {
            form.confirmed = false;
        }
    }
    fn poll(&mut self) {
        if let Some(receiver) = &self.pending {
            match receiver.try_recv() {
                Ok(answer) => {
                    self.answered(answer);
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.results.message(&m::REQUEST_STOPPED);
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }
}
impl Desktop {
    /// Adds an entity's relations to the graph on screen.
    fn expand(&mut self, expand: &results::Expand) {
        if self.pending.is_some() {
            return;
        }
        self.submit("explore_relations", expand.request());
        self.pending_expansion = self.pending.is_some();
    }
    fn answered(&mut self, answer: Answer) {
        let expansion = std::mem::take(&mut self.pending_expansion);
        match (self.pending_setup.take(), answer) {
            (Some(_), Answer::Done(Ok(_))) => {
                self.needs = None;
                // The helper issued new credentials; read them, not the ones read before.
                self.client.forget_credential();
                self.results.message(&m::SETUP_READY);
            }
            (_, Answer::Done(Err(error))) if error.code == huda::storage::UPGRADE_REQUIRED => {
                self.needs = Some(Setup::Upgrade);
                self.results.attention(&m::UPGRADE_NEEDED);
            }
            (Some(setup), Answer::Done(error)) => {
                // An initialization that failed after creating the database is finished by
                // Restore Access, so that is what the profile offers next. An upgrade that failed
                // changed nothing and is still needed.
                self.needs = match setup {
                    Setup::Upgrade => Some(setup),
                    Setup::Initialize | Setup::Restore => {
                        let created = self.client.profile.database().exists();
                        created.then_some(Setup::Restore)
                    }
                };
                self.results.set(error);
            }
            (_, Answer::Lost) => {
                self.needs = Some(Setup::Restore);
                self.results.attention(&m::RESTORE_NEEDED);
            }
            (None, Answer::Done(result)) => {
                self.needs = None;
                if expansion {
                    self.results.merge(result);
                } else {
                    self.results.set(result);
                }
            }
        }
    }
    fn startup_request(&mut self, requested: Option<bool>) {
        if self.startup_pending.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::sync_channel(1);
        let context = self.context.clone();
        std::thread::spawn(move || {
            let _ = sender.send(startup::apply(requested));
            context.request_repaint();
        });
        self.startup_pending = Some(receiver);
        self.shell_status = Text::from(&m::LOGIN_CHECKING);
    }
    fn quit(&mut self, context: &egui::Context) {
        self.quitting = true;
        context.send_viewport_cmd(egui::ViewportCommand::Close);
    }
    /// Stops the shared Core first, then quits. If the Core refuses, the desktop stays and says why.
    fn quit_with_core(&mut self) {
        if self.stopping.is_some() {
            return;
        }
        self.stop_failed = None;
        self.cancellation.store(true, Ordering::Release);
        let client = self.client.clone();
        let context = self.context.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let _ = sender.send(client.stop_core());
            context.request_repaint();
        });
        self.stopping = Some(receiver);
    }
    fn poll_stopping(&mut self, context: &egui::Context) {
        let Some(receiver) = &self.stopping else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(())) => {
                self.stopping = None;
                self.quit(context);
            }
            Ok(Err(error)) => {
                self.stopping = None;
                // The reason is beside the command, which the tray menu has as well. The answer
                // on screen stays.
                self.stop_failed = Some(error);
                self.tab = Tab::Settings;
                shell::show(context);
            }
            Err(mpsc::TryRecvError::Disconnected) => self.stopping = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
    fn run_setup(&mut self, setup: Setup) {
        if self.pending.is_some() {
            return;
        }
        // Setup can display an OS-secret-store prompt; it is not a cancellable IPC request.
        self.pending_setup = Some(setup);
        let profile = self.client.profile.clone();
        let context = self.context.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            // Setup delegates to the fixed helper. The GUI never opens SQLite.
            let result = (|| -> huda::error::Result<Value> {
                let output = huda::runtime::helper::command()?
                    .arg("--profile")
                    .arg(profile.directory())
                    .args(setup.arguments())
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::piped())
                    .output()?;
                if output.status.success() {
                    Ok(json!({"ready": true}))
                } else {
                    Err(helper_error(&output.stderr, setup))
                }
            })();
            let _ = sender.send(Answer::Done(result));
            context.request_repaint();
        });
        self.pending = Some(receiver);
    }
}
/// What a request found.
enum Answer {
    /// What the Core answered, or why it could not be asked. A secret store that is locked or
    /// failing ends here: its own reason says what to do.
    Done(huda::error::Result<Value>),
    /// The credential is missing from the OS secret store, or the profile no longer accepts it.
    /// Only Restore Access fixes that.
    Lost,
}
/// Sends one request, reading the credential first, so a missing one is told apart from a store
/// that refuses access without asking the store twice.
fn request(client: &Client, operation: &str, input: Value, cancel: Arc<AtomicBool>) -> Answer {
    // A cancelled request never reads secrets; the client reports the cancellation.
    if !cancel.load(Ordering::Acquire) {
        match client.credential() {
            Ok(Credential::Stored) => {}
            Ok(Credential::Missing) => return Answer::Lost,
            Err(error) => return Answer::Done(Err(error)),
        }
    }
    match client.invoke_cancelled(operation, input, cancel) {
        // The Core refused the stored credential, even after the client read it again.
        Err(error) if error.code == "AUTH_REQUIRED" => Answer::Lost,
        result => Answer::Done(result),
    }
}
/// The one setup step a profile can need. The helper runs it, never the GUI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Setup {
    /// No database yet: create the profile and its credentials.
    Initialize,
    /// A credential is missing or no longer accepted: issue new ones where needed.
    Restore,
    /// An earlier Huda made the database: keep a backup and bring it to this version's schema.
    Upgrade,
}
impl Setup {
    fn arguments(self) -> &'static [&'static str] {
        match self {
            Self::Initialize => &["init"],
            Self::Restore => &["credentials", "restore"],
            Self::Upgrade => &["upgrade"],
        }
    }
    /// The same step in a terminal, which shows a reason the helper could not give.
    fn command(self) -> &'static str {
        match self {
            Self::Initialize => "huda init",
            Self::Restore => "huda credentials restore",
            Self::Upgrade => "huda upgrade",
        }
    }
    fn title(self) -> &'static m::Message {
        match self {
            Self::Initialize => &m::INITIALIZE_TITLE,
            Self::Restore => &m::RESTORE_TITLE,
            Self::Upgrade => &m::UPGRADE_TITLE,
        }
    }
    fn detail(self) -> &'static m::Message {
        match self {
            Self::Initialize => &m::INITIALIZE_DETAIL,
            Self::Restore => &m::RESTORE_DETAIL,
            Self::Upgrade => &m::UPGRADE_DETAIL,
        }
    }
    fn action(self) -> &'static m::Message {
        match self {
            Self::Initialize => &m::INITIALIZE_ACTION,
            Self::Restore => &m::RESTORE_ACTION,
            Self::Upgrade => &m::UPGRADE_ACTION,
        }
    }
    fn progress(self) -> &'static m::Message {
        match self {
            Self::Initialize => &m::INITIALIZE_PROGRESS,
            Self::Restore => &m::RESTORE_PROGRESS,
            Self::Upgrade => &m::UPGRADE_PROGRESS,
        }
    }
}
/// The reason the helper gave. It prints one redacted JSON error, which names no path, token or
/// payload, so it can be shown as it is. Anything else gets a reason that still says what to do, in
/// the English that errors are written in; `i18n` knows both sentences.
fn helper_error(stderr: &[u8], setup: Setup) -> huda::error::Error {
    const MAX: usize = 4096;
    let text = String::from_utf8_lossy(&stderr[..stderr.len().min(MAX)]);
    text.lines()
        .rev()
        .find_map(|line| {
            let value: Value = serde_json::from_str(line).ok()?;
            serde_json::from_value(value.get("error")?.clone()).ok()
        })
        .unwrap_or_else(|| {
            huda::error::Error::new(
                "SETUP_FAILED",
                &format!(
                    "{} did not complete. Run {} in a terminal to see why; do not delete an existing profile",
                    setup.action().english[0],
                    setup.command()
                ),
            )
        })
}
impl eframe::App for Desktop {
    fn logic(&mut self, context: &egui::Context, _: &mut eframe::Frame) {
        self.keep_running_after_close(context, self.tray.is_some());
        self.poll();
        self.clients.poll();
        if !self.shell_started {
            self.shell_started = true;
            let locale = i18n::of(context);
            match shell::Tray::create(context, &locale) {
                Ok(tray) => {
                    self.tray = Some(tray);
                    if self.background_requested {
                        shell::background(context);
                    }
                }
                Err(error) => {
                    self.results.message(error);
                    shell::show(context);
                }
            }
            // Only after the event loop runs: it replaces the menu macOS would otherwise name
            // after the executable file.
            self.create_menu(&locale);
            self.startup_request(None); // Read only; never enables autostart on launch.
        }
        if let Some(receiver) = &self.startup_pending {
            match receiver.try_recv() {
                Ok(result) => {
                    match result {
                        Ok(state) => {
                            self.startup_state = Some(state);
                            self.shell_status = Text::from(match state {
                                Registration::On => &m::LOGIN_ON,
                                Registration::Off => &m::LOGIN_OFF,
                                Registration::Elsewhere => &m::LOGIN_ELSEWHERE,
                            });
                        }
                        Err(error) => {
                            self.startup_state = None;
                            self.shell_status = error.into();
                        }
                    }
                    self.startup_pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.startup_state = None;
                    self.startup_pending = None;
                    self.shell_status = Text::from(&m::LOGIN_UNKNOWN);
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let events = self
            .tray
            .as_ref()
            .map(|tray| tray.drain())
            .unwrap_or_default();
        for event in events {
            match event {
                shell::Action::Show => shell::show(context),
                shell::Action::Open(tab) => {
                    self.tab = tab;
                    shell::show(context);
                }
                shell::Action::About => self.about.open(context),
                shell::Action::Sidebar => self.toggle_sidebar(context),
                shell::Action::Startup => {
                    if let Some(state) = self.startup_state {
                        self.startup_request(Some(state != Registration::On));
                    }
                }
                shell::Action::Quit => self.quit(context),
                shell::Action::QuitWithCore => self.quit_with_core(),
            }
        }
        self.poll_stopping(context);
        if let Some(tray) = &self.tray {
            let on = self.startup_state.map(|state| state == Registration::On);
            tray.startup_state(on, self.startup_pending.is_some());
        }
        // A second launch cannot reach this process directly; it leaves an activation marker
        // in the profile directory and exits. Poll it slowly so a hidden window stays reachable.
        match self.client.profile.take_desktop_activation() {
            Ok(true) => shell::show(context),
            Ok(false) => {}
            Err(error) if !self.activation_failed => {
                self.activation_failed = true;
                self.shell_status = Text::With(&m::RELAUNCH_FAILED, vec![("error", error.into())]);
            }
            Err(_) => {}
        }
        self.follow_system_language(context);
        context.request_repaint_after(TICK);
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.cancellation.store(true, Ordering::Release);
        let _ = self.tray.take(); // Release only the desktop's tray, not a shared Core.
    }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.body(ui);
    }
}
impl Desktop {
    /// Keeps Huda in the tray when its window is closed. This belongs to `logic`, because eframe
    /// runs nothing else for a minimized window, which can be closed from the taskbar, and closes
    /// the app unless this pass says otherwise. Each close request is in the input of one pass.
    fn keep_running_after_close(&self, context: &egui::Context, tray: bool) {
        if !self.quitting
            && self.keep_running
            && tray
            && context.input(|input| input.viewport().close_requested())
        {
            context.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            shell::background(context);
        }
    }
    /// Puts the window and the native menus in the language that applies now. The views keep
    /// their state: only their words and their direction change.
    fn show_language(&mut self, context: &egui::Context) {
        i18n::show(context, self.languages.locale());
        let locale = i18n::of(context);
        if let Some(tray) = &self.tray {
            tray.relabel(&locale);
        }
        if self.app_menu.is_some() {
            self.create_menu(&locale);
        }
    }
    fn create_menu(&mut self, locale: &i18n::Locale) {
        match shell::AppMenu::create(locale, self.sidebar_collapsed) {
            Ok(menu) => self.app_menu = menu,
            Err(error) => self.shell_status = error.into(),
        }
    }
    fn toggle_sidebar(&mut self, context: &egui::Context) {
        self.sidebar_collapsed.toggle();
        if let Some(menu) = &self.app_menu {
            menu.sidebar(&i18n::of(context), self.sidebar_collapsed);
        }
    }
    /// Automatic follows a change of the system's languages. A frame may come much sooner than
    /// the next look at them.
    fn follow_system_language(&mut self, context: &egui::Context) {
        if self.language_checked.elapsed() >= TICK {
            self.language_checked = std::time::Instant::now();
            if self.languages.refresh() {
                self.show_language(context);
            }
        }
    }
    fn choose_language(&mut self, context: &egui::Context, choice: Option<Language>) {
        self.language_error = self.languages.choose(&self.client.profile, choice).err();
        self.show_language(context);
        // The rest of this frame would still be in the language before.
        context.request_discard("The language changed");
    }
    fn body(&mut self, ui: &mut egui::Ui) {
        let context = ui.ctx().clone();
        describe_window(&context, i18n::of(&context).language());
        self.shortcuts(&context);
        self.sidebar_ui(ui);
        let palette = theme::palette(&context);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palette.window)
                    .inner_margin(egui::Margin {
                        top: TITLE_BAR as i8 + 6,
                        ..egui::Margin::ZERO
                    }),
            )
            .show(ui, |ui| {
                ui.with_layout(widgets::column(ui.ctx()), |ui| self.detail_ui(ui));
            });
        widgets::focus_ring(&context);
        self.about.show(&context);
    }
    fn shortcuts(&mut self, context: &egui::Context) {
        use egui::{Key, Modifiers};
        const DIGITS: [Key; 8] = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
        ];
        context.input_mut(|input| {
            for (key, tab) in DIGITS.into_iter().zip(Tab::ORDER) {
                if input.consume_key(Modifiers::COMMAND, key) {
                    self.tab = tab;
                }
            }
            if input.consume_key(Modifiers::COMMAND, Key::Comma) {
                self.tab = Tab::Settings;
            }
        });
    }
    fn sidebar_ui(&mut self, ui: &mut egui::Ui) {
        let palette = theme::palette(ui.ctx());
        let narrow = ui.available_width() < COMPACT_WIDTH;
        let compact = narrow || self.sidebar_collapsed;
        let t = i18n::of(ui.ctx());
        // At the edge the language starts from.
        let panel = if t.is_rtl() {
            egui::Panel::right("sidebar")
        } else {
            egui::Panel::left("sidebar")
        };
        panel
            .resizable(false)
            .exact_size(if compact { SIDEBAR_ICONS } else { SIDEBAR })
            .frame(
                egui::Frame::new()
                    .fill(palette.sidebar)
                    .inner_margin(egui::Margin {
                        left: 10,
                        right: 10,
                        top: TITLE_BAR as i8 + 6,
                        bottom: 10,
                    }),
            )
            .show(ui, |ui| {
                ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                    node.set_role(egui::accesskit::Role::Navigation);
                    node.set_label(t.get(&m::NAV_AREAS));
                });
                ui.with_layout(widgets::column(ui.ctx()), |ui| {
                    self.areas_ui(ui, compact, narrow);
                });
            });
    }
    fn areas_ui(&mut self, ui: &mut egui::Ui, compact: bool, narrow: bool) {
        let palette = theme::palette(ui.ctx());
        let t = i18n::of(ui.ctx());
        let mut toggled = false;
        if narrow {
            // There is no room for the names, so there is nothing to choose.
            ui.vertical_centered(|ui| widgets::monogram(ui, theme::CONTROL));
        } else {
            let name = t.get(if compact {
                &m::NAV_EXPAND
            } else {
                &m::NAV_COLLAPSE
            });
            let mut toggle = |ui: &mut egui::Ui| {
                let button = widgets::icon_button(ui, widgets::Icon::Sidebar, name);
                toggled = button.clicked();
                widgets::hint(button, name);
            };
            if compact {
                ui.vertical_centered(toggle);
            } else {
                widgets::row_with_trailing(
                    ui,
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            widgets::monogram(ui, 20.0);
                            let name = egui::RichText::new(huda::APP_NAME);
                            widgets::label(ui, name.font(theme::title()));
                        });
                    },
                    &mut toggle,
                );
            }
        }
        if toggled {
            self.toggle_sidebar(&ui.ctx().clone());
        }
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.add_space(6.0);
        for (title, tabs) in Tab::GROUPS {
            ui.add_space(12.0);
            if !compact {
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = 18.0;
                    ui.add_space(8.0);
                    widgets::label(
                        ui,
                        egui::RichText::new(t.get(title))
                            .font(theme::group_title())
                            .color(palette.secondary),
                    );
                });
                ui.add_space(2.0);
            }
            for tab in tabs {
                let selected = self.tab == *tab;
                if widgets::sidebar_row(ui, tab.icon(), t.get(tab.title()), selected, compact)
                    .clicked()
                {
                    self.tab = *tab;
                }
            }
        }
        // Where a menu bar has it, it is there and only there.
        if self.app_menu.is_none()
            && widgets::sidebar_row(
                ui,
                widgets::Icon::Info,
                t.get(&m::MENU_ABOUT),
                false,
                compact,
            )
            .clicked()
        {
            self.about.open(ui.ctx());
        }
    }
    fn detail_ui(&mut self, ui: &mut egui::Ui) {
        if self.tab == Tab::Clients {
            self.clients.open();
        }
        let t = i18n::of(ui.ctx());
        let tab = self.tab;
        widgets::pinned(ui, |ui| {
            let (title, subtitle) = (t.get(tab.title()), t.get(tab.subtitle()));
            widgets::page_header(ui, title, subtitle, |ui| match tab {
                Tab::Space => self.space_actions(ui),
                Tab::Clients => self.clients.actions(ui),
                _ => {}
            });
            self.progress_ui(ui);
        });
        let expand = widgets::page(ui, tab.title().id, |ui, sight| {
            if self.pending.is_some() {
                ui.disable();
            }
            // Every area that asks the Core offers setup first, not only Relation Space.
            let needs_setup = self.needs_setup();
            if needs_setup && tab.asks_the_core() {
                self.setup_ui(ui);
            }
            match tab {
                Tab::Space => {}
                Tab::Ask => self.ask_ui(ui),
                Tab::Editor | Tab::Sources | Tab::Integrations => self.operation_ui(ui),
                Tab::Clients => self.clients.ui(ui),
                Tab::Diagnostics => self.diagnostics_ui(ui),
                Tab::Settings => self.settings_ui(ui),
            }
            if !tab.asks_the_core() {
                return None;
            }
            if self.results.is_empty() && !needs_setup {
                let (title, detail) = if tab == Tab::Space {
                    (&m::SPACE_EMPTY, Some(t.get(&m::SPACE_EMPTY_DETAIL)))
                } else {
                    (&m::RESULT_NONE, None)
                };
                widgets::empty(ui, sight, tab.icon(), t.get(title), detail);
            }
            self.results.ui(ui, sight)
        });
        if let Some(expand) = expand {
            self.expand(&expand);
        }
    }
    /// What the Core is being asked, and the way to stop it, above whatever is on screen.
    fn progress_ui(&mut self, ui: &mut egui::Ui) {
        if self.pending.is_none() {
            return;
        }
        let t = i18n::of(ui.ctx());
        widgets::section(ui, None, |section| {
            section.row(|ui| {
                widgets::row_with_trailing(
                    ui,
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.add(egui::Spinner::new().size(16.0));
                            let progress = self
                                .pending_setup
                                .map_or(&m::REQUEST_PROGRESS, Setup::progress);
                            widgets::label(ui, t.get(progress));
                        });
                    },
                    |ui| {
                        // Setup, unlike a request, cannot be cancelled.
                        let request = self.pending_setup.is_none();
                        if widgets::button_enabled(ui, request, t.get(&m::REQUEST_CANCEL)).clicked()
                        {
                            self.cancellation.store(true, Ordering::Release);
                        }
                    },
                );
            });
        });
    }
    /// Relation Space can show nothing before setup, so there the step fills the area. Elsewhere
    /// it is a row above the area's own controls.
    fn setup_ui(&mut self, ui: &mut egui::Ui) {
        let Some(setup) = self.setup() else {
            return;
        };
        let t = i18n::of(ui.ctx());
        let (title, detail) = (t.get(setup.title()), t.get(setup.detail()));
        let action = t.get(setup.action());
        let mut chosen = false;
        if self.tab == Tab::Space {
            chosen = widgets::first_step(ui, title, detail, action);
        } else {
            widgets::section(ui, None, |section| {
                section.row(|ui| {
                    widgets::row_with_trailing(
                        ui,
                        |ui| {
                            widgets::row_title(ui, title);
                            widgets::row_detail(ui, detail);
                        },
                        |ui| chosen = widgets::primary_button(ui, action).clicked(),
                    );
                });
            });
        }
        if chosen {
            self.run_setup(setup);
        }
    }
    fn space_actions(&mut self, ui: &mut egui::Ui) {
        let t = i18n::of(ui.ctx());
        if self.pending.is_some() {
            ui.disable();
        }
        if widgets::button(ui, t.get(&m::SPACE_TYPES)).clicked() {
            self.submit("list_relation_types", json!({}));
        }
        if widgets::button(ui, t.get(&m::SPACE_PROPOSALS)).clicked() {
            self.submit("list_proposals", json!({}));
        }
        // One primary action: before setup, that is setup.
        let explore = t.get(&m::SPACE_EXPLORE);
        let explore = if self.needs_setup() {
            widgets::button(ui, explore)
        } else {
            widgets::primary_button(ui, explore)
        };
        if explore.clicked() {
            self.submit("explore_relations", json!({}));
        }
    }
    /// One composer: the question, how to answer it, and the button that asks.
    fn ask_ui(&mut self, ui: &mut egui::Ui) {
        let t = i18n::of(ui.ctx());
        let palette = theme::palette(ui.ctx());
        let id = ui.make_persistent_id("question");
        let ready = !self.question.trim().is_empty();
        // Return starts a new line in the question, so asking takes Command as well.
        let shortcut = |input: &mut egui::InputState| {
            input.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)
        };
        let mut ask = ui.input_mut(shortcut) && ready;
        let card = widgets::card(palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let example = bidi::hint(ui, t.get(&m::ASK_EXAMPLE));
            let question = bidi::field(ui, id, &mut self.question, bidi::Kind::Text, |field| {
                field
                    .hint_text(example)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(14, 12)))
            });
            widgets::labelled(&question, t.get(&m::ASK_QUESTION));
            let options = egui::Margin {
                left: 14,
                right: 10,
                top: 0,
                bottom: 10,
            };
            egui::Frame::new().inner_margin(options).show(ui, |ui| {
                widgets::row_with_trailing(
                    ui,
                    |ui| self.ask_options(ui),
                    |ui| {
                        let button =
                            |ui: &mut egui::Ui| widgets::primary_button(ui, t.get(&m::ASK_TITLE));
                        ask |= ui.add_enabled(ready, button).clicked();
                    },
                );
            });
            question
        });
        widgets::shaped(&card.inner, card.response.rect, theme::SECTION_CORNER);
        ui.add_space(4.0);
        widgets::footnote(ui, t.get(&m::ASK_HINT));
        ui.add_space(12.0);
        if ask {
            self.submit(
                "ask_huda",
                json!({"question": self.question, "language": self.language, "expansion_mode": self.expansion}),
            );
        }
    }
    fn ask_options(&mut self, ui: &mut egui::Ui) {
        let t = i18n::of(ui.ctx());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let color = theme::palette(ui.ctx()).secondary;
            let caption = egui::RichText::new(t.get(&m::ASK_LANGUAGE)).color(color);
            let caption = widgets::label(ui, caption);
            let id = ui.make_persistent_id("answer-language");
            let frame = widgets::field_frame(ui, id);
            let language = egui::TextEdit::singleline(&mut self.language)
                .id(id)
                .desired_width(48.0)
                .min_size(egui::vec2(0.0, theme::CONTROL))
                .frame(frame);
            let language = ui.add(language).labelled_by(caption.id);
            widgets::shaped(&language, language.rect, theme::CORNER);
            let research = [
                ("off", &m::ASK_RESEARCH_OFF),
                ("suggest", &m::ASK_RESEARCH_SUGGEST),
                ("auto", &m::ASK_RESEARCH_AUTO),
            ]
            .map(|(value, label)| (value.to_owned(), t.get(label).to_owned()));
            widgets::picker(
                ui,
                "expansion",
                t.get(&m::ASK_RESEARCH),
                120.0,
                &mut self.expansion,
                &research,
            );
        });
    }
    /// The form of the area on screen and the operations it offers.
    fn form(&mut self) -> (&mut Form, Vec<(String, String)>) {
        let named = |name: &str| (name.to_owned(), name.to_owned());
        match self.tab {
            Tab::Sources => (
                &mut self.sources,
                SOURCE_OPERATIONS.into_iter().map(named).collect(),
            ),
            Tab::Integrations => (
                &mut self.integrations,
                INTEGRATION_OPERATIONS.into_iter().map(named).collect(),
            ),
            _ => {
                let all = huda::api::contracts::OPERATIONS.iter();
                (&mut self.editor, all.map(|op| named(op.name)).collect())
            }
        }
    }
    fn operation_ui(&mut self, ui: &mut egui::Ui) {
        let t = i18n::of(ui.ctx());
        let sources = self.tab == Tab::Sources;
        let (form, operations) = self.form();
        let mut run = false;
        widgets::section(ui, None, |section| {
            section.row(|ui| {
                let effect = if form.writes() {
                    &m::OPERATION_WRITES
                } else {
                    &m::OPERATION_READS
                };
                widgets::row_with_trailing(
                    ui,
                    |ui| {
                        widgets::row_title(ui, t.get(&m::OPERATION));
                        widgets::row_detail(ui, t.get(effect));
                    },
                    |ui| {
                        // An authorization covers the operation and the JSON it was given for, no
                        // other.
                        if widgets::picker(
                            ui,
                            "operation",
                            t.get(&m::OPERATION),
                            240.0,
                            &mut form.operation,
                            &operations,
                        )
                        .changed()
                        {
                            form.confirmed = false;
                        }
                    },
                );
            });
            section.row(|ui| {
                let id = ui.make_persistent_id("draft");
                let field = widgets::field_frame(ui, id).show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("draft-scroll")
                        .max_height(200.0)
                        .show(ui, |ui| {
                            bidi::field(ui, id, &mut form.draft, bidi::Kind::Code, |field| {
                                field
                                    .desired_rows(8)
                                    .desired_width(f32::INFINITY)
                                    .frame(egui::Frame::NONE)
                            })
                        })
                        .inner
                });
                let input = field.inner;
                if input.changed() {
                    form.confirmed = false;
                }
                widgets::labelled(&input, t.get(&m::OPERATION_INPUT));
                widgets::shaped(&input, field.response.rect, theme::CORNER);
            });
            section.row(|ui| {
                let writes = form.writes();
                let allowed = !writes || form.confirmed;
                widgets::row_with_trailing(
                    ui,
                    |ui| {
                        if writes {
                            let sentence = t.get(&m::OPERATION_AUTHORIZE);
                            widgets::checkbox(ui, &mut form.confirmed, sentence);
                        }
                    },
                    |ui| {
                        let button = |ui: &mut egui::Ui| {
                            widgets::primary_button(ui, t.get(&m::OPERATION_RUN))
                        };
                        run = ui.add_enabled(allowed, button).clicked();
                    },
                );
            });
        });
        run &= !form.writes() || form.confirmed;
        let request = run.then(|| (form.operation.clone(), serde_json::from_str(&form.draft)));
        widgets::footnote(ui, t.get(&m::OPERATION_HINT));
        if sources {
            widgets::footnote(ui, t.get(&m::OPERATION_PROVIDERS));
        }
        ui.add_space(12.0);
        match request {
            Some((operation, Ok(input))) => self.submit(&operation, input),
            Some((_, Err(_))) => self.results.attention(&m::OPERATION_INVALID),
            None => {}
        }
    }
    fn diagnostics_ui(&mut self, ui: &mut egui::Ui) {
        let t = i18n::of(ui.ctx());
        let mut asked = None;
        widgets::section(ui, None, |section| {
            for (title, detail, label, operation) in [
                (&m::CORE_NAME, &m::CORE_DETAIL, &m::CORE_CHECK, "status"),
                (
                    &m::PROVIDERS_NAME,
                    &m::PROVIDERS_DETAIL,
                    &m::PROVIDERS_CHECK,
                    "get_knowledge_providers",
                ),
                (
                    &m::BRIDGE_NAME,
                    &m::BRIDGE_DETAIL,
                    &m::BRIDGE_CHECK,
                    "bridge_status",
                ),
            ] {
                section.row(|ui| {
                    widgets::row_with_trailing(
                        ui,
                        |ui| {
                            widgets::row_title(ui, t.get(title));
                            widgets::row_detail(ui, t.get(detail));
                        },
                        |ui| {
                            if widgets::button(ui, t.get(label)).clicked() {
                                asked = Some(operation);
                            }
                        },
                    );
                });
            }
        });
        if let Some(operation) = asked {
            self.submit(operation, json!({}));
        }
        widgets::footnote(ui, t.get(&m::BACKUP_HINT));
        ui.add_space(12.0);
    }
    /// The language of the interface: what was chosen, and what is on screen because of it.
    fn language_row(&self, ui: &mut egui::Ui) -> Option<Option<Language>> {
        let t = i18n::of(ui.ctx());
        let mut choice = self.languages.choice();
        let detail = if choice.is_none() {
            t.with(
                &m::LANGUAGE_FOLLOWS,
                &[("language", t.language().native_name())],
            )
        } else {
            t.get(&m::LANGUAGE_CHOSEN).to_owned()
        };
        let automatic = (None, t.get(&m::LANGUAGE_AUTOMATIC).to_owned());
        let options: Vec<(Option<Language>, String)> = std::iter::once(automatic)
            .chain(Language::ALL.map(|language| (Some(language), language.native_name().into())))
            .collect();
        let mut changed = false;
        widgets::row_with_trailing(
            ui,
            |ui| {
                widgets::row_title(ui, t.get(&m::LANGUAGE));
                widgets::row_detail(ui, &detail);
                if let Some(error) = &self.language_error {
                    let error = t.error(error);
                    let unsaved = t.with(&m::LANGUAGE_UNSAVED, &[("error", &error)]);
                    widgets::row_caution(ui, widgets::Tone::Problem, &unsaved);
                }
            },
            |ui| {
                changed = widgets::picker(
                    ui,
                    "interface-language",
                    t.get(&m::LANGUAGE),
                    160.0,
                    &mut choice,
                    &options,
                )
                .changed();
            },
        );
        changed.then_some(choice)
    }
    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let t = i18n::of(ui.ctx());
        let mut startup = None;
        let mut check = false;
        let mut quit = false;
        let mut quit_with_core = false;
        let language =
            widgets::section(ui, None, |section| section.row(|ui| self.language_row(ui)));
        widgets::section(ui, Some(t.get(&m::STARTUP)), |section| {
            section.row(|ui| {
                widgets::row_with_trailing(
                    ui,
                    |ui| {
                        widgets::row_title(ui, t.get(&m::LOGIN_TITLE));
                        widgets::row_detail(ui, &t.say(&self.shell_status));
                    },
                    |ui| {
                        let idle = self.startup_pending.is_none();
                        check = widgets::button_enabled(ui, idle, t.get(&m::LOGIN_CHECK)).clicked();
                        let mut enabled = self.startup_state == Some(Registration::On);
                        let ready = self.startup_state.is_some() && idle;
                        if ui
                            .add_enabled(
                                ready,
                                widgets::Switch::new(&mut enabled, t.get(&m::LOGIN_TITLE)),
                            )
                            .changed()
                        {
                            startup = Some(enabled);
                        }
                    },
                );
            });
            section.row(|ui| {
                widgets::row_with_trailing(
                    ui,
                    |ui| {
                        widgets::row_title(ui, t.get(&m::KEEP_RUNNING));
                        widgets::row_detail(ui, t.get(&m::KEEP_RUNNING_DETAIL));
                    },
                    |ui| {
                        ui.add_enabled(
                            self.tray.is_some(),
                            widgets::Switch::new(&mut self.keep_running, t.get(&m::KEEP_RUNNING)),
                        );
                    },
                );
            });
        });
        widgets::section(ui, Some(t.get(&m::PROFILE)), |section| {
            section.row(|ui| {
                let state = if self.client.profile.database().exists() {
                    &m::PROFILE_INITIALIZED
                } else {
                    &m::PROFILE_NOT_INITIALIZED
                };
                widgets::row_title(ui, t.get(state));
                widgets::row_detail(ui, &self.client.profile.directory().display().to_string());
            });
        });
        widgets::section(ui, None, |section| {
            section.row(|ui| {
                widgets::row_with_trailing(
                    ui,
                    |ui| {
                        widgets::row_title(ui, t.get(&m::QUIT));
                        widgets::row_detail(ui, t.get(&m::QUIT_DETAIL));
                    },
                    |ui| quit = widgets::button(ui, t.get(&m::QUIT)).clicked(),
                );
            });
            section.row(|ui| {
                widgets::row_with_trailing(
                    ui,
                    |ui| {
                        widgets::row_title(ui, t.get(&m::QUIT_WITH_CORE));
                        widgets::row_detail(ui, t.get(&m::QUIT_WITH_CORE_DETAIL));
                        if let Some(error) = &self.stop_failed {
                            let error = t.error(error);
                            let text = t.with(&m::CORE_STILL_RUNNING, &[("error", &error)]);
                            widgets::row_caution(ui, widgets::Tone::Attention, &text);
                        }
                    },
                    |ui| {
                        let idle = self.stopping.is_none();
                        quit_with_core =
                            widgets::button_enabled(ui, idle, t.get(&m::QUIT_WITH_CORE)).clicked();
                    },
                );
            });
        });
        if let Some(choice) = language {
            let context = ui.ctx().clone();
            self.choose_language(&context, choice);
        }
        if let Some(enabled) = startup {
            self.startup_request(Some(enabled));
        }
        if check {
            self.startup_request(None);
        }
        if quit {
            let context = ui.ctx().clone();
            self.quit(&context);
        }
        if quit_with_core {
            self.quit_with_core();
        }
    }
}
#[derive(Parser)]
#[command(name = "Huda", version = huda::VERSION, about = huda::DESCRIPTION)]
struct Options {
    /// Login launches stay in the tray; Linux keeps a recoverable minimized window.
    #[arg(long)]
    background: bool,
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = Options::parse();
    #[cfg(windows)]
    {
        let identifier: Vec<u16> = huda::APP_ID.encode_utf16().chain(Some(0)).collect();
        // SAFETY: identifier is terminated and lives through the OS call.
        let result = unsafe {
            windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(
                identifier.as_ptr(),
            )
        };
        if result < 0 {
            return Err("Windows application identity could not be set".into());
        }
    }
    let profile = Profile::default_location()?;
    // One desktop per profile. This lease is desktop-instance coordination only; it is not
    // the Core writer lease and it never starts, stops or implies acquisition activity.
    let instance = match profile.desktop_lease() {
        Ok(lease) => lease,
        Err(error) if error.code == "DESKTOP_RUNNING" => {
            if !args.background {
                // A manual relaunch asks the running desktop to show its window instead of
                // opening a second window and tray. Login relaunches stay silent.
                profile.request_desktop_activation()?;
            }
            eprintln!("Huda: {}; activating it instead", error.message);
            return Ok(());
        }
        Err(error) => return Err(error.into()),
    };
    // A marker left for a previous instance that exited before consuming it must not show
    // this window, in particular not for a --background login start.
    let _ = profile.take_desktop_activation();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/huda-256.png"))?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id(huda::APP_ID)
            .with_title(huda::APP_NAME)
            .with_inner_size([1080.0, 780.0])
            .with_min_inner_size([640.0, 480.0])
            // On macOS the sidebar runs under the window controls, as in the system's own apps.
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
            .with_icon(icon),
        ..Default::default()
    };
    GUI_STARTED.store(true, Ordering::Release);
    eframe::run_native(
        huda::APP_NAME,
        options,
        Box::new(move |context| {
            theme::apply(&context.egui_ctx);
            Ok(Box::new(Desktop::new(
                profile,
                args.background,
                context.egui_ctx.clone(),
                instance,
                i18n::system_languages,
            )))
        }),
    )?;
    Ok(())
}
/// Set once the desktop window starts; a failure before it is shown in a window of its own.
static GUI_STARTED: AtomicBool = AtomicBool::new(false);
/// GUI launches (Finder, login items, the Windows subsystem) have no visible stderr. If the
/// window system itself cannot start, only stderr and the exit code remain. The profile may be
/// what failed, so the window follows the system's language and not a saved choice.
fn show_startup_error(message: Text) {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id(huda::APP_ID)
            .with_title(huda::APP_NAME)
            .with_inner_size([520.0, 200.0]),
        ..Default::default()
    };
    let locale = Languages::load(None, i18n::system_languages).locale();
    let _ = eframe::run_native(
        huda::APP_NAME,
        options,
        Box::new(move |context| {
            theme::apply(&context.egui_ctx);
            i18n::show(&context.egui_ctx, locale);
            Ok(Box::new(StartupError(message)))
        }),
    );
}
struct StartupError(Text);
impl eframe::App for StartupError {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let t = i18n::of(ui.ctx());
        egui::CentralPanel::default().show(ui, |ui| {
            ui.with_layout(widgets::column(ui.ctx()), |ui| {
                widgets::label(ui, egui::RichText::new(t.get(&m::START_FAILED)).heading());
                widgets::label(ui, t.say(&self.0));
                if widgets::button(ui, t.get(&m::QUIT)).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Huda: {error}");
            if !GUI_STARTED.load(Ordering::Acquire) {
                let message = error.downcast_ref::<huda::error::Error>().map_or_else(
                    || Text::Verbatim(error.to_string()),
                    |error| error.clone().into(),
                );
                show_startup_error(message);
            }
            std::process::ExitCode::FAILURE
        }
    }
}
#[cfg(test)]
mod about_tests;
#[cfg(test)]
mod accessibility_tests;
#[cfg(test)]
mod changelog_tests;
#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod setup_tests;
