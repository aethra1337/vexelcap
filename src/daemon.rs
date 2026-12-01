//! The background process: tray icon, shortcuts and capturing.
//!
//! It never creates a graphics context, which keeps it at a few megabytes. Region selection
//! and settings run in a separate process of the same executable that exits when done.

use std::cell::RefCell;
use std::ffi::c_void;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowExW,
    GetMessageW, MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassW, TranslateMessage,
    ASFW_ANY, HWND_MESSAGE, IDYES, MB_ICONQUESTION, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MSG,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WNDCLASSW,
};

use crate::app::{self, Action};
use crate::capture::gdi::GdiBackend;
use crate::capture::CaptureBackend;
use crate::config::Config;
use crate::error::AppError;
use crate::export::SystemClipboard;
use crate::hotkey::HotkeyService;
use crate::i18n::{self, fill};
use crate::ipc::{self, Outcome};
use crate::tray::{TrayCommand, TrayService};
use crate::{printscreen, toast};

const CLASS_NAME: PCWSTR = w!("VexelcapBackground");
const MUTEX_NAME: PCWSTR = w!("Local\\Vexelcap.Background");
/// Posted to our window whenever a command was queued.
const WM_WAKE: u32 = WM_APP + 1;
/// Posted by a second instance: the user started Vexelcap again.
const WM_OPEN_SETTINGS: u32 = WM_APP + 2;
/// Time for the tray menu to fade out before the screen is captured.
const MENU_SETTLE: Duration = Duration::from_millis(250);

