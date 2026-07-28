use std::cell::{Cell, RefCell};
use std::env;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

use gio::prelude::*;
use gtk4::prelude::*;

use crate::cli_args::{self, Command};
use crate::datasource::{fetch_off_thread, CliLimitsSource, FixtureLimitsSource, LimitsSource};
use crate::model::LimitsEnvelope;
use crate::notifications::{deliver, QuotaNotificationEvaluator};
use crate::portal::{probe_global_shortcuts, GlobalShortcutStatus};
use crate::settings::TraySettings;
use crate::tray::{OpenUsageTray, TrayAction};
use crate::ui::about;
use crate::ui::customize_window::build_customize_window;
use crate::ui::dashboard::Dashboard;
use crate::ui::settings_window::build_settings_window;

pub(crate) const APPLICATION_ID: &str = "io.openusage.Tray";

#[derive(Default)]
struct DataState {
    envelope: Option<LimitsEnvelope>,
    hard_error: Option<String>,
    refresh_in_flight: bool,
}

#[derive(Clone, PartialEq)]
struct RenderSnapshot {
    envelope: Option<LimitsEnvelope>,
    hard_error: Option<String>,
    settings: TraySettings,
    refresh_in_flight: bool,
}

struct Runtime {
    app: libadwaita::Application,
    _hold_guard: gio::ApplicationHoldGuard,
    dashboard: Dashboard,
    source: Arc<dyn LimitsSource>,
    data: Arc<Mutex<DataState>>,
    settings: Arc<Mutex<TraySettings>>,
    tray_handle: ksni::Handle<OpenUsageTray>,
    tray_actions: RefCell<Receiver<TrayAction>>,
    portal_status: GlobalShortcutStatus,
    notification_evaluator: Arc<Mutex<QuotaNotificationEvaluator>>,
    seconds_since_refresh: Cell<u64>,
    last_render: RefCell<Option<RenderSnapshot>>,
}

impl Runtime {
    fn build(app: &libadwaita::Application) -> Rc<Self> {
        let hold_guard = app.hold();

        let source: Arc<dyn LimitsSource> = match env::var_os("OPENUSAGE_TRAY_FIXTURE") {
            Some(path) => {
                eprintln!(
                    "OpenUsage tray is using fixture data from {}",
                    PathBuf::from(&path).display()
                );
                Arc::new(FixtureLimitsSource::new(PathBuf::from(path)))
            }
            None => Arc::new(CliLimitsSource::new()),
        };

        let (settings, settings_error) = match TraySettings::load() {
            Ok(settings) => (settings, None),
            Err(error) => {
                let message = format!("Could not load tray settings: {error:#}");
                eprintln!("{message}");
                (TraySettings::default(), Some(message))
            }
        };
        crate::logging::set_level(settings.log_level);
        let data = Arc::new(Mutex::new(DataState {
            hard_error: settings_error,
            ..DataState::default()
        }));
        let dashboard = Dashboard::new(app, &settings);
        let settings = Arc::new(Mutex::new(settings));
        let (tray_sender, tray_receiver) = mpsc::channel();
        let tray_handle = OpenUsageTray::start(tray_sender);
        let portal_status = probe_global_shortcuts();

        let runtime = Rc::new(Self {
            app: app.clone(),
            _hold_guard: hold_guard,
            dashboard,
            source,
            data,
            settings,
            tray_handle,
            tray_actions: RefCell::new(tray_receiver),
            portal_status,
            notification_evaluator: Arc::new(Mutex::new(QuotaNotificationEvaluator::default())),
            seconds_since_refresh: Cell::new(0),
            last_render: RefCell::new(None),
        });
        runtime.install_actions();
        runtime.start_main_loop_tick();
        runtime.refresh(false);
        runtime
    }

    fn install_actions(self: &Rc<Self>) {
        let refresh = gio::SimpleAction::new("refresh", None);
        let weak = Rc::downgrade(self);
        refresh.connect_activate(move |_, _| {
            if let Some(runtime) = weak.upgrade() {
                runtime.refresh(true);
            }
        });
        self.app.add_action(&refresh);

        let settings = gio::SimpleAction::new("settings", None);
        let weak = Rc::downgrade(self);
        settings.connect_activate(move |_, _| {
            if let Some(runtime) = weak.upgrade() {
                runtime.show_settings();
            }
        });
        self.app.add_action(&settings);

        let customize = gio::SimpleAction::new("customize", None);
        let weak = Rc::downgrade(self);
        customize.connect_activate(move |_, _| {
            if let Some(runtime) = weak.upgrade() {
                runtime.show_customize();
            }
        });
        self.app.add_action(&customize);

        let about_action = gio::SimpleAction::new("about", None);
        let app = self.app.clone();
        about_action.connect_activate(move |_, _| about::present(&app));
        self.app.add_action(&about_action);

        let toggle = gio::SimpleAction::new("toggle", None);
        let weak = Rc::downgrade(self);
        toggle.connect_activate(move |_, _| {
            if let Some(runtime) = weak.upgrade() {
                runtime.dashboard.toggle();
            }
        });
        self.app.add_action(&toggle);

        let quit = gio::SimpleAction::new("quit", None);
        let app = self.app.clone();
        quit.connect_activate(move |_, _| app.quit());
        self.app.add_action(&quit);
    }

