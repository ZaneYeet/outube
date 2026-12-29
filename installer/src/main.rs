#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use gpui_kit::{
    Animation, AnimationExt as _, AppContext as _, Bounds, Context, Hsla,
    IntoElement, ParentElement as _, PathBuilder, Render, Styled as _, Transformation, Window,
    WindowBounds, WindowOptions, canvas, div, ease_in_out, percentage, point,
    prelude::FluentBuilder as _, px, size,
    base::spring,
    component::{
        ActiveTheme as _, Icon, IconName, Sizable as _,
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        h_flex,
        theme::{Theme, ThemeMode},
        v_flex,
    },
};

const APP_NAME: &str = "OuTube";
const APP_VERSION: &str = "0.1.0";
const APP_EXE_NAME: &str = "OuTube.exe";

/// Embedded release binary built by `build.bat` right before compiling the installer.
const EMBEDDED_APP_BYTES: &[u8] = include_bytes!("../payload/OuTube.exe");

/// Design tokens matching OuTube's AMOLED obsidian palette (concentric radii: 24 outer = 16 inner + 8 pad).
mod palette {
    use gpui_kit::{Hsla, rgb};

    pub fn bg() -> Hsla {
        rgb(0x050507).into()
    }
    pub fn surface() -> Hsla {
        rgb(0x0B0B0F).into()
    }
    pub fn well() -> Hsla {
        rgb(0x101016).into()
    }
    pub fn border() -> Hsla {
        rgb(0x1E1E28).into()
    }
    pub fn text_primary() -> Hsla {
        rgb(0xF4F4F5).into()
    }
    pub fn text_secondary() -> Hsla {
        rgb(0xA1A1AA).into()
    }
    pub fn text_muted() -> Hsla {
        rgb(0x71717A).into()
    }
    pub fn accent() -> Hsla {
        rgb(0xF97316).into()
    }
    pub fn accent_soft() -> Hsla {
        Hsla {
            a: 0.14,
            ..accent()
        }
    }
    pub fn accent_border() -> Hsla {
        Hsla {
            a: 0.42,
            ..accent()
        }
    }
    pub fn success() -> Hsla {
        rgb(0x22C55E).into()
    }
    pub fn danger() -> Hsla {
        rgb(0xEF4444).into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Welcome,
    Installing,
    Complete,
    Failed,
}

struct InstallerApp {
    stage: Stage,
    install_dir: PathBuf,
    create_desktop_shortcut: bool,
    create_start_menu_shortcut: bool,
    launch_after_install: bool,
    progress_target: f32,
    status_line: String,
    error_message: Option<String>,
    opened_at: Instant,
}

impl InstallerApp {
    fn default_install_dir() -> PathBuf {
        let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("Programs").join(APP_NAME)
    }

    fn new() -> Self {
        Self {
            stage: Stage::Welcome,
            install_dir: Self::default_install_dir(),
            create_desktop_shortcut: true,
            create_start_menu_shortcut: true,
            launch_after_install: true,
            progress_target: 0.0,
            status_line: "Ready to install".to_string(),
            error_message: None,
            opened_at: Instant::now(),
        }
    }

