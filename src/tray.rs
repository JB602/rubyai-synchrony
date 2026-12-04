use std::{
    cell::{Cell, RefCell},
    io::{Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, Sender},
    },
};

use eframe::{
    App,
    egui::{self, Vec2},
};
use ksni::{
    blocking::{Handle, TrayMethods},
    menu::StandardItem,
};

use crate::{app::RubyApp, theme};

enum Action {
    Open,
    Quit,
}

struct RubyTray {
    events: Sender<Action>,
}

impl ksni::Tray for RubyTray {
    fn id(&self) -> String {
        crate::APP_ID.into()
    }

    fn title(&self) -> String {
        theme::PRODUCT_NAME.into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let source = theme::brand_image();
        [16, 24, 32, 48]
            .into_iter()
            .map(|size| {
                let mut pixels = image::imageops::resize(
                    &source,
                    size,
                    size,
                    image::imageops::FilterType::Nearest,
                )
                .into_raw();
                for pixel in pixels.chunks_exact_mut(4) {
                    pixel.rotate_right(1);
                }
                ksni::Icon {
                    width: size as i32,
                    height: size as i32,
                    data: pixels,
                }
            })
            .collect()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.events.send(Action::Open);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        vec![
            StandardItem {
                label: "Open".into(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.events.send(Action::Open);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Quit".into(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.events.send(Action::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }

    fn watcher_offline(&self, _reason: ksni::OfflineReason) -> bool {
        let _ = self.events.send(Action::Open);
        false
    }
}

struct Background {
    tray: Handle<RubyTray>,
    events: Receiver<Action>,
    window_size: Option<Vec2>,
    maximized: bool,
}

impl Background {
    fn register(ctx: &egui::Context) -> Result<Self, ksni::Error> {
        let (send, events) = mpsc::channel();
        let tray = RubyTray { events: send }.spawn()?;
        let (window_size, maximized) = ctx.input(|input| {
            let viewport = input.viewport();
            (
                viewport.inner_rect.map(|rect| rect.size()),
                viewport.maximized.unwrap_or(false),
            )
        });
        Ok(Self {
            tray,
            events,
            window_size,
            maximized,
        })
    }
}

struct Window {
    app: Rc<RefCell<RubyApp>>,
    background: Rc<Cell<Option<Background>>>,
    wake: Arc<Mutex<Option<egui::Context>>>,
    reopen: Rc<Receiver<()>>,
}

impl App for Window {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        *self.wake.lock().unwrap() = Some(ctx.clone());
        while self.reopen.try_recv().is_ok() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        let mut app = self.app.borrow_mut();
        if app.handle_close_request(ctx) && app.close_to_tray() {
            match Background::register(ctx) {
                Ok(background) => self.background.set(Some(background)),
                Err(error) => {
                    eprintln!(
                        "{} could not open a tray icon. Closing the app ({error}).",
                        theme::PRODUCT_NAME
                    )
                }
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.app.borrow_mut().ui(ui, frame);
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.app.borrow_mut().on_exit(gl);
    }
}

pub fn run(mut options: eframe::NativeOptions) -> eframe::Result {
    let Some(instance) = Instance::acquire() else {
        return Ok(());
    };
    options.run_and_return = true;
    let app = Rc::new(RefCell::new(RubyApp::new()));
    let background = Rc::new(Cell::new(None));
    let wake = Arc::new(Mutex::new(None::<egui::Context>));
    let (reopen_tx, reopen_rx) = mpsc::channel();
    let reopen_rx = Rc::new(reopen_rx);
    let thread_wake = wake.clone();
    std::thread::spawn(move || {
        let _instance = instance;
        for mut stream in _instance.listener.incoming().flatten() {
            let mut byte = [0];
            if stream.read_exact(&mut byte).is_err() || byte != [1] {
                continue;
            }
            let _ = reopen_tx.send(());
            if let Some(ctx) = thread_wake.lock().unwrap().as_ref() {
                ctx.request_repaint();
            }
        }
    });
    loop {
        let window = Window {
            app: app.clone(),
            background: background.clone(),
            wake: wake.clone(),
            reopen: reopen_rx.clone(),
        };
        eframe::run_native(
            theme::PRODUCT_NAME,
            options.clone(),
            Box::new(|cc| {
                theme::install_fonts(&cc.egui_ctx);
                Ok(Box::new(window))
            }),
        )?;

        let Some(parked) = background.take() else {
            return Ok(());
        };
        // Wayland cannot hide and re-show an existing native window.
        // A launcher invocation and the tray both wake a parked instance.
        let action = loop {
            match parked.events.try_recv() {
                Ok(action) => break action,
                Err(mpsc::TryRecvError::Disconnected) => break Action::Open,
                Err(mpsc::TryRecvError::Empty) => {}
            }
            if reopen_rx.try_recv().is_ok() {
                break Action::Open;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        parked.tray.shutdown().wait();
        if matches!(action, Action::Quit) {
            return Ok(());
        }
        if let Some(size) = parked.window_size.filter(|_| !parked.maximized) {
            options.viewport = options.viewport.with_inner_size(size);
        }
        options.viewport = options.viewport.with_maximized(parked.maximized);
        app.borrow_mut().reset_window_clock();
    }
}

struct Instance {
    listener: UnixListener,
    _lock: std::fs::File,
}

impl Instance {
    fn acquire() -> Option<Self> {
        use std::os::fd::AsRawFd;
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)?;
        let lock_path = runtime.join("ruby-vault.lock");
        let socket_path = runtime.join("ruby-vault.sock");
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)
            .ok()?;
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            for _ in 0..30 {
                if let Ok(mut stream) = UnixStream::connect(&socket_path) {
                    let _ = stream.write_all(&[1]);
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            eprintln!("RubyAI Synchrony is already running but could not be reached.");
            return None;
        }
        if socket_path.exists() {
            let _ = std::fs::remove_file(&socket_path);
        }
        let listener = UnixListener::bind(socket_path).ok()?;
        Some(Self {
            listener,
            _lock: lock,
        })
    }
}
