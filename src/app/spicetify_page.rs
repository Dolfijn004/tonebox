use super::*;

impl TonApp {
    /// What the window says when Spotify runs but the part Tonebox talks to (Spicetify) did not
    /// load. A playlist would stay on its loading circle and Play would do nothing, so the window
    /// says why and offers the one step that repairs it.
    pub(super) fn engine_broken_card(&mut self, ui: &mut Ui, reason: &str) {
        let text = self.c("text");
        let sub = self.c("subtext");
        let error = self.c("notification-error");
        ui.add_space(ui.available_height() * 0.12);
        ui.vertical_centered(|ui| {
            ui.set_max_width(620.0);
            let (r, _) = ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 36.0, self.c("main-elevated"));
            icons::paint(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(30.0)), Icon::Bug, error);
            ui.add_space(12.0);
            ui.label(egui::RichText::new("Spotify's engine is not answering").font(bold(26.0)).color(text));
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Spotify runs, but the part Tonebox talks to (Spicetify) did not load. Nothing can play until it does: a playlist stays on its loading circle and Play does nothing.")
                    .font(regular(15.0))
                    .color(sub),
            );
            ui.add_space(6.0);
            ui.label(egui::RichText::new(format!("Spotify said: {reason}")).font(mono(12.0)).color(with_alpha(sub, 0.9)));
            ui.add_space(18.0);
            let busy = self.cli_busy.load(Ordering::SeqCst);
            if pill(ui, if busy { "Repairing…" } else { "Repair Spicetify" }, self.c("button"), on(self.c("button")), None)
                .on_hover_text("Puts Spicetify's own files back, takes a fresh backup and patches Spotify once more, then starts the player. Spotify closes for a moment.")
                .clicked()
                && !busy
            {
                self.repair_engine();
            }
            ui.add_space(10.0);
            if pill(ui, "Send logs to GitHub", self.c("main-elevated"), text, None).clicked() {
                self.go(Route::Report);
            }
        });
    }

    /// The repair for an engine that runs but whose Spicetify part did not load: Spicetify's own
    /// files back, a fresh backup, one more patch, and then the player again. Spotify has to be
    /// closed for it, because Spicetify writes Spotify's own files.
    pub(super) fn repair_engine(&mut self) {
        if crate::datadir::isolated() {
            crate::logger::info("dev mode: engine repair skipped");
            self.notify("Dev build: Spotify and Spicetify are left untouched.");
            return;
        }
        if self.setup.cli.is_none() {
            self.notify("The spicetify command wasn't found, so Tonebox cannot repair it.");
            return;
        }
        if self.cli_busy.load(Ordering::SeqCst) {
            self.notify("Wait for the running spicetify command");
            return;
        }
        crate::logger::info("engine repair: restore, backup and apply");
        self.notify("Repairing Spicetify: Spotify closes for a moment…");
        if !engine::quit(self.port) {
            engine::stop_unconnected();
        }
        self.run_cli_wait(extensions::repair_steps(), "Repairing Spicetify", Duration::from_secs(3), true, true);
    }

    /// Checks Spotify's patched page after every `spicetify apply`. The known fault is a repeated
    /// `spicetifyAppN=` declaration in xpui-modules.js: an apply on an already patched bundle adds
    /// the same custom-app line twice and Spotify's page then fails with a duplicate-declaration
    /// error. When that is found the window says so and offers the same repair as a broken engine;
    /// a clean page is logged after an apply as evidence.
    pub(super) fn check_spicetify_page(&mut self, applied: bool) {
        if !self.setup.found {
            return;
        }
        let problems = crate::spicetify::patch_problems(&self.setup.spotify_path);
        if problems.is_empty() {
            if applied {
                crate::logger::info("spicetify apply check: Spotify's page patch is clean");
            }
            if self.engine_broken.as_deref().is_some_and(|r| r.starts_with("Spotify's page has a repeated Spicetify patch")) {
                self.engine_broken = None;
            }
            return;
        }
        let why = format!(
            "Spotify's page has a repeated Spicetify patch: {}. Spotify fails with a duplicate declaration and shows no player.",
            problems.join("; ")
        );
        crate::logger::error(&format!("spicetify apply check: {why}"));
        self.notify("Spotify's page is broken after spicetify apply. Press Repair Spicetify.");
        self.engine_broken = Some(why);
    }

    pub(super) fn connect_card(&mut self, ui: &mut Ui) {
        let text = self.c("text");
        let sub = self.c("subtext");
        ui.add_space(ui.available_height() * 0.18);
        ui.vertical_centered(|ui| {
            ui.set_max_width(ui.available_width().min(560.0));
            let (r, _) = ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 36.0, self.c("main-elevated"));
            icons::paint(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(30.0)), Icon::Play, self.c("accent"));
            ui.add_space(12.0);
            let installing = self.installing.load(Ordering::SeqCst);
            let starting = installing || self.restart_at.is_some() || self.last_launch.is_some_and(|t| t.elapsed() < Duration::from_secs(40));
            let p = self.player.clone();
            let setup_error = self.install_error.lock().unwrap().clone();
            let step_now = *self.install_step.lock().unwrap();
            let (title, body): (String, String) = match self.conn {
                _ if installing => {
                    let step = step_now.map(|i| player_setup::STEPS.get(i).copied().unwrap_or("")).unwrap_or("");
                    ("Setting up the player…".into(), format!("Now: {step}. Tonebox downloads what is missing and patches Spotify. This can take a few minutes; the player runs hidden afterwards."))
                }
                // Nothing can play until Spotify, Spicetify and its patch are in place.
                _ if !p.ready() && cfg!(target_os = "windows") => {
                    let left: Vec<&str> = p.plan().iter().map(|t| player_setup::STEPS[*t as usize]).collect();
                    (
                        if p.store { "Spotify from the Microsoft Store can't be patched".to_string() } else { "Set up the player".to_string() },
                        format!(
                            "{} Still to do: {}. Tonebox sets up the normal Spotify desktop app (not the Microsoft Store one) and everything else that is missing; what is already there is left alone.",
                            p.problem().unwrap_or_else(|| "The player setup isn't finished.".into()),
                            left.join(", ")
                        ),
                    )
                }
                Conn::Searching | Conn::NoPage if self.just_updated => ("Finishing the update…".into(), "Tonebox is applying the update and starting the player by itself. This takes a few seconds.".into()),
                Conn::Searching | Conn::NoPage => ("Starting the player…".into(), "Tonebox is starting Spotify's player engine in the background. Your library appears here in a moment.".into()),
                _ if starting && self.just_updated => ("Finishing the update…".into(), "Tonebox is applying the update and starting the player by itself. This takes a few seconds.".into()),
                _ if starting => ("Starting the player…".into(), "Tonebox is starting Spotify's player engine in the background. Your library appears here in a moment.".into()),
                _ if !p.ready() => ("Install Spotify first".into(), engine::LINUX_INSTALL_HINT.into()),
                _ if engine::spotify_running() => (
                    "Spotify is already open on its own".into(),
                    "Tonebox plays through Spotify's own engine, so your account, the free plan's ads and your Spicetify extensions keep working. The Spotify that's open now wasn't started for Tonebox, so Tonebox can't reach it. Restart it as Tonebox's engine; it runs hidden from then on.".into(),
                ),
                _ => (
                    "Start the player".into(),
                    "Tonebox plays through Spotify's own engine, started hidden in the background, so your account, the free plan's ads and your Spicetify extensions keep working. You won't see Spotify's window.".into(),
                ),
            };
            ui.label(egui::RichText::new(title).font(bold(28.0)).color(text));
            ui.add_space(8.0);
            ui.add(egui::Label::new(egui::RichText::new(body).font(regular(15.0)).color(sub)).wrap());
            ui.add_space(12.0);
            if pill(ui, "Send logs to GitHub", self.c("main-elevated"), text, None)
                .on_hover_text("Open the built-in log reporter to send an AI-ready GitHub Issue")
                .clicked()
            {
                self.go(Route::Report);
            }
            ui.add_space(20.0);
            // One button for what has to happen now: the setup, a restart, or a start.
            if (!p.ready() || self.conn == Conn::NoPort) && !starting {
                #[derive(Clone, Copy, PartialEq)]
                enum Next {
                    Setup,
                    Restart,
                    Start,
                }
                let next = if !p.ready() && cfg!(target_os = "windows") {
                    Next::Setup
                } else if engine::spotify_running() {
                    Next::Restart
                } else {
                    Next::Start
                };
                let label = match next {
                    Next::Setup if setup_error.is_some() => "Try again",
                    Next::Setup => "Set up the player",
                    Next::Restart => "Restart Spotify as Tonebox's engine",
                    Next::Start => "Start the player",
                };
                let hover = match next {
                    Next::Setup => "Installs Spotify's normal desktop app, Spicetify, its patch and the Marketplace. Nothing that is already there is touched.",
                    Next::Restart => "Closes the Spotify that's open now (it stops playing) and starts it again, hidden.",
                    Next::Start => "Starts Spotify hidden in the background, ready for Tonebox.",
                };
                let w = if label.len() > 20 { 270.0 } else if label.len() > 10 { 170.0 } else { 120.0 };
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() - w).max(0.0) / 2.0);
                    if pill(ui, label, self.c("button"), on(self.c("button")), None).on_hover_text(hover).clicked() {
                        match next {
                            Next::Setup => self.install_engine(),
                            Next::Restart => self.restart_as_engine(),
                            Next::Start => self.start_spotify(true),
                        }
                    }
                });
                if let Some(e) = &setup_error {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(e).font(regular(13.0)).color(self.c("notification-error")));
                }
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new(format!(
                        "Port {} • launch flags from {}",
                        bridge::port_from_flags(&self.setup.launch_flags),
                        if self.setup.found { "your Spicetify config" } else { "Tonebox defaults" }
                    ))
                    .font(regular(12.0))
                    .color(sub),
                );
            } else {
                ui.spinner();
                ctx_repaint(ui);
            }
        });
    }

    pub(super) fn start_spotify(&mut self, minimized: bool) {
        if crate::datadir::isolated() {
            crate::logger::info("dev mode: starting Spotify skipped");
            self.notify("Dev build: Spotify is not started by this build.");
            return;
        }
        self.launched_spotify = true;
        self.last_launch = Some(Instant::now());
        self.engine_ready = false;
        let lean = minimized && self.settings.lean_engine;
        let hidden = minimized && self.settings.hide_engine;
        crate::logger::info(if minimized { "engine: starting Spotify hidden" } else { "engine: starting Spotify" });
        match bridge::launch_spotify(&self.setup.spotify_path, &self.setup.launch_flags, minimized, lean, hidden, minimized && self.settings.quit_engine) {
            Ok(()) => {
                self.engine_owned = true;
                self.engine_deadline = Some(Instant::now() + ENGINE_READY_GRACE);
                if minimized && self.settings.hide_engine {
                    self.hide_until = Some(Instant::now() + Duration::from_secs(25));
                }
            }
            Err(e) => {
                self.engine_deadline = None;
                self.notify(e);
            }
        }
    }

    /// Starts the player after an update or a forced restart: attach to an engine that already answers
    /// on the port, otherwise close a leftover Spotify without our port and start a hidden one.
    pub(super) fn begin_engine_start(&mut self) {
        if crate::datadir::isolated() {
            crate::logger::info("dev mode: engine start skipped");
            return;
        }
        self.engine_ready = false;
        let port_open = std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], self.port).into(), Duration::from_millis(80)).is_ok();
        if port_open {
            self.engine_deadline = Some(Instant::now() + ENGINE_READY_GRACE);
            return;
        }
        if engine::spotify_running() {
            crate::logger::info("engine: closing a Spotify that has no Tonebox port");
            crate::engine::stop_unconnected();
            self.restart_visible = false;
            self.restart_at = Some(Instant::now() + Duration::from_millis(900));
        } else {
            self.start_spotify(true);
        }
    }

    /// One bounded automatic attempt when a fresh engine did not answer in time: refresh a stale
    /// Spicetify patch first, otherwise close the stuck engine and start it hidden again.
    pub(super) fn recover_engine_start(&mut self, reason: &str) {
        if crate::datadir::isolated() {
            crate::logger::info(&format!("dev mode: engine recovery skipped ({reason})"));
            return;
        }
        crate::logger::warn(&format!("engine recovery: {reason}"));
        self.notify("Restarting the player automatically…");
        self.engine_broken = None;
        let player = Player::detect();
        self.player = player.clone();
        let clean = crate::spicetify::patch_problems(&self.setup.spotify_path).is_empty();
        if self.setup.found && self.setup.cli.is_some() && update_needs_spicetify_apply(player.patch_current, clean) {
            crate::logger::info("engine recovery: refreshing Spicetify's patch");
            self.start_after_setup = true;
            self.install_engine();
            return;
        }
        crate::engine::stop_unconnected();
        self.engine_ready = false;
        self.restart_visible = false;
        self.restart_at = Some(Instant::now() + Duration::from_millis(1200));
    }

    /// Restarts a Spotify that runs without Tonebox's connection as Tonebox's engine.
    pub(super) fn restart_as_engine(&mut self) {
        if crate::datadir::isolated() {
            crate::logger::info("dev mode: Spotify restart skipped");
            self.notify("Dev build: Spotify is left untouched.");
            return;
        }
        engine::stop_unconnected();
        self.restart_at = Some(Instant::now() + Duration::from_millis(1800));
        self.notify("Restarting Spotify as Tonebox's engine…");
    }

    /// Sets up Spotify, Spicetify, its patch and the Marketplace (the same steps Tonebox Setup
    /// runs), showing which step is busy and keeping a failure for the card's Try again.
    pub(super) fn install_engine(&mut self) {
        if crate::datadir::isolated() {
            crate::logger::info("dev mode: player setup skipped");
            self.notify("Dev build: Spotify and Spicetify are left untouched.");
            return;
        }
        if self.installing.swap(true, Ordering::SeqCst) {
            return;
        }
        let busy = self.installing.clone();
        let msg = self.install_msg.clone();
        let step_slot = self.install_step.clone();
        let err_slot = self.install_error.clone();
        *err_slot.lock().unwrap() = None;
        std::thread::spawn(move || {
            let step = |i: usize| *step_slot.lock().unwrap() = Some(i);
            let r = engine::install(&step);
            *step_slot.lock().unwrap() = None;
            match r {
                Ok(m) => *msg.lock().unwrap() = Some(m),
                Err(e) => {
                    *err_slot.lock().unwrap() = Some(e.clone());
                    *msg.lock().unwrap() = Some(format!("The player setup stopped: {e}"));
                }
            }
            busy.store(false, Ordering::SeqCst);
        });
    }

    pub(super) fn show_engine(&mut self) {
        if crate::datadir::isolated() {
            crate::logger::info("dev mode: showing Spotify skipped");
            self.notify("Dev build: Spotify windows are left untouched.");
            return;
        }
        self.hide_until = None;
        self.lean_at = None;
        self.engine_shown = true;
        // On its invisible desktop the engine can't be brought over: restart it in plain sight.
        if engine::on_hidden_desktop() {
            engine::quit(self.port);
            self.restart_visible = true;
            self.restart_at = Some(Instant::now() + Duration::from_millis(2500));
            self.notify("Opening Spotify's own window…");
            return;
        }
        self.bridge.send(Cmd::Lean(false));
        engine::show_windows();
        self.bridge.send(Cmd::WindowState("normal"));
    }

    pub(super) fn hide_engine(&mut self) {
        if crate::datadir::isolated() {
            crate::logger::info("dev mode: hiding Spotify skipped");
            return;
        }
        self.engine_shown = false;
        if self.settings.lean_engine {
            self.lean_at = Some(Instant::now() + Duration::from_secs(2));
        }
        if engine::hide_windows() == 0 {
            self.bridge.send(Cmd::WindowState("minimized"));
        }
    }

    /// Runs every frame: keeps the engine's windows hidden while they keep appearing.
    pub(super) fn engine_tick(&mut self, ctx: &egui::Context) {
        if self.screenshot.is_some() {
            return;
        }
        // Dev build: only save the session cache in its own data folder. No engine start,
        // recovery, lean mode, memory trimming or window hiding.
        if crate::datadir::isolated() {
            let now = Instant::now();
            if self.cache_dirty && self.cache_at.elapsed() >= Duration::from_secs(5) {
                self.cache_dirty = false;
                self.cache_at = now;
                self.save_cache();
            }
            return;
        }
        let now = Instant::now();
        if self.mem_at.elapsed() >= Duration::from_secs(3) {
            self.mem_at = now;
            self.mem = engine::memory();
        }
        if self.cache_dirty && self.cache_at.elapsed() >= Duration::from_secs(5) {
            self.cache_dirty = false;
            self.cache_at = now;
            self.save_cache();
        }
        // What the computer has for the player, so the card can tell what is missing.
        if self.player_at.elapsed() >= Duration::from_secs(2) {
            self.player_at = now;
            self.player = Player::detect();
        }
        let done = self.install_msg.lock().unwrap().take();
        if let Some(m) = done {
            self.reload_setup();
            self.player = Player::detect();
            self.notify(m);
            self.last_launch = None;
            if std::mem::take(&mut self.start_after_setup) {
                if self.player.ready() {
                    crate::logger::info("engine recovery: player setup finished; starting Spotify");
                    self.begin_engine_start();
                } else {
                    self.just_updated = false;
                    crate::logger::warn("engine recovery: player setup finished but the player is not ready");
                }
            }
        }
        // Standalone: whenever the engine isn't running, start it (every 30 s at most). Not while
        // a repair or an update has closed it on purpose: Spicetify needs those files free.
        if self.conn == Conn::NoPort
            && self.settings.auto_start
            && !self.start_after_apply
            && self.restart_at.is_none()
            && !self.installing.load(Ordering::SeqCst)
            && self.last_launch.is_none_or(|t| t.elapsed() > Duration::from_secs(30))
            && self.engine_broken.is_none()
            && engine::installed(&self.setup.spotify_path)
            && self.player.patch_current
            && !engine::spotify_running()
        {
            self.start_spotify(true);
        }
        // Lean engine: undraw its page and free its idle memory, then again every two minutes.
        if let Some(t) = self.lean_at {
            if now >= t && self.conn == Conn::Connected && !self.engine_shown {
                self.bridge.send(Cmd::Lean(true));
                // A forced full collection makes V8 copy every live object, which briefly pushed
                // the engine from ~50 MB to 105-123 MB (measured every 120 s). Only do it while
                // the engine is still loading; later passes just re-assert the lean page, and the
                // watchdog's working-set trim handles the rest.
                if self.lean_round < LEAN_GC_ROUNDS {
                    self.bridge.send(Cmd::Collect);
                }
                std::thread::spawn(|| {
                    std::thread::sleep(Duration::from_secs(2));
                    engine::trim();
                    engine::trim_self();
                });
                // A freshly started engine keeps loading for a minute or two, so check more often then.
                self.lean_round += 1;
                let next = match self.lean_round { 1 => 20, 2 => 40, 3 => 60, _ => LEAN_EVERY_S };
                self.lean_at = Some(now + Duration::from_secs(next));
            }
            // Wake up exactly when the next lean pass is due, not on a timer.
            if let Some(t) = self.lean_at {
                ctx.request_repaint_after(t.saturating_duration_since(Instant::now()).max(Duration::from_millis(100)));
            }
        }
        if let Some(t) = self.restart_at {
            if Instant::now() >= t {
                self.restart_at = None;
                let visible = std::mem::take(&mut self.restart_visible);
                self.start_spotify(!visible);
            } else {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
        // One automatic, bounded recovery when a fresh engine does not answer in time. A slow first
        // start is left alone until the grace period ends; after one recovery, a real failure stays
        // visible instead of spinning on "still starting" forever.
        if let Some(deadline) = self.engine_deadline {
            if self.engine_ready && self.conn == Conn::Connected {
                self.engine_deadline = None;
            } else if Instant::now() >= deadline
                && self.restart_at.is_none()
                && !self.installing.load(Ordering::SeqCst)
                && !self.cli_busy.load(Ordering::SeqCst)
            {
                self.engine_deadline = None;
                if self.engine_recoveries == 0 {
                    self.engine_recoveries = 1;
                    self.recover_engine_start("the player did not become ready in time");
                } else {
                    crate::logger::warn("engine startup: still not ready after one automatic recovery");
                    self.engine_broken = Some("Spotify is still starting after an automatic restart.".into());
                    self.just_updated = false;
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
        // The watchdog thread does the hiding and trimming; this only tells it what's wanted. While
        // Tonebox runs, any Spotify is its engine (it connects to whichever one runs), so its window
        // stays hidden from the very first moment, not only once Tonebox has connected.
        let ours = self.engine_owned || self.conn == Conn::Connected;
        engine::KEEP_HIDDEN.store(self.settings.hide_engine && !self.engine_shown, Ordering::SeqCst);
        // A minimized engine draws nothing; keep it so while it's hidden and connected.
        let keep_min = self.settings.hide_engine && !self.engine_shown && self.conn == Conn::Connected && std::env::var_os("TONEBOX_NO_MINIMIZE").is_none();
        if self.keep_min_sent != keep_min {
            self.keep_min_sent = keep_min;
            self.bridge.send(Cmd::KeepMinimized(keep_min));
        }
        engine::KEEP_LEAN.store(ours && self.settings.lean_engine && !self.engine_shown, Ordering::SeqCst);
    }

    pub(super) fn run_cli(&mut self, args: Vec<Vec<String>>, label: &str) {
        self.run_cli_wait(args, label, Duration::ZERO, false, false);
    }

    /// The same, after a wait, and with Spotify closed first: a repair writes Spotify's own files,
    /// and Spicetify cannot do that while that window is open. With `start_after`, a successful run
    /// starts Spotify hidden again; a failed run drops the flag and leaves it closed.
    pub(super) fn run_cli_wait(&mut self, args: Vec<Vec<String>>, label: &str, wait: Duration, close_engine: bool, start_after: bool) {
        if crate::datadir::isolated() {
            crate::logger::info(&format!("dev mode: spicetify command skipped ({label})"));
            self.notify("Dev build: Spotify and Spicetify are left untouched.");
            return;
        }
        let Some(cli) = self.setup.cli.clone() else {
            self.notify("The spicetify command wasn't found.");
            return;
        };
        if self.cli_busy.swap(true, Ordering::SeqCst) {
            crate::logger::warn(&format!("{label}: skipped, another spicetify command is still running"));
            self.notify(format!("{label}: wait for the running spicetify command"));
            return;
        }
        self.start_after_apply = start_after;
        let out = self.cli_out.clone();
        let busy = self.cli_busy.clone();
        let label = label.to_string();
        let applied = args.iter().any(|a| a.iter().any(|s| s == "apply"));
        self.cli_apply.store(applied, Ordering::SeqCst);
        self.notify(format!("{label}…"));
        std::thread::spawn(move || {
            if !wait.is_zero() {
                std::thread::sleep(wait);
            }
            if close_engine && crate::engine::spotify_running() {
                // Spotify can come back by itself after a clean close; a patch needs every process
                // gone, or Spicetify fails on files that are still open.
                crate::engine::stop_unconnected();
                let t = Instant::now();
                while crate::engine::spotify_running() && t.elapsed() < Duration::from_secs(5) {
                    std::thread::sleep(Duration::from_millis(150));
                }
                if crate::engine::spotify_running() {
                    crate::engine::stop_unconnected();
                    std::thread::sleep(Duration::from_millis(400));
                }
                std::thread::sleep(Duration::from_millis(800));
            }
            let mut ok = true;
            let mut failure = String::new();
            for a in args {
                // The apply step is the one a person looks for in the log, so name it as it is.
                let is_apply = a.iter().any(|s| s == "apply");
                let mut c = std::process::Command::new(&cli);
                c.args(extensions::cli_args(&a));
                // No console window: the person sees the page, not a terminal.
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    c.creation_flags(0x0800_0000);
                }
                match c.output() {
                    Ok(o) => {
                        if o.status.success() {
                            if is_apply {
                                crate::logger::info("spicetify apply: done");
                            }
                            continue;
                        }
                        ok = false;
                        let status_text = o.status.code().map(|c| format!("exit code {c}")).unwrap_or_else(|| o.status.to_string());
                        let why = extensions::cli_failure_reason(&String::from_utf8_lossy(&o.stdout), &String::from_utf8_lossy(&o.stderr), &status_text);
                        if is_apply {
                            crate::logger::error(&format!("spicetify apply failed: {why}"));
                        } else {
                            // The step before apply (the config line) has to fail with its reason too.
                            crate::logger::error(&format!("spicetify {} failed: {why}", a.join(" ")));
                        }
                        failure = why;
                        break;
                    }
                    Err(e) => {
                        ok = false;
                        if is_apply {
                            crate::logger::error(&format!("spicetify apply failed: {e}"));
                        } else {
                            crate::logger::error(&format!("spicetify {} failed: {e}", a.join(" ")));
                        }
                        failure = e.to_string();
                        break;
                    }
                }
            }
            *out.lock().unwrap() = Some((ok, if ok { format!("{label}: done") } else { format!("{label} failed: {failure}") }));
            busy.store(false, Ordering::SeqCst);
        });
    }

    pub(super) fn spicetify_page(&mut self, ui: &mut Ui) {
        // A downloaded extension is on disk: put it in Spicetify's list and apply.
        let downloaded = self.ext_done.lock().unwrap().take();
        if let Some((file, res)) = downloaded {
            match res {
                Ok(()) => {
                    crate::logger::info(&format!("{file} installed into {}", extensions::dir().display()));
                    self.reload_setup();
                    self.mp_asked = false;
                    self.run_cli(extensions::change_steps(&file, true), &format!("Adding {file} to Spotify"));
                }
                Err(e) => self.notify(format!("{file} was not installed: {e}")),
            }
        }
        let text = self.c("text");
        let sub = self.c("subtext");
        let card = with_alpha(self.c("main-elevated"), 0.9);
        let accent = self.c("accent");
        self.header_gradient(ui, accent, 260.0);
        egui::ScrollArea::vertical().id_salt("spicetify").auto_shrink([false, false]).show(ui, |ui| {
            let pad = content_pad(ui.available_width());
            ui.add_space(28.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("Spicetify").font(bold(56.0)).color(text));
                    let live = self.info.as_ref().map(|i| format!("Spotify {} • Spicetify {} • {} plan", i.spotify, i.spicetify, i.product)).unwrap_or_else(|| {
                        if self.setup.found { format!("Spicetify {} (Spotify not connected)", self.setup.version) } else { "Spicetify config not found".into() }
                    });
                    ui.label(egui::RichText::new(live).font(regular(14.0)).color(text));
                });
            });
            ui.add_space(24.0);
            let inner_w = (ui.available_width() - pad * 2.0).max(300.0);
            if let Some(why) = self.engine_broken.clone() {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(pad);
                    ui.label(egui::RichText::new(format!("Spotify's page is broken: {why}")).font(regular(13.0)).color(self.c("notification-error")));
                    let busy = self.cli_busy.load(Ordering::SeqCst);
                    if pill(ui, if busy { "Repairing…" } else { "Repair Spicetify" }, self.c("button"), on(self.c("button")), None)
                        .on_hover_text("Puts Spicetify's own files back, takes a fresh backup and patches Spotify once more. Spotify closes for a moment.")
                        .clicked()
                        && !busy
                    {
                        self.repair_engine();
                    }
                });
                ui.add_space(12.0);
            }

            // --- Tonebox's own themes: the picker at the top of this page.
            section(ui, pad, "Tonebox themes", "Native Marketplace ports and ToneBox palette interpretations. Original authors are credited below; custom CSS still applies on top.", text, sub);
            let builtin_now = self.settings.builtin.clone();
            for mood in [crate::themes::Mood::Dark, crate::themes::Mood::Light, crate::themes::Mood::Colourful] {
                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.label(egui::RichText::new(mood.label()).font(bold(16.0)).color(sub));
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(pad);
                    for t in crate::themes::of_mood(mood) {
                        let active = builtin_now == t.name;
                        let (r, resp) = ui.allocate_exact_size(vec2(200.0, 92.0), Sense::click());
                        let p = ui.painter();
                        p.rect_filled(r, 8.0, t.color("main"));
                        p.rect_filled(Rect::from_min_max(r.left_top(), pos2(r.left() + 6.0, r.bottom())), 8.0, t.color("sidebar"));
                        for (i, k) in ["sidebar", "card", "accent", "button", "text", "subtext"].iter().enumerate() {
                            p.circle_filled(pos2(r.left() + 22.0 + i as f32 * 14.0, r.top() + 22.0), 6.0, t.color(k));
                        }
                        if active {
                            text_clip(p, pos2(r.right() - 12.0, r.top() + 22.0), Align2::RIGHT_CENTER, "In use", regular(11.0), t.color("accent"), 60.0);
                        }
                        p.rect_stroke(r, 8.0, Stroke::new(if active { 2.0 } else { 1.0 }, if active { accent } else if resp.hovered() { text } else { with_alpha(sub, 0.4) }), StrokeKind::Inside);
                        text_clip(p, pos2(r.left() + 12.0, r.top() + 46.0), Align2::LEFT_CENTER, t.name, bold(15.0), t.color("text"), 176.0);
                        text_clip(p, pos2(r.left() + 12.0, r.top() + 68.0), Align2::LEFT_CENTER, t.origin, regular(11.0), t.color("subtext"), 176.0);
                        if resp.on_hover_text(format!("Use this theme in Tonebox\n{}", t.origin)).clicked() {
                            self.settings.builtin = t.name.to_string();
                            self.settings.follow_spicetify = false;
                            self.save_settings();
                            let ctx = ui.ctx().clone();
                            self.apply_theme(&ctx);
                        }
                    }
                });
                ui.add_space(10.0);
            }
            ui.horizontal(|ui| {
                ui.add_space(pad);
                if self.settings.builtin.is_empty() && self.settings.follow_spicetify {
                    ui.label(egui::RichText::new("Tonebox follows the theme Spicetify gives Spotify.").color(sub));
                } else if pill(ui, "Follow Spotify's theme", Color32::TRANSPARENT, text, Some(sub)).clicked() {
                    self.settings.builtin = String::new();
                    self.settings.follow_spicetify = true;
                    self.save_settings();
                    let ctx = ui.ctx().clone();
                    self.apply_theme(&ctx);
                }
            });
            ui.add_space(24.0);

            section(ui, pad, "Official Marketplace collection", "All 14 upstream families, 114 original colour palettes, plus Turntable’s CSS-defined default, available offline. A colour scheme is not an identical port of its original layout or scripts.", text, sub);
            let mut choice=None;
            Frame::NONE.inner_margin(Margin::symmetric(pad as i8, 6)).show(ui, |ui| {
                let active=crate::themes::catalog::selected(&self.settings.builtin);
                egui::ComboBox::from_id_salt("marketplace-family").selected_text(active.map(|e|e.name).unwrap_or("Choose a theme family")).show_ui(ui,|ui|{
                    for e in crate::themes::catalog::all() {
                        if ui.selectable_label(active.is_some_and(|a|a.name==e.name),format!("{} · {} schemes",e.name,e.schemes.len())).clicked(){choice=Some((e.name,e.schemes[0].0));}
                    }
                });
                if let Some(e)=active {
                    let stored=e.scheme(&self.settings.scheme).map(|s|s.0).unwrap_or("");
                    egui::ComboBox::from_id_salt("marketplace-scheme").selected_text(stored).show_ui(ui,|ui|{
                        for (name,_) in &e.schemes {if ui.selectable_label(stored==*name,*name).clicked(){choice=Some((e.name,*name));}}
                    });
                    ui.horizontal_wrapped(|ui|{ui.label(format!("{} · {} · {}",e.name,if e.name=="Turntable" {"upstream CSS-defined look"} else {"upstream colours"},e.authors));ui.hyperlink_to("Source & credits",crate::themes::marketplace::source_url(e.name));});
                }
            });
            if let Some((key,scheme))=marketplace_browser::browse(ui){self.settings.builtin=key;if let Some(s)=scheme{self.settings.scheme=s;} self.settings.follow_spicetify=false;self.save_settings();self.apply_theme(ui.ctx());}
            if let Some((family,scheme))=choice {
                self.settings.builtin=crate::themes::catalog::key(family);self.settings.scheme=scheme.into();self.settings.follow_spicetify=false;
                self.save_settings();self.apply_theme(ui.ctx());
            }
            if let Some((authors, dir)) = crate::themes::marketplace::credit(self.render_profile()) {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(pad);
                    ui.label(format!("Native port · {authors} · MIT"));
                    ui.hyperlink_to("Original theme", crate::themes::marketplace::source_url(dir));
                });
                if self.port_sky() {
                    let mut wide = self.settings.sky_full_controls;
                    if ui.checkbox(&mut wide, "Use full-width Tonebox transport instead of the right-hand player").changed() { self.settings.sky_full_controls = wide; self.save_settings(); }
                    let mut still = self.settings.still_sky;
                    if ui.checkbox(&mut still, "Static sky (disable twinkling and shooting stars)").changed() {
                        self.settings.still_sky = still; self.save_settings();
                    }
                }
            }

            if self.mcloud_on(){ui.horizontal_wrapped(|ui|{ui.label("Native mcloud · bulutakbulutt · MIT");ui.hyperlink_to("Original source", "https://github.com/mcloudHQ/mcloud/tree/d4581b9f71d2e605998b273ea6a952ac1dc86650");});}
            if let Some((authors,url))=crate::themes::expressive::credit(self.render_profile()){ui.horizontal_wrapped(|ui|{ui.label(format!("Native port · {authors} · MIT"));ui.hyperlink_to("Original source",url);});}
            if let Some((authors,url))=crate::themes::external::credit(self.render_profile()).or_else(||crate::themes::extras_visual::credit(self.render_profile())) {ui.horizontal_wrapped(|ui|{ui.label(format!("Native adaptation · {authors} · MIT"));ui.hyperlink_to("Original source",url);});}
            if self.settings.builtin==crate::themes::album_dynamic::NAME {ui.horizontal_wrapped(|ui|{ui.label("Album colours · khanhas, harbassan & Julien · MIT");ui.hyperlink_to("Original source","https://github.com/JulienMaille/dribbblish-dynamic-theme/tree/4aea01a2e49b261fb18a54c5d284d75a7baa1d19");});}
            ui.collapsing("Open-source notices and font licence",|ui|{for (name,notice) in [("StarryNight — Delroy Prithvi shooting-star credit and notice",include_str!("../../themes/marketplace/StarryNight/README.md")),("Ziro, text and Terminal — credits and scope",include_str!("../../themes/expressive/NOTICE.md")),("Official themes (MIT)",include_str!("../../themes/marketplace/LICENSE")),("Montserrat (SIL Open Font License)",include_str!("../../themes/marketplace/BurntSienna/font/OFL.txt")),("Terminal",include_str!("../../themes/expressive/Terminal/LICENSE")),("mcloud",include_str!("../../themes/mcloud/LICENSE")),("Dribbblish Dynamic",include_str!("../../themes/album_dynamic/LICENSE-upstream.txt")),("Winamp Classic",include_str!("../../themes/external/LICENSE-winamp-classic.txt")),("PioneerVFD",include_str!("../../themes/external/LICENSE-pioneervfd.txt")),("Frutiger Aero",include_str!("../../themes/external/LICENSE-frutiger-aero.txt")),("Mirage",include_str!("../../themes/extras_visual/Mirage/LICENSE")),("Retrograde",include_str!("../../themes/extras_visual/Retrograde/LICENSE")),("Rhythia",include_str!("../../themes/extras_visual/Rhythia/LICENSE"))] {ui.collapsing(name,|ui|{ui.label(notice);});}});
            // --- Spicetify's own themes on top of that
            section(ui, pad, "Spicetify themes", "Colours come from each theme's color.ini; user.css adds its fonts and any colours it sets on :root. Edits to those files show up here live.", text, sub);
            let (cur_t, cur_s) = self.active_theme();
            let mut themes = self.setup.themes.clone();
            themes.sort_by_key(|t| (t.name != cur_t, t.name != self.setup.current_theme, t.name.to_lowercase()));
            for t in &themes {
                Frame::NONE.inner_margin(Margin { left: pad as i8, right: 0, top: 0, bottom: 0 }).show(ui, |ui| {
                    Frame::new().fill(card).corner_radius(self.card_radius()).inner_margin(Margin::same(16)).show(ui, |ui| {
                        ui.set_width(inner_w - 32.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&t.name).font(bold(18.0)).color(text));
                            if t.name == self.setup.current_theme {
                                badge(ui, "in Spotify", accent);
                            }
                            if t.has_css {
                                badge(ui, "user.css", sub);
                            }
                            if !t.fonts.is_empty() {
                                badge(ui, &t.fonts[0], sub);
                            }
                        });
                        if !t.note.is_empty() {
                            ui.label(egui::RichText::new(&t.note).font(regular(13.0)).color(sub));
                        }
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for (scheme, _) in &t.schemes {
                                let pal = self.setup.palette(&t.name, scheme);
                                let active = cur_t == t.name && cur_s == *scheme;
                                let (r, resp) = ui.allocate_exact_size(vec2(200.0, 56.0), Sense::click());
                                let p = ui.painter();
                                p.rect_filled(r, 8.0, pal.get("main"));
                                p.rect_stroke(r, 8.0, Stroke::new(if active { 2.0 } else { 1.0 }, if active { accent } else if resp.hovered() { text } else { with_alpha(sub, 0.4) }), StrokeKind::Inside);
                                for (i, k) in ["sidebar", "card", "accent", "button", "text", "subtext"].iter().enumerate() {
                                    p.circle_filled(pos2(r.left() + 16.0 + i as f32 * 14.0, r.top() + 18.0), 6.0, pal.get(k));
                                }
                                text_clip(p, pos2(r.left() + 10.0, r.bottom() - 8.0), Align2::LEFT_BOTTOM, scheme, regular(13.0), pal.get("text"), 180.0);
                                if resp.on_hover_text("Use in Tonebox").clicked() {
                                    self.settings.builtin = String::new();
                                    self.settings.theme = t.name.clone();
                                    self.settings.scheme = scheme.clone();
                                    self.settings.follow_spicetify = t.name == self.setup.current_theme && *scheme == self.setup.color_scheme;
                                    self.save_settings();
                                    let ctx = ui.ctx().clone();
                                    self.apply_theme(&ctx);
                                }
                            }
                        });
                    });
                });
                ui.add_space(8.0);
            }
            ui.horizontal(|ui| {
                ui.add_space(pad);
                let builtin_active = self.active_builtin().is_some();
                let differs = !builtin_active && (cur_t != self.setup.current_theme || cur_s != self.setup.color_scheme);
                if builtin_active {
                    ui.label(egui::RichText::new("This is a Tonebox theme. Spotify's own window keeps its Spicetify theme.").color(sub));
                } else if differs {
                    let key = format!("{cur_t}/{cur_s}");
                    let label = if self.confirm_apply.as_deref() == Some(&key) { "Click again: Spotify restarts" } else { "Use this theme in Spotify too" };
                    if pill(ui, label, self.c("button"), on(self.c("button")), None).clicked() {
                        if self.confirm_apply.as_deref() == Some(&key) {
                            self.confirm_apply = None;
                            self.run_cli(
                                vec![vec!["config".into(), "current_theme".into(), cur_t.clone(), "color_scheme".into(), cur_s.clone()], vec!["apply".into()]],
                                "Applying the theme to Spotify",
                            );
                        } else {
                            self.confirm_apply = Some(key);
                        }
                    }
                    if pill(ui, "Follow Spotify's theme", Color32::TRANSPARENT, text, Some(sub)).clicked() {
                        self.settings.follow_spicetify = true;
                        self.save_settings();
                        let ctx = ui.ctx().clone();
                        self.apply_theme(&ctx);
                    }
                } else {
                    ui.label(egui::RichText::new("Tonebox follows the theme Spicetify gives Spotify.").color(sub));
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                let mut g = self.settings.cover_glow;
                if ui.checkbox(&mut g, "Cover glow behind the panels (a native take on TOVIE://PRISM's Luminous mode)").changed() {
                    self.settings.cover_glow = g;
                    self.save_settings();
                }
            });
            ui.add_space(28.0);

            // --- Extensions (the full list has its own page; this is the way in)
            let live: Vec<String> = self.info.as_ref().map(|i| i.extensions.clone()).unwrap_or_default();
            let urls = self.mp_urls.lock().unwrap().clone().unwrap_or_default();
            let ext_rows = extensions::rows(&self.setup, &live, &urls);
            let installed = ext_rows.iter().filter(|r| r.installed()).count();
            let on_count = ext_rows.iter().filter(|r| r.installed() && r.enabled).count();
            let attention = ext_rows.iter().filter(|r| r.attention()).count();
            section(ui, pad, "Extensions", "Spicetify extensions run inside Spotify's engine. The Extensions page says which ones are really there, what each one does, where its controls are, and installs or removes it.", text, sub);
            Frame::NONE.inner_margin(Margin { left: pad as i8, right: 0, top: 0, bottom: 0 }).show(ui, |ui| {
                Frame::new().fill(card).corner_radius(10).inner_margin(Margin::symmetric(18, 16)).show(ui, |ui| {
                    ui.set_width(inner_w - 36.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(format!("{on_count} of {installed} installed extensions are on")).font(bold(17.0)).color(text));
                            let note = if attention == 0 { "Everything is in place.".to_string() } else if attention == 1 { "1 row needs a look.".to_string() } else { format!("{attention} rows need a look.") };
                            ui.label(egui::RichText::new(note).font(regular(13.0)).color(if attention == 0 { sub } else { self.c("notification-error") }));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if pill(ui, "Open extensions", self.c("button"), on(self.c("button")), None).clicked() {
                                self.go(Route::Extensions);
                            }
                        });
                    });
                });
            });
            ui.add_space(28.0);
            section(ui, pad, "Custom apps", "Custom apps are full pages inside Spotify; open them from Spotify's window.", text, sub);
            ui.horizontal_wrapped(|ui| {
                ui.add_space(pad);
                let apps = self.info.as_ref().map(|i| i.apps.clone()).unwrap_or_else(|| self.setup.custom_apps.clone());
                for a in apps {
                    badge(ui, &a, text);
                }
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                if pill(ui, "Show Spotify's engine window", Color32::TRANSPARENT, text, Some(sub)).on_hover_text("For custom apps and settings that only exist inside Spotify.").clicked() {
                    self.show_engine();
                }
                if pill(ui, "Hide it again", Color32::TRANSPARENT, text, Some(sub)).clicked() {
                    self.hide_engine();
                }
            });
            ui.add_space(28.0);
            section(ui, pad, "Tonebox updates", "Tonebox checks GitHub Releases (GekkeTovie/tonebox), verifies the SHA-256 checksum, and runs Tonebox Setup so your settings stay intact.", text, sub);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                let checking = self.update_check.is_some();
                if pill(ui, if checking { "Checking…" } else { "Check for updates" }, self.c("button"), on(self.c("button")), None).clicked() && !checking {
                    self.update_status = "Checking GitHub for updates…".into();
                    self.update_check = Some(updater::spawn_check(ui.ctx().clone(), true));
                }
                if let Some(rel) = self.update_available.clone() {
                    if pill(ui, &format!("Install v{}", rel.version), self.c("accent"), on(self.c("accent")), None).clicked() {
                        self.update_dialog_open = true;
                    }
                }
                ui.add_space(8.0);
                ui.label(egui::RichText::new(&self.update_status).font(regular(13.0)).color(sub));
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                if ui.checkbox(&mut self.settings.auto_check_updates, "Check for Tonebox updates on startup").changed() {
                    self.save_settings();
                }
            });
            ui.add_space(28.0);
            section(ui, pad, "Ads", "On the free plan Spotify plays its ads in its own engine. Tonebox never skips, mutes or hides that audio; during an ad it shows a plain \"Advertisement\" line instead of the ad's pictures.", text, sub);
            ui.add_space(40.0);
        });
    }

}