    fn start_install(&mut self, cx: &mut Context<Self>) {
        if self.stage == Stage::Installing {
            return;
        }
        self.stage = Stage::Installing;
        self.error_message = None;
        self.progress_target = 0.08;
        self.status_line = "Preparing installation folder…".to_string();
        cx.notify();

        let dir = self.install_dir.clone();
        let make_desktop = self.create_desktop_shortcut;
        let make_start_menu = self.create_start_menu_shortcut;

        cx.spawn(async move |this, cx| {
            let step = |p: f32, msg: &'static str, this: &gpui_kit::WeakEntity<Self>, cx: &mut gpui_kit::AsyncApp| {
                let _ = this.update(cx, |app, cx| {
                    app.progress_target = p;
                    app.status_line = msg.to_string();
                    cx.notify();
                });
            };

            // Step 1: Create directory
            cx.background_executor()
                .timer(Duration::from_millis(240))
                .await;
            if let Err(err) = std::fs::create_dir_all(&dir) {
                let _ = this.update(cx, |app, cx| {
                    app.stage = Stage::Failed;
                    app.error_message = Some(format!("Could not create folder: {err}"));
                    cx.notify();
                });
                return;
            }

            // Step 2: Write embedded OuTube.exe atomically (.tmp -> rename)
            step(0.38, "Extracting OuTube.exe…", &this, cx);
            cx.background_executor()
                .timer(Duration::from_millis(260))
                .await;
            let exe_path = dir.join(APP_EXE_NAME);
            let tmp_path = dir.join(format!("{APP_EXE_NAME}.tmp"));
            let write_res = std::fs::write(&tmp_path, EMBEDDED_APP_BYTES)
                .and_then(|()| std::fs::rename(&tmp_path, &exe_path));
            if let Err(err) = write_res {
                let _ = std::fs::remove_file(&tmp_path);
                let _ = this.update(cx, |app, cx| {
                    app.stage = Stage::Failed;
                    app.error_message = Some(format!(
                        "Could not write {APP_EXE_NAME} (close OuTube if it is running): {err}"
                    ));
                    cx.notify();
                });
                return;
            }

            // Step 3: Shortcuts
            step(0.72, "Creating shortcuts…", &this, cx);
            cx.background_executor()
                .timer(Duration::from_millis(220))
                .await;
            if make_start_menu {
                create_start_menu_shortcut(&exe_path);
            }
            if make_desktop {
                create_desktop_shortcut(&exe_path);
            }

            // Step 4: Uninstall registry entry
            step(0.92, "Registering with Windows Apps…", &this, cx);
            cx.background_executor()
                .timer(Duration::from_millis(220))
                .await;
            register_uninstaller(&dir, &exe_path);

            // Done — brief settle so the progress arc smoothly reaches 100%.
            step(1.0, "Installed successfully", &this, cx);
            cx.background_executor()
                .timer(Duration::from_millis(360))
                .await;
            let _ = this.update(cx, |app, cx| {
                app.stage = Stage::Complete;
                cx.notify();
            });
        })
        .detach();
    }

    fn launch_and_quit(&self, cx: &mut Context<Self>) {
        let exe_path = self.install_dir.join(APP_EXE_NAME);
        let _ = Command::new(&exe_path).spawn();
        cx.quit();
    }
}