enum Task {
    Run(Action, Duration),
    OpenSettings,
    Quit,
    Finished(Child, Option<Outcome>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Child {
    Overlay,
    Fullscreen,
    Settings,
}

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static TASKS: OnceLock<Sender<Task>> = OnceLock::new();

thread_local! {
    static STATE: RefCell<Option<Daemon>> = const { RefCell::new(None) };
}

/// Queues a task from any thread and wakes the message loop.
fn queue(task: Task) {
    if let Some(sender) = TASKS.get() {
        if sender.send(task).is_ok() {
            post(WM_WAKE);
        }
    }
}

fn post(message: u32) {
    let window = HWND(WINDOW.load(Ordering::SeqCst) as *mut c_void);
    if !window.is_invalid() {
        // SAFETY: posting to our own window; a failure only loses a wake-up.
        let _ = unsafe { PostMessageW(window, message, WPARAM(0), LPARAM(0)) };
    }
}

struct Daemon {
    tasks: Receiver<Task>,
    config: Config,
    config_path: Option<PathBuf>,
    hotkeys: HotkeyService,
    tray: TrayService,
    busy: Option<Child>,
}

impl Daemon {
    fn drain(&mut self) {
        while let Ok(task) = self.tasks.try_recv() {
            match task {
                Task::Run(action, settle) => self.run(action, settle),
                Task::OpenSettings => self.open_settings(),
                Task::Quit => {
                    // SAFETY: ends this thread's message loop.
                    unsafe { PostQuitMessage(0) };
                }
                Task::Finished(child, outcome) => self.finished(child, outcome),
            }
        }
    }

    fn run(&mut self, action: Action, settle: Duration) {
        if self.busy.is_some() {
            return;
        }
        let child = match action {
            Action::CaptureRegion => Child::Overlay,
            Action::CaptureFullscreen => Child::Fullscreen,
        };
        self.busy = Some(child);
        let spawned = thread::Builder::new()
            .name("capture".to_owned())
            .spawn(move || {
                if !settle.is_zero() {
                    GdiBackend.wait_for_compositor();
                    thread::sleep(settle);
                }
                let outcome = match child {
                    Child::Fullscreen => {
                        let copied = app::copy_fullscreen(&mut GdiBackend, &mut SystemClipboard);
                        Some(copied.map_or_else(|e| Outcome::Failed(e.to_string()), Outcome::Done))
                    }
                    _ => select_region(),
                };
                queue(Task::Finished(child, outcome));
            });
        if spawned.is_err() {
            self.busy = None;
        }
    }

    fn open_settings(&mut self) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(Child::Settings);
        // The settings window records new shortcuts, so ours must not swallow the keys.
        self.hotkeys.suspend();
        let spawned = thread::Builder::new()
            .name("settings".to_owned())
            .spawn(|| {
                let outcome = run_child(ipc::SETTINGS_ARG, None)
                    .err()
                    .map(Outcome::Failed);
                queue(Task::Finished(Child::Settings, outcome));
            });
        if spawned.is_err() {
            self.busy = None;
            self.register_hotkeys();
        }
    }

    fn finished(&mut self, child: Child, outcome: Option<Outcome>) {
        self.busy = None;
        if child == Child::Settings {
            self.reload();
        }
        if let Some(outcome) = outcome {
            toast::show(outcome.message());
        }
    }

    /// Applies what the settings window saved.
    fn reload(&mut self) {
        if let Some(Ok(config)) = self.config_path.as_deref().map(Config::load) {
            self.config = config;
        }
        i18n::set_language(self.config.language);
        if let Err(err) = self.tray.refresh_menu() {
            toast::show(&err.to_string());
        }
        self.register_hotkeys();
        self.ask_about_print_screen();
    }

    /// Asks once whether Windows may give up the PrintScreen key, if a shortcut needs it.
    fn ask_about_print_screen(&mut self) {
        if self.config.print_screen_asked || !printscreen::conflicts(&self.config.hotkeys) {
            return;
        }
        let text = i18n::text();
        let question = HSTRING::from(text.print_screen_question);
        // SAFETY: both strings are null-terminated and outlive the call; the box runs its own
        // message loop, so the tray and shortcuts keep working meanwhile.
        let answer = unsafe {
            MessageBoxW(
                HWND::default(),
                &question,
                w!("Vexelcap"),
                MB_YESNO | MB_ICONQUESTION | MB_TOPMOST | MB_SETFOREGROUND,
            )
        };
        self.config.print_screen_asked = true;
        if let Some(path) = &self.config_path {
            // Asking again next time is the only consequence of a failed save.
            let _ = self.config.save(path);
        }
        if answer == IDYES {
            match printscreen::set_opens_snipping_tool(false) {
                Ok(()) => toast::show(text.print_screen_done),
                Err(err) => toast::show(&err.to_string()),
            }
        }
    }

    fn register_hotkeys(&mut self) {
        let failures = self.hotkeys.apply(&self.config.hotkeys);
        if let Some((action, err)) = failures.first() {
            toast::show(&format!("{}: {err}", action.label()));
        }
    }
}

/// Captures the desktop and lets the user select and edit a part of it in a window process.
fn select_region() -> Option<Outcome> {
    let frame = match GdiBackend.capture_desktop() {
        Ok(frame) => frame,
        Err(err) => return Some(Outcome::Failed(err.to_string())),
    };
    let mut input = Vec::with_capacity(frame.image.as_raw().len() + 16);
    if let Err(err) = ipc::write_frame(&mut input, &frame) {
        return Some(Outcome::Failed(err.to_string()));
    }
    drop(frame);
    match run_child(ipc::OVERLAY_ARG, Some(input)) {
        Ok(output) => ipc::parse_outcome(&output),
        Err(message) => Some(Outcome::Failed(message)),
    }
}

/// Starts this executable in another mode, waits for it and returns what it printed.
fn run_child(mode: &str, input: Option<Vec<u8>>) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|err| err.to_string())?;
    // The child may take the foreground; we have the right from the shortcut or tray click.
    // SAFETY: plain call without pointers.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let mut child = Command::new(exe)
        .arg(mode)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|err| err.to_string())?;
    if let (Some(mut stdin), Some(input)) = (child.stdin.take(), input) {
        std::io::Write::write_all(&mut stdin, &input).map_err(|err| err.to_string())?;
    }
    let mut output = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        // Unreadable output only loses the notification.
        let _ = stdout.read_to_string(&mut output);
    }
    let _ = child.wait();
    Ok(output)
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_WAKE | WM_OPEN_SETTINGS => {
            if msg == WM_OPEN_SETTINGS {
                if let Some(sender) = TASKS.get() {
                    let _ = sender.send(Task::OpenSettings);
                }
            }
            let drained = STATE.with(|state| match state.try_borrow_mut() {
                Ok(mut state) => {
                    if let Some(daemon) = state.as_mut() {
                        daemon.drain();
                    }
                    true
                }
                Err(_) => false,
            });
            if !drained {
                // Busy further up the stack; try again once that finished.
                post(WM_WAKE);
            }
            LRESULT(0)
        }
        // SAFETY: default handling for our own window.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Asks an already running instance to open its settings; true if there was one.