    fn refresh(self: &Rc<Self>, force: bool) {
        {
            let mut data = self
                .data
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if data.refresh_in_flight {
                return;
            }
            data.refresh_in_flight = true;
        }
        self.seconds_since_refresh.set(0);

        let data = Arc::clone(&self.data);
        let settings = Arc::clone(&self.settings);
        let notification_evaluator = Arc::clone(&self.notification_evaluator);
        let tray_handle = self.tray_handle.clone();
        fetch_off_thread(Arc::clone(&self.source), force, move |result| {
            let mut data_guard = data.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            data_guard.refresh_in_flight = false;
            match result {
                Ok(envelope) => {
                    let mut settings_guard = settings
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    settings_guard.merge_envelope(&envelope);
                    if let Err(error) = settings_guard.save() {
                        eprintln!("Could not save merged tray settings: {error:#}");
                    }
                    let notifications = notification_evaluator
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .evaluate(&envelope, &settings_guard, now_epoch_seconds());
                    for notification in notifications {
                        if let Err(error) = deliver(&notification) {
                            eprintln!("Could not deliver quota notification: {error:#}");
                        }
                    }
                    tray_handle.update(|tray| tray.update_from(&envelope, &settings_guard));
                    data_guard.envelope = Some(envelope);
                    data_guard.hard_error = None;
                }
                Err(error) => {
                    let message = format!("{error:#}");
                    eprintln!("OpenUsage refresh failed: {message}");
                    data_guard.hard_error = Some(message);
                }
            }
        });
    }

    fn show_settings(&self) {
        let envelope = self
            .data
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .envelope
            .clone();
        let window = build_settings_window(
            &self.app,
            Arc::clone(&self.settings),
            envelope.as_ref(),
            self.portal_status,
        );
        window.present();
    }

    fn show_customize(&self) {
        let envelope = self
            .data
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .envelope
            .clone();
        let window =
            build_customize_window(&self.app, Arc::clone(&self.settings), envelope.as_ref());
        window.present();
    }

    fn start_main_loop_tick(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        glib::timeout_add_seconds_local(1, move || {
            let Some(runtime) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            runtime.drain_tray_actions();
            runtime.render();

            let elapsed = runtime.seconds_since_refresh.get().saturating_add(1);
            runtime.seconds_since_refresh.set(elapsed);
            let interval = runtime
                .settings
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .refresh_interval_secs
                .max(1);
            if elapsed >= interval {
                runtime.refresh(false);
            }
            glib::ControlFlow::Continue
        });
    }

    fn drain_tray_actions(self: &Rc<Self>) {
        loop {
            match self.tray_actions.borrow().try_recv() {
                Ok(TrayAction::OpenDashboard) => self.dashboard.present(),
                Ok(TrayAction::Refresh) => self.refresh(true),
                Ok(TrayAction::Settings) => self.show_settings(),
                Ok(TrayAction::Quit) => self.app.quit(),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    eprintln!("OpenUsage tray service disconnected from the application");
                    break;
                }
            }
        }
    }

    fn render(&self) {
        let (envelope, hard_error, refresh_in_flight) = {
            let data = self
                .data
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            (
                data.envelope.clone(),
                data.hard_error.clone(),
                data.refresh_in_flight,
            )
        };
        self.dashboard
            .update_footer(envelope.as_ref(), refresh_in_flight);
        let settings = self
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        let snapshot = RenderSnapshot {
            envelope,
            hard_error,
            settings,
            refresh_in_flight,
        };
        if self.last_render.borrow().as_ref() == Some(&snapshot) {
            return;
        }
        self.dashboard.render(
            snapshot.envelope.as_ref(),
            &snapshot.settings,
            snapshot.hard_error.as_deref(),
        );
        if let Some(envelope) = snapshot.envelope.as_ref() {
            self.tray_handle
                .update(|tray| tray.update_from(envelope, &snapshot.settings));
        }
        *self.last_render.borrow_mut() = Some(snapshot);
    }
}

fn now_epoch_seconds() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};

    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => i64::try_from(duration.as_secs()).unwrap_or(i64::MAX),
        Err(_) => 0,
    }
}

pub fn run() -> glib::ExitCode {
    let app = libadwaita::Application::builder()
        .application_id(APPLICATION_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let runtime = Rc::new(RefCell::new(None::<Rc<Runtime>>));
    let runtime_for_command = Rc::clone(&runtime);

    app.connect_command_line(move |app, command_line| {
        let command = match cli_args::parse(command_line.arguments()) {
            Ok(command) => command,
            Err(error) => {
                eprintln!("openusage-tray: {error}");
                command_line.set_exit_status(2);
                return 2;
            }
        };
        let is_first_delivery = runtime_for_command.borrow().is_none();
        if command == Command::Quit && is_first_delivery {
            command_line.set_exit_status(0);
            app.quit();
            return 0;
        }

        if is_first_delivery {
            *runtime_for_command.borrow_mut() = Some(Runtime::build(app));
        }
        if let Some(runtime) = runtime_for_command.borrow().as_ref() {
            match command {
                Command::Bare => {}
                Command::Toggle => runtime.dashboard.toggle(),
                Command::Quit => app.quit(),
                Command::Version => {
                    println!("openusage-tray {}", env!("CARGO_PKG_VERSION"));
                }
            }
        }
        command_line.set_exit_status(0);
        0
    });

    app.run()
}