/// Smooth GPU-rendered circular progress arc (zero layout thrash).
fn progress_ring(progress: f32, ring_size: f32, color: Hsla) -> impl IntoElement {
    let clamped = progress.clamp(0.0, 1.0);
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let cx = bounds.center().x;
            let cy = bounds.center().y;
            let r = (ring_size * 0.5) - 4.0;
            let segments = 64usize;

            // Track ring
            let mut track = PathBuilder::stroke(px(4.5));
            for i in 0..=segments {
                let angle = (i as f32 / segments as f32) * std::f32::consts::TAU;
                let p = point(cx + px(r * angle.cos()), cy + px(r * angle.sin()));
                if i == 0 {
                    track.move_to(p);
                } else {
                    track.line_to(p);
                }
            }
            if let Ok(path) = track.build() {
                window.paint_path(path, palette::border());
            }

            // Active progress arc (starts at 12 o'clock)
            if clamped > 0.005 {
                let arc_segs = ((segments as f32) * clamped).ceil().max(1.0) as usize;
                let mut arc = PathBuilder::stroke(px(4.5));
                for i in 0..=arc_segs {
                    let frac = (i as f32 / arc_segs as f32) * clamped;
                    let angle = -std::f32::consts::FRAC_PI_2 + frac * std::f32::consts::TAU;
                    let p = point(cx + px(r * angle.cos()), cy + px(r * angle.sin()));
                    if i == 0 {
                        arc.move_to(p);
                    } else {
                        arc.line_to(p);
                    }
                }
                if let Ok(path) = arc.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .size(px(ring_size))
}

impl Render for InstallerApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let smooth_progress = spring(
            "installer-progress-spring",
            self.progress_target,
            cx.theme().motion_tokens().spring_control,
            window,
            cx,
        )
        .clamp(0.0, 1.0);

        // One subtle choreographed entrance on open (transform/opacity feel).
        let _elapsed = self.opened_at.elapsed();
        let lead_in = spring(
            "installer-lead-in",
            1.0,
            cx.theme().motion_tokens().spring_control,
            window,
            cx,
        )
        .clamp(0.0, 1.0);

        let payload_mb = EMBEDDED_APP_BYTES.len() as f64 / (1024.0 * 1024.0);

        div()
            .size_full()
            .bg(palette::bg())
            .p(px(16.0))
            .flex()
            .items_center()
            .justify_center()
            // Outer shell radius (24px) = inner radius (16px) + padding (8px) per better-ui concentric rule.
            .child(
                v_flex()
                    .w_full()
                    .h_full()
                    .p(px(24.0))
                    .gap(px(20.0))
                    .justify_between()
                    .rounded(px(24.0))
                    .border_1()
                    .border_color(palette::border())
                    .bg(palette::surface())
                    .opacity(0.65 + 0.35 * lead_in)
                    // Top header: Lead logo badge + wordmark + version pill
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(
                                h_flex()
                                    .gap(px(12.0))
                                    .items_center()
                                    .child(
                                        div()
                                            .relative()
                                            .size(px(40.0))
                                            .rounded(px(12.0))
                                            .bg(palette::accent_soft())
                                            .border_1()
                                            .border_color(palette::accent_border())
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                div()
                                                    .size(px(14.0))
                                                    .rounded_full()
                                                    .bg(palette::accent())
                                                    .with_animation(
                                                        "logo-pulse",
                                                        Animation::new(Duration::from_secs_f64(2.4))
                                                            .repeat()
                                                            .with_easing(ease_in_out),
                                                        |el, delta| {
                                                            let wave = (delta * std::f32::consts::TAU).sin();
                                                            el.opacity(0.78 + 0.22 * wave)
                                                        },
                                                    ),
                                            ),
                                    )
                                    .child(
                                        v_flex()
                                            .gap(px(1.0))
                                            .child(
                                                div()
                                                    .text_size(px(20.0))
                                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                                    .text_color(palette::text_primary())
                                                    .child(APP_NAME),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(palette::text_muted())
                                                    .child("YouTube Outlier Radar Setup"),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(palette::border())
                                    .bg(palette::well())
                                    .text_size(px(11.0))
                                    .font_family("Cascadia Mono")
                                    .text_color(palette::text_secondary())
                                    .child(format!("v{APP_VERSION} · {payload_mb:.1} MB")),
                            ),
                    )
                    // Stage body
                    .child(match self.stage {
                        Stage::Welcome => v_flex()
                            .w_full()
                            .gap(px(14.0))
                            .child(
                                v_flex()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .text_size(px(24.0))
                                            .font_weight(gpui_kit::FontWeight::BOLD)
                                            .text_color(palette::text_primary())
                                            .child("Install OuTube"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.5))
                                            .text_color(palette::text_secondary())
                                            .child(
                                                "Fast, lightweight desktop research suite for discovering YouTube outliers, analyzing formats, and training thumbnail intuition.",
                                            ),
                                    ),
                            )
                            // Concentric inner well (16px radius)
                            .child(
                                v_flex()
                                    .w_full()
                                    .p(px(14.0))
                                    .gap(px(6.0))
                                    .rounded(px(16.0))
                                    .border_1()
                                    .border_color(palette::border())
                                    .bg(palette::well())
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(palette::text_muted())
                                            .child("Install Location"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_family("Cascadia Mono")
                                            .text_color(palette::text_primary())
                                            .truncate()
                                            .child(self.install_dir.display().to_string()),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap(px(20.0))
                                    .flex_wrap()
                                    .child(
                                        Checkbox::new("chk-start-menu")
                                            .label("Start Menu shortcut")
                                            .checked(self.create_start_menu_shortcut)
                                            .on_click(cx.listener(|this, checked, _, cx| {
                                                this.create_start_menu_shortcut = *checked;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Checkbox::new("chk-desktop")
                                            .label("Desktop shortcut")
                                            .checked(self.create_desktop_shortcut)
                                            .on_click(cx.listener(|this, checked, _, cx| {
                                                this.create_desktop_shortcut = *checked;
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .into_any_element(),
                        Stage::Installing => v_flex()
                            .w_full()
                            .py(px(12.0))
                            .gap(px(16.0))
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .relative()
                                    .size(px(108.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(progress_ring(smooth_progress, 108.0, palette::accent()))
                                    .child(
                                        div()
                                            .absolute()
                                            .text_size(px(20.0))
                                            .font_family("Cascadia Mono")
                                            .font_weight(gpui_kit::FontWeight::BOLD)
                                            .text_color(palette::text_primary())
                                            .child(format!("{}%", (smooth_progress * 100.0).round() as u32)),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .gap(px(4.0))
                                    .items_center()
                                    .child(
                                        div()
                                            .text_size(px(16.0))
                                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                            .text_color(palette::text_primary())
                                            .child(self.status_line.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_family("Cascadia Mono")
                                            .text_color(palette::text_muted())
                                            .child("Single-file atomic install · Zero sidecars"),
                                    ),
                            )
                            .into_any_element(),
                        Stage::Complete => v_flex()
                            .w_full()
                            .py(px(12.0))
                            .gap(px(14.0))
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .relative()
                                    .size(px(92.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(progress_ring(1.0, 92.0, palette::success()))
                                    .child(
                                        div()
                                            .absolute()
                                            .child(
                                                Icon::new(IconName::Check)
                                                    .large()
                                                    .text_color(palette::success())
                                                    .with_animation(
                                                        "done-spin",
                                                        Animation::new(Duration::from_millis(420))
                                                            .with_easing(ease_in_out),
                                                        |el, delta| {
                                                            el.transform(Transformation::rotate(
                                                                percentage(-0.08 * (1.0 - delta)),
                                                            ))
                                                        },
                                                    ),
                                            ),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .gap(px(4.0))
                                    .items_center()
                                    .child(
                                        div()
                                            .text_size(px(22.0))
                                            .font_weight(gpui_kit::FontWeight::BOLD)
                                            .text_color(palette::text_primary())
                                            .child("OuTube is installed"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_family("Cascadia Mono")
                                            .text_color(palette::text_secondary())
                                            .child(self.install_dir.join(APP_EXE_NAME).display().to_string()),
                                    ),
                            )
                            .into_any_element(),
                        Stage::Failed => v_flex()
                            .w_full()
                            .p(px(16.0))
                            .gap(px(8.0))
                            .rounded(px(16.0))
                            .border_1()
                            .border_color(palette::danger())
                            .bg(palette::well())
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .text_color(palette::danger())
                                    .child("Installation failed"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(palette::text_secondary())
                                    .child(
                                        self.error_message
                                            .clone()
                                            .unwrap_or_else(|| "Unknown error".to_string()),
                                    ),
                            )
                            .into_any_element(),
                    })
                    // Footer actions
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(palette::text_muted())
                                    .child("No admin rights required · Per-user install"),
                            )
                            .child(match self.stage {
                                Stage::Welcome => h_flex()
                                    .gap(px(8.0))
                                    .child(
                                        Button::new("btn-cancel")
                                            .outline()
                                            .rounded_full()
                                            .label("Cancel")
                                            .on_click(cx.listener(|_, _, _, cx| cx.quit())),
                                    )
                                    .child(
                                        Button::new("btn-install")
                                            .primary()
                                            .rounded_full()
                                            .label("Install OuTube")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.start_install(cx);
                                            })),
                                    )
                                    .into_any_element(),
                                Stage::Installing => div()
                                    .text_size(px(12.0))
                                    .font_family("Cascadia Mono")
                                    .text_color(palette::accent())
                                    .child("Installing…")
                                    .into_any_element(),
                                Stage::Complete => h_flex()
                                    .gap(px(8.0))
                                    .child(
                                        Button::new("btn-close")
                                            .outline()
                                            .rounded_full()
                                            .label("Close")
                                            .on_click(cx.listener(|_, _, _, cx| cx.quit())),
                                    )
                                    .when(self.launch_after_install, |row| {
                                        row.child(
                                            Button::new("btn-launch")
                                                .primary()
                                                .rounded_full()
                                                .label("Launch OuTube")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.launch_and_quit(cx);
                                                })),
                                        )
                                    })
                                    .into_any_element(),
                                Stage::Failed => h_flex()
                                    .gap(px(8.0))
                                    .child(
                                        Button::new("btn-fail-close")
                                            .outline()
                                            .rounded_full()
                                            .label("Close")
                                            .on_click(cx.listener(|_, _, _, cx| cx.quit())),
                                    )
                                    .child(
                                        Button::new("btn-retry")
                                            .primary()
                                            .rounded_full()
                                            .label("Retry")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.start_install(cx);
                                            })),
                                    )
                                    .into_any_element(),
                            }),
                    ),
            )
    }
}

fn create_shortcut(lnk_path: &Path, target_exe: &Path) {
    #[cfg(windows)]
    {
        let script = format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $sc = $ws.CreateShortcut('{}'); \
             $sc.TargetPath = '{}'; \
             $sc.WorkingDirectory = '{}'; \
             $sc.Description = 'OuTube'; \
             $sc.IconLocation = '{},0'; \
             $sc.Save()",
            lnk_path.display().to_string().replace('\'', "''"),
            target_exe.display().to_string().replace('\'', "''"),
            target_exe
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
                .replace('\'', "''"),
            target_exe.display().to_string().replace('\'', "''"),
        );
        let mut cmd = Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ]);
        use std::os::windows::process::CommandExt as _;
        cmd.creation_flags(0x0800_0000);
        let _ = cmd.output();
    }
    #[cfg(not(windows))]
    {
        let _ = (lnk_path, target_exe);
    }
}