fn hand_over_to_running_instance() -> bool {
    // SAFETY: a named mutex with no security attributes; the handle lives until exit.
    let created = unsafe { CreateMutexW(None, true, MUTEX_NAME) };
    // SAFETY: reads the error code of the call above.
    let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if created.is_ok() && !exists {
        return false;
    }
    // SAFETY: looks up a message-only window by its class name.
    if let Ok(window) = unsafe { FindWindowExW(HWND_MESSAGE, None, CLASS_NAME, PCWSTR::null()) } {
        // This process got the right to come to the front from the user's double click; hand it
        // on, or the settings window may open behind the window that is in front now.
        // SAFETY: plain calls without pointers; posting a message to the other instance's window.
        unsafe {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let _ = PostMessageW(window, WM_OPEN_SETTINGS, WPARAM(0), LPARAM(0));
        }
    }
    true
}

fn create_window() -> Result<HWND, AppError> {
    // SAFETY: the class name and window procedure are static; the window is message-only.
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null()).map_err(|e| AppError::Ui(e.to_string()))?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS_NAME,
            CLASS_NAME,
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            None,
            instance,
            None,
        )
        .map_err(|e| AppError::Ui(e.to_string()))
    }
}

pub fn run(autostarted: bool) -> Result<(), AppError> {
    if hand_over_to_running_instance() {
        return Ok(());
    }
    let window = create_window()?;
    WINDOW.store(window.0 as isize, Ordering::SeqCst);
    let (sender, tasks) = mpsc::channel();
    let _ = TASKS.set(sender);

    let config_path = Config::default_path().ok();
    let first_run = config_path.as_deref().is_some_and(|path| !path.exists());
    let loaded = config_path.as_deref().map(Config::load);
    let config = match &loaded {
        Some(Ok(config)) => config.clone(),
        _ => Config::default(),
    };
    i18n::set_language(config.language);

    let hotkeys = HotkeyService::new(|action| queue(Task::Run(action, Duration::ZERO)), || {})?;
    let tray = TrayService::new(|command| match command {
        TrayCommand::Run(action) => queue(Task::Run(action, MENU_SETTLE)),
        TrayCommand::Click => queue(Task::Run(Action::CaptureRegion, Duration::ZERO)),
        TrayCommand::OpenSettings => queue(Task::OpenSettings),
        TrayCommand::Quit => queue(Task::Quit),
    })?;
    let mut daemon = Daemon {
        tasks,
        config,
        config_path,
        hotkeys,
        tray,
        busy: None,
    };
    if let Some(Err(err)) = loaded {
        toast::show(&fill(i18n::text().default_settings_used, &[&err]));
    } else if first_run || !autostarted {
        let shortcut = daemon
            .config
            .hotkeys
            .capture_region
            .clone()
            .unwrap_or_default();
        toast::show(&fill(i18n::text().started, &[&shortcut]));
    }
    // After the welcome message, so that a shortcut problem replaces it instead of the reverse.
    daemon.register_hotkeys();
    daemon.ask_about_print_screen();
    STATE.with(|state| *state.borrow_mut() = Some(daemon));

    let mut message = MSG::default();
    // SAFETY: a standard message loop on the thread that owns all our windows.
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    // Dropping the daemon removes the tray icon and releases the shortcuts.
    STATE.with(|state| state.borrow_mut().take());
    Ok(())
}
