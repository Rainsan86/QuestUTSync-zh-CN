mod detector;
mod openvr;
mod overlay;
mod pipe;
mod scanner;
mod sleeve_bridge;
mod solver;
mod ui;

use detector::{CalibrationEngine, LogLevel};
use eframe::egui;
use overlay::DashboardOverlay;
use scanner::{RoomScanner, ScanPhase, ServerState};
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

struct CliOptions {
    show_help: bool,
    self_test: bool,
    headless: bool,
    run_once: bool,
    scan_room: bool,
    pair_tracker: bool,
    no_autolaunch: bool,
    dry_run: bool,
    feet_back_cm: f32,
}

fn parse_args(args: &[String]) -> Result<CliOptions, String> {
    let mut opts = CliOptions {
        show_help: false,
        self_test: false,
        headless: false,
        run_once: false,
        scan_room: false,
        pair_tracker: false,
        no_autolaunch: false,
        dry_run: false,
        feet_back_cm: 0.0,
    };

    let mut i = 0;
    while i < args.len() {
        match args[i].to_ascii_lowercase().as_str() {
            "--help" | "-h" | "/?" | "-?" => {
                opts.show_help = true;
                return Ok(opts);
            }
            "--selftest" => opts.self_test = true,
            "--headless" => opts.headless = true,
            "--once" => {
                opts.run_once = true;
                opts.headless = true;
            }
            "--scan" => opts.scan_room = true,
            "--pair" => opts.pair_tracker = true,
            "--no-autolaunch" => opts.no_autolaunch = true,
            "--dry-run" => opts.dry_run = true,
            "--feet-back-cm" => {
                let Some(val_str) = args.get(i + 1) else {
                    return Err("缺少 --feet-back-cm 的参数值".to_string());
                };
                let cm: f32 = val_str
                    .parse()
                    .map_err(|_| format!("--feet-back-cm 的数值无效：{val_str}"))?;
                if !cm.is_finite() || cm.abs() > 30.0 {
                    return Err("--feet-back-cm 必须在 -30 到 30 之间".to_string());
                }
                opts.feet_back_cm = cm;
                i += 1;
            }
            other => {
                // Never ignore unknown args: a typo like "--dryrun" would otherwise write to VIVE Hub for real.
                return Err(format!("未知或无效的参数：{other}"));
            }
        }
        i += 1;
    }

    Ok(opts)
}

fn print_help() {
    println!("============================================================");
    println!(" QuestUTSync - Vive Ultimate Tracker 自动校准");
    println!("============================================================");
    println!("用法: tracker_setup_lite.exe [选项]\n");
    println!("选项:");
    println!("  --scan              执行免手动房间扫描（无需 HTC 应用/头显）后退出");
    println!("  --pair              将下一个空闲接收器槽位置于配对模式后退出");
    println!("  --no-autolaunch     启动时不自动静默启动 ViveTrackerServer.exe");
    println!("  --headless          以控制台模式运行，不显示 GUI/叠加层");
    println!("  --once              校准一次（无头模式）后立即退出");
    println!("  --dry-run           仅计算对齐变换，不发送到 VIVE Hub 管道");
    println!("  --feet-back-cm <n>  将双脚置于头显后方 n cm（默认 0，范围 -30..30）");
    println!("  --selftest          运行内置数学与 ABI 验证测试套件");
    println!("  --help, -h          显示本帮助\n");
    println!("VR 内校准步骤:");
    println!("  1. 站直并目视前方保持 1 秒（单声提示音 = 已就绪）。");
    println!("  2. 抬起左脚 10+ cm（双声提示音 = 同步完成！）。");
}