fn create_start_menu_shortcut(target_exe: &Path) {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(dirs::config_dir);
    if let Some(app_data) = base {
        let dir = app_data
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs");
        let _ = std::fs::create_dir_all(&dir);
        create_shortcut(&dir.join("OuTube.lnk"), target_exe);
    }
}

fn create_desktop_shortcut(target_exe: &Path) {
    if let Some(desktop) = dirs::desktop_dir() {
        create_shortcut(&desktop.join("OuTube.lnk"), target_exe);
    }
}

fn register_uninstaller(install_dir: &Path, exe_path: &Path) {
    #[cfg(windows)]
    {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\OuTube";
        let size_kb = (EMBEDDED_APP_BYTES.len() / 1024).to_string();
        let pairs: &[(&str, &str, &str)] = &[
            ("DisplayName", "REG_SZ", APP_NAME),
            ("DisplayVersion", "REG_SZ", APP_VERSION),
            ("Publisher", "REG_SZ", "OuTube"),
            ("InstallLocation", "REG_SZ", &install_dir.to_string_lossy()),
            ("DisplayIcon", "REG_SZ", &exe_path.to_string_lossy()),
            ("EstimatedSize", "REG_DWORD", &size_kb),
            ("NoModify", "REG_DWORD", "1"),
            ("NoRepair", "REG_DWORD", "1"),
        ];
        for (name, kind, val) in pairs {
            let mut cmd = Command::new("reg");
            cmd.args(["add", key, "/v", name, "/t", kind, "/d", val, "/f"]);
            use std::os::windows::process::CommandExt as _;
            cmd.creation_flags(0x08000000);
            let _ = cmd.output();
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (install_dir, exe_path);
    }
}

fn run_silent_install() {
    let dir = InstallerApp::default_install_dir();
    let _ = std::fs::create_dir_all(&dir);
    let exe_path = dir.join(APP_EXE_NAME);
    let _ = std::fs::write(&exe_path, EMBEDDED_APP_BYTES);
    create_start_menu_shortcut(&exe_path);
    create_desktop_shortcut(&exe_path);
    register_uninstaller(&dir, &exe_path);
}

fn run_uninstall() {
    let dir = InstallerApp::default_install_dir();
    let _ = std::fs::remove_dir_all(&dir);
    if let Some(desktop) = dirs::desktop_dir() {
        let _ = std::fs::remove_file(desktop.join("OuTube.lnk"));
    }
    if let Some(app_data) = dirs::config_dir() {
        let _ = std::fs::remove_file(
            app_data
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join("OuTube.lnk"),
        );
    }
    #[cfg(windows)]
    {
        let mut cmd = Command::new("reg");
        cmd.args([
            "delete",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\OuTube",
            "/f",
        ]);
        use std::os::windows::process::CommandExt as _;
        cmd.creation_flags(0x08000000);
        let _ = cmd.output();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a.eq_ignore_ascii_case("--uninstall")) {
        run_uninstall();
        return;
    }
    if args.iter().any(|a| a.eq_ignore_ascii_case("--silent") || a.eq_ignore_ascii_case("/S")) {
        run_silent_install();
        return;
    }

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            Theme::update(cx, |theme| {
                theme.mode = ThemeMode::Dark;
                theme.radius = px(10.0);
                theme.font_size = px(14.0);
                theme.colors.background = palette::bg();
                theme.colors.foreground = palette::text_primary();
                theme.colors.primary = palette::accent();
                theme.colors.primary_foreground = palette::bg();
                theme.colors.border = palette::border();
            });

            let bounds = Bounds::centered(None, size(px(580.0), px(420.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(520.0), px(380.0))),
                is_resizable: false,
                titlebar: Some(gpui_kit::TitlebarOptions {
                    title: Some("OuTube Setup".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |_window, cx| cx.new(|_| InstallerApp::new()))
                .expect("failed to open OuTube Setup window");
        });
}