fn try_relaunch_with_allowed_pipe_name(raw_args: &[String]) -> Option<ExitCode> {
    if std::env::var_os("QUESTUTSYNC_ALIAS_ACTIVE").as_deref() == Some("1".as_ref()) {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let name = exe.file_name()?.to_string_lossy();
    if name.eq_ignore_ascii_case("tracker_setup_lite.exe")
        || name.eq_ignore_ascii_case("tracker_setup.exe")
        || name.eq_ignore_ascii_case("vrserver.exe")
    {
        return None;
    }

    let staged_exe = match stage_alias_executable(&exe) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("[启动警告] 无法创建名为 tracker_setup_lite.exe 的副本：{err}");
            eprintln!("[启动警告] 将以原名继续运行。VIVE Hub 只接受该名称，因此同步可能被忽略。");
            return None;
        }
    };

    let status = match Command::new(&staged_exe)
        .args(raw_args)
        .env("QUESTUTSYNC_ALIAS_ACTIVE", "1")
        .status()
    {
        Ok(s) => s,
        Err(err) => {
            eprintln!("[启动警告] 无法启动 '{}'：{err}", staged_exe.display());
            return None;
        }
    };
    let code = status.code().unwrap_or(1).clamp(0, 255) as u8;
    Some(ExitCode::from(code))
}

/// Stages the executable into `%TEMP%\QuestUTSync\<size>-<mtime>\tracker_setup_lite.exe`
/// so a concurrent launch of the same build reuses the existing copy instead of failing
/// to overwrite a running binary.
fn stage_alias_executable(exe: &std::path::Path) -> Result<PathBuf, std::io::Error> {
    let src_meta = std::fs::metadata(exe)?;
    let mtime_ns = src_meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);

    let stage_root = std::env::temp_dir().join("QuestUTSync");
    let stage_dir = stage_root.join(format!("{:x}-{:x}", src_meta.len(), mtime_ns));
    std::fs::create_dir_all(&stage_dir)?;

    let staged_exe = stage_dir.join("tracker_setup_lite.exe");
    let is_same = |p: &std::path::Path| -> bool {
        std::fs::metadata(p).ok().is_some_and(|m| m.len() == src_meta.len())
    };
    if !is_same(&staged_exe) {
        if let Err(err) = std::fs::copy(exe, &staged_exe) {
            if !is_same(&staged_exe) {
                return Err(err);
            }
        }
    }

    // Stage openvr_api.dll next to the aliased exe if present next to the original exe.
    if let Some(orig_dir) = exe.parent() {
        let src_dll = orig_dir.join("openvr_api.dll");
        let dst_dll = stage_dir.join("openvr_api.dll");
        if src_dll.exists() && !dst_dll.exists() {
            let _ = std::fs::copy(&src_dll, &dst_dll);
        }
    }

    // Best-effort cleanup of stale staging folders and legacy flat copy.
    let _ = std::fs::remove_file(stage_root.join("tracker_setup_lite.exe"));
    if let Ok(entries) = std::fs::read_dir(&stage_root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && path != stage_dir {
                let _ = std::fs::remove_dir_all(&path);
            }
        }
    }

    Ok(staged_exe)
}

fn run_cli_pair(opts: &CliOptions) -> ExitCode {
    println!("============================================================");
    println!(" QuestUTSync - 接收器追踪器配对（无需 HTC 应用）");
    println!("============================================================");
    let scanner = RoomScanner::new(!opts.no_autolaunch, opts.dry_run, true);
    let start_wait = Instant::now();
    loop {
        for (_, msg) in scanner.drain_logs() {
            println!("{msg}");
        }
        let snap = scanner.snapshot();
        match snap.server_state {
            ServerState::Running => break,
            ServerState::NotInstalled => {
                eprintln!("[错误] 未找到 ViveTrackerServer.exe。");
                return ExitCode::from(1);
            }
            ServerState::Offline if start_wait.elapsed() >= Duration::from_secs(14) => {
                eprintln!("[错误] ViveTrackerServer.exe 在 14 秒内未启动。");
                return ExitCode::from(1);
            }
            _ => std::thread::sleep(Duration::from_millis(150)),
        }
    }

    scanner.pair_tracker(None);
    let wait = Instant::now();
    while wait.elapsed() < Duration::from_secs(6) {
        let logs = scanner.drain_logs();
        let mut done = false;
        let mut ok = true;
        for (lvl, msg) in logs {
            println!("{msg}");
            if msg.starts_with("[Pair]") {
                done = true;
                if lvl == LogLevel::Error {
                    ok = false;
                }
            }
        }
        if done {
            return if ok { ExitCode::SUCCESS } else { ExitCode::from(1) };
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    eprintln!("[错误] 等待配对响应超时。");
    ExitCode::from(1)
}

fn run_cli_scan(opts: &CliOptions) -> ExitCode {
    println!("============================================================");
    println!(" QuestUTSync - 免手动房间扫描（无需 HTC 应用）");
    println!("============================================================");
    let scanner = RoomScanner::new(!opts.no_autolaunch, opts.dry_run, true);

    // Wait up to 8s for standalone ViveTrackerServer.exe to come online
    let start_wait = Instant::now();
    loop {
        for (_, msg) in scanner.drain_logs() {
            println!("{msg}");
        }
        let snap = scanner.snapshot();
        match snap.server_state {
            ServerState::Running => break,
            ServerState::NotInstalled => {
                eprintln!("[错误] 未找到 ViveTrackerServer.exe。");
                return ExitCode::from(1);
            }
            ServerState::Offline if start_wait.elapsed() >= Duration::from_secs(14) => {
                eprintln!("[错误] ViveTrackerServer.exe 在 14 秒内未启动。");
                return ExitCode::from(1);
            }
            _ => std::thread::sleep(Duration::from_millis(150)),
        }
    }

    scanner.start_scan();
    let mut last_pct: Option<u8> = None;

    loop {
        for (_, msg) in scanner.drain_logs() {
            println!("{msg}");
        }
        let snap = scanner.snapshot();
        match snap.phase {
            ScanPhase::Scanning {
                elapsed_s,
                overall_pct,
                low_light,
                overspeed,
                ..
            } => {
                if last_pct != Some(overall_pct) {
                    last_pct = Some(overall_pct);
                    let mut flags = String::new();
                    if overspeed {
                        flags.push_str(" [过快]");
                    }
                    if low_light {
                        flags.push_str(" [光线不足]");
                    }
                    println!("[扫描中] 覆盖率：{overall_pct}% ({elapsed_s:.1}s){flags}");
                }
            }
            ScanPhase::Completed { .. } => return ExitCode::SUCCESS,
            ScanPhase::Error { .. } => return ExitCode::from(1),
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

fn run_headless(opts: &CliOptions) -> ExitCode {
    println!("============================================================");
    println!(" QuestUTSync - Vive Ultimate Tracker 自动校准");
    println!("============================================================");
    if opts.feet_back_cm != 0.0 {
        println!("[配置] 双脚置于头显后方 {:.1} cm。", opts.feet_back_cm);
    }

    let mut engine = CalibrationEngine::new(
        opts.dry_run,
        opts.feet_back_cm,
        false,
        true,
        !opts.no_autolaunch,
    );
    if !engine.try_connect_vr(false) {
        eprintln!("请确保 SteamVR 正在运行，然后重新启动 QuestUTSync。");
        return ExitCode::from(1);
    }

    println!("\n[就绪] 随时在 VR 中同步的方法：");
    println!("  1. 自然站立并目视前方 1 秒（第一声提示音 = 已就绪）。");
    println!("  2. 抬起左腿约 10+ cm，右脚保持踩地（双声提示音 = 同步完成！）。\n");

    loop {
        let synced = engine.tick(false);
        if synced && opts.run_once {
            return ExitCode::SUCCESS;
        }
        if engine.vr.is_none() {
            return ExitCode::SUCCESS;
        }
        let sleep_ms = if engine.latest_frame.ready_for_solver() {
            33
        } else {
            200
        };
        std::thread::sleep(Duration::from_millis(sleep_ms));
    }
}

struct QuestUTSyncApp {
    // Declared BEFORE `engine` so Drop destroys IVROverlay before VR_ShutdownInternal / FreeLibrary.
    overlay: Option<DashboardOverlay>,
    overlay_attempted: bool,
    engine: CalibrationEngine,
}

impl QuestUTSyncApp {
    fn new(cc: &eframe::CreationContext<'_>, opts: &CliOptions) -> Self {
        ui::apply_style(&cc.egui_ctx);
        let mut engine = CalibrationEngine::new(
            opts.dry_run,
            opts.feet_back_cm,
            true,
            false,
            !opts.no_autolaunch,
        );
        engine.try_connect_vr(false);
        let mut app = Self {
            engine,
            overlay: None,
            overlay_attempted: false,
        };
        app.ensure_overlay(cc.gl.as_ref());
        app
    }

    fn ensure_overlay(&mut self, gl: Option<&std::sync::Arc<eframe::glow::Context>>) {
        if self.engine.vr.is_none() {
            self.overlay = None;
            self.overlay_attempted = false;
            return;
        }
        if self.overlay.is_some() || self.overlay_attempted {
            return;
        }
        self.overlay_attempted = true;
        let Some(gl) = gl else { return };
        let Some(api) = self.engine.vr.as_ref().and_then(|v| v.overlay_api()) else {
            return;
        };
        match DashboardOverlay::try_create(api, gl.clone()) {
            Ok(ov) => {
                self.engine.log(
                    LogLevel::Success,
                    "[叠加层] 已注册 SteamVR 仪表盘标签页（QuestUTSync）。",
                );
                self.overlay = Some(ov);
            }
            Err(e) => {
                self.engine
                    .log(LogLevel::Warn, format!("[叠加层] 已禁用：{e}"));
            }
        }
    }
}

impl eframe::App for QuestUTSyncApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Destroy overlay BEFORE VR_ShutdownInternal if SteamVR is quitting.
        if self.engine.vr.as_ref().is_some_and(|v| v.poll_quit_requested()) {
            self.overlay = None;
            self.overlay_attempted = false;
            self.engine.disconnect_vr("SteamVR 正在关闭，已断开连接。");
        }

        self.engine.tick(true);
        self.ensure_overlay(frame.gl());

        // Render shared UI to desktop window
        let overlay_ready = self.overlay.is_some();
        let actions = ui::draw(ctx, &mut self.engine, overlay_ready, false);
        if actions.reconnect_vr {
            self.overlay = None;
            self.overlay_attempted = false;
            self.engine.try_connect_vr(true);
            self.ensure_overlay(frame.gl());
        }
        if actions.show_in_dashboard {
            if let Some(ov) = self.overlay.as_ref() {
                ov.show_in_dashboard();
            }
        }

        // Render shared UI to SteamVR Dashboard Overlay when visible
        let mut overlay_visible = false;
        if let Some(mut ov) = self.overlay.take() {
            overlay_visible = ov.render_if_visible(|vr_ctx| {
                let _ = ui::draw(vr_ctx, &mut self.engine, true, true);
            });
            self.overlay = Some(ov);
        }

        // Keep polling at 60 Hz when VR overlay is visible, 30 Hz when tracking or scanning, 5 Hz when idle.
        let scanning_active = matches!(
            self.engine.scan_snapshot.phase,
            ScanPhase::Starting | ScanPhase::Scanning { .. } | ScanPhase::Finalizing { .. }
        );
        let interval_ms = if overlay_visible {
            16
        } else if self.engine.latest_frame.ready_for_solver() || scanning_active {
            33
        } else {
            200
        };
        ctx.request_repaint_after(Duration::from_millis(interval_ms));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Destroy overlay before dropping OpenVrSession (VR_ShutdownInternal).
        self.overlay = None;
        self.engine.vr = None;
    }
}

fn main() -> ExitCode {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let opts = match parse_args(&raw_args) {
        Ok(o) => o,
        Err(msg) => {
            eprintln!("{msg}\n");
            print_help();
            return ExitCode::from(2);
        }
    };

    if opts.show_help {
        print_help();
        return ExitCode::SUCCESS;
    }

    if opts.self_test {
        return match solver::run_self_test() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("[FAIL] {e}");
                ExitCode::from(1)
            }
        };
    }

    if !opts.dry_run {
        if let Some(code) = try_relaunch_with_allowed_pipe_name(&raw_args) {
            return code;
        }
    }

    if opts.pair_tracker {
        return run_cli_pair(&opts);
    }

    if opts.scan_room {
        return run_cli_scan(&opts);
    }

    if opts.headless {
        return run_headless(&opts);
    }

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("QuestUTSync — Vive Ultimate Tracker 校准器")
            .with_inner_size([860.0, 680.0])
            .with_min_inner_size([680.0, 520.0]),
        ..Default::default()
    };

    match eframe::run_native(
        "QuestUTSync",
        native_options,
        Box::new(move |cc| Ok(Box::new(QuestUTSyncApp::new(cc, &opts)))),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("[GUI 错误] {e}");
            ExitCode::from(1)
        }
    }
}
