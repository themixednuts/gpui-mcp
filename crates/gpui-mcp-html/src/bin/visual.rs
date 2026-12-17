//! Native GPUI fixture and exact-window capture helper for visual parity tests.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, ensure};
use clap::{Parser, Subcommand, ValueEnum};
use gpui::{
    App, AppContext as _, AsyncWindowContext, Bounds, Context, IntoElement, Modifiers, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, Render, Task, Window,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowHandle, WindowOptions,
    point, px, size,
};
use gpui_mcp::{Automation, NativeWindowId, ProcessId};
use gpui_mcp_capture::CaptureFailure;
use gpui_mcp_html::{BindingDocument, HookRegistry, HtmlUi, LiveHtml};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};

const PARITY_HTML: &str = include_str!("../../../../visual-tests/fixtures/parity.html");
const COMPLEX_LAYOUT_HTML: &str =
    include_str!("../../../../visual-tests/fixtures/complex-layout.html");
const BEHAVIORS_HTML: &str = include_str!("../../../../visual-tests/fixtures/behaviors.html");
const WINDOW_TITLE: &str = "gpui-mcp visual parity fixture";
const VIEWPORT_WIDTH: u32 = 640;
const VIEWPORT_HEIGHT: u32 = 480;
const FIXTURE_BACKGROUND: Rgba<u8> = Rgba([16, 20, 28, 255]);
const FIXTURE_READY_TIMEOUT: Duration = Duration::from_secs(5);
const FRAME_POLL_INTERVAL: Duration = Duration::from_millis(16);
const ERROR_PREFIX: &str = "GPUI_VISUAL_ERROR: ";

#[derive(Debug, Parser)]
#[command(about = "Run and capture the gpui-mcp HTML visual parity fixture")]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Open the deterministic frameless GPUI fixture window.
    Fixture {
        #[arg(long, value_enum, default_value_t = FixtureName::Parity)]
        fixture: FixtureName,
        #[arg(long, value_enum, default_value_t = FixtureState::Baseline)]
        state: FixtureState,
    },
    /// Capture one exact native window and normalize it to CSS pixels.
    Capture {
        #[arg(long)]
        pid: u32,
        #[arg(long)]
        window_id: u32,
        #[arg(long)]
        output: PathBuf,
        #[arg(long)]
        raw_output: Option<PathBuf>,
        #[arg(long, default_value_t = VIEWPORT_WIDTH)]
        width: u32,
        #[arg(long, default_value_t = VIEWPORT_HEIGHT)]
        height: u32,
        #[arg(long, default_value_t = 10_000)]
        timeout_ms: u64,
        #[arg(long, default_value_t = 300)]
        settle_ms: u64,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
enum FixtureName {
    Parity,
    ComplexLayout,
    Behaviors,
}

impl FixtureName {
    fn html(self) -> &'static str {
        match self {
            Self::Parity => PARITY_HTML,
            Self::ComplexLayout => COMPLEX_LAYOUT_HTML,
            Self::Behaviors => BEHAVIORS_HTML,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
enum FixtureState {
    #[default]
    Baseline,
    Hover,
    Focus,
    DropdownOpen,
}

impl FixtureState {
    fn action(self) -> Option<(&'static str, FixtureAction)> {
        match self {
            Self::Baseline => None,
            Self::Hover => Some(("hover-card", FixtureAction::Hover)),
            Self::Focus => Some(("focus-card", FixtureAction::Focus)),
            Self::DropdownOpen => Some(("dropdown", FixtureAction::Click)),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum FixtureAction {
    Hover,
    Focus,
    Click,
}

struct FixtureView {
    live: LiveHtml,
}

impl Render for FixtureView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.live.render(window, cx)
    }
}

fn main() {
    if let Err(error) = run() {
        print_error(format_args!("{error:#}"));
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    match Arguments::parse().command {
        Command::Fixture { fixture, state } => run_fixture(fixture, state),
        Command::Capture {
            pid,
            window_id,
            output,
            raw_output,
            width,
            height,
            timeout_ms,
            settle_ms,
        } => capture_window(&CaptureRequest {
            target: gpui_mcp_capture::CaptureTarget::new(
                ProcessId::new(pid).context("capture process ID must be nonzero")?,
                NativeWindowId::new(window_id).context("capture window ID must be nonzero")?,
            ),
            output,
            raw_output,
            width,
            height,
            timeout: Duration::from_millis(timeout_ms),
            settle: Duration::from_millis(settle_ms),
        }),
    }
}

fn run_fixture(fixture: FixtureName, state: FixtureState) -> Result<()> {
    ensure!(
        state == FixtureState::Baseline || fixture == FixtureName::Behaviors,
        "interactive states are available only for the behaviors fixture"
    );
    let ui = HtmlUi::compile(fixture.html(), BindingDocument::new())
        .context("compile visual parity fixture")?;
    ensure!(
        ui.diagnostics().is_empty(),
        "fixture compiler diagnostics: {:?}",
        ui.diagnostics()
    );
    let automation = Automation::for_test();
    let live = LiveHtml::new(ui, automation.clone(), HookRegistry::new())
        .context("connect visual parity fixture")?;
    ensure!(
        live.diagnostics().is_empty(),
        "fixture renderer diagnostics: {:?}",
        live.diagnostics()
    );

    gpui_platform::application().run(move |cx: &mut App| {
        gpui_mcp_html::init(cx);
        let bounds = Bounds::centered(None, fixture_content_size(), cx);
        let opened = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                focus: true,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                window_background: WindowBackgroundAppearance::Opaque,
                window_decorations: Some(WindowDecorations::Client),
                ..WindowOptions::default()
            },
            move |window, cx| {
                window.set_window_title(WINDOW_TITLE);
                let Some(native_window_id) = gpui_mcp::native_window_id(window) else {
                    print_error("the active platform does not expose a native window identifier");
                    cx.quit();
                    return cx.new(|_| FixtureView { live });
                };
                // `Window::resize` is GPUI's cross-platform content-size API. Its
                // platform implementations account for each OS's non-client area.
                window.resize(fixture_content_size());
                let automation = automation.clone();
                window
                    .spawn(cx, async move |cx| {
                        if let Err(error) = wait_for_content_surface(&automation, cx).await {
                            print_error(format_args!(
                                "could not present fixture window: {error:#}"
                            ));
                            let _ = cx.update(|_, cx| cx.quit());
                            return;
                        }

                        if let Some((node_name, action)) = state.action() {
                            let completed_frame = automation.completed_frames();
                            let result = cx.update(|window, cx| {
                                apply_fixture_action(&automation, node_name, action, window, cx)
                            });
                            match result {
                                Ok(Ok(())) => {}
                                Ok(Err(error)) => {
                                    print_error(format_args!(
                                        "could not apply fixture state: {}",
                                        error.message
                                    ));
                                    let _ = cx.update(|_, cx| cx.quit());
                                    return;
                                }
                                Err(error) => {
                                    print_error(format_args!(
                                        "could not update fixture window: {error}"
                                    ));
                                    return;
                                }
                            }
                            if let Err(error) =
                                wait_for_completed_frame(&automation, completed_frame, cx).await
                            {
                                print_error(format_args!(
                                    "could not present fixture state: {error:#}"
                                ));
                                let _ = cx.update(|_, cx| cx.quit());
                                return;
                            }
                        }
                        print_ready(native_window_id.get());
                    })
                    .detach();
                cx.new(|_| FixtureView { live })
            },
        );
        quit_unless_opened(opened, cx);
        cx.activate(true);
    });
    Ok(())
}

fn apply_fixture_action(
    automation: &Automation,
    node_name: &str,
    action: FixtureAction,
    window: &mut Window,
    cx: &mut App,
) -> Result<(), gpui_mcp::BridgeError> {
    let tree = automation.snapshot();
    let node = tree
        .nodes
        .values()
        .find(|node| node.id == node_name || node.id.ends_with(&format!(".{node_name}")))
        .ok_or_else(|| {
            gpui_mcp::BridgeError::new(
                gpui_mcp::ErrorCode::NotFound,
                "fixture semantic element was not found",
            )
        })?;
    if matches!(action, FixtureAction::Focus) {
        if window.focus_observed_element(&node.id, cx) {
            return Ok(());
        }
        return Err(gpui_mcp::BridgeError::new(
            gpui_mcp::ErrorCode::NotFound,
            "fixture semantic element is not focusable",
        ));
    }
    let bounds = node.bounds.ok_or_else(|| {
        gpui_mcp::BridgeError::new(
            gpui_mcp::ErrorCode::NotFound,
            "fixture semantic element has no bounds",
        )
    })?;
    let center = point(px(bounds.center().x), px(bounds.center().y));
    match action {
        FixtureAction::Hover => {
            window.dispatch_event(
                PlatformInput::MouseMove(MouseMoveEvent {
                    position: center,
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }),
                cx,
            );
        }
        FixtureAction::Click => {
            window.dispatch_event(
                PlatformInput::MouseDown(MouseDownEvent {
                    button: MouseButton::Left,
                    position: center,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }),
                cx,
            );
            window.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent {
                    button: MouseButton::Left,
                    position: center,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }),
                cx,
            );
        }
        FixtureAction::Focus => {}
    }
    window.refresh();
    Ok(())
}

async fn wait_for_content_surface(
    automation: &Automation,
    cx: &mut AsyncWindowContext,
) -> Result<()> {
    let target = fixture_content_size();
    let started = Instant::now();
    loop {
        let viewport = cx
            .update(|window, _| window.viewport_size())
            .context("inspect fixture viewport")?;
        if viewport == target {
            let completed_frame = automation.completed_frames();
            cx.update(|window, _| window.refresh())
                .context("refresh resized fixture")?;
            return wait_for_completed_frame(automation, completed_frame, cx).await;
        }
        ensure!(
            started.elapsed() < FIXTURE_READY_TIMEOUT,
            "fixture viewport remained {viewport:?}; expected {target:?} within {FIXTURE_READY_TIMEOUT:?}"
        );
        cx.background_executor().timer(FRAME_POLL_INTERVAL).await;
    }
}

async fn wait_for_completed_frame(
    automation: &Automation,
    after_frame: u64,
    cx: &AsyncWindowContext,
) -> Result<()> {
    let started = Instant::now();
    while automation.completed_frames() <= after_frame {
        ensure!(
            started.elapsed() < FIXTURE_READY_TIMEOUT,
            "fixture did not complete a root-paint frame within {FIXTURE_READY_TIMEOUT:?}"
        );
        cx.background_executor().timer(FRAME_POLL_INTERVAL).await;
    }
    Ok(())
}

fn print_ready(window_id: u32) {
    println!("READY {} {window_id}", std::process::id());
    let _ = std::io::stdout().flush();
}

/// Quit if the fixture's window fails to open. GPUI opens windows
/// asynchronously, so the failure arrives after `open_window` returns.
fn quit_unless_opened(opened: Task<Result<WindowHandle<FixtureView>>>, cx: &mut App) {
    cx.spawn(async move |cx| {
        if let Err(error) = opened.await {
            print_error(format_args!(
                "could not open visual parity fixture: {error:#}"
            ));
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

fn print_error(error: impl std::fmt::Display) {
    for line in error.to_string().lines() {
        eprintln!("{ERROR_PREFIX}{line}");
    }
}

struct CaptureRequest {
    target: gpui_mcp_capture::CaptureTarget,
    output: PathBuf,
    raw_output: Option<PathBuf>,
    width: u32,
    height: u32,
    timeout: Duration,
    settle: Duration,
}

fn capture_window(request: &CaptureRequest) -> Result<()> {
    ensure!(
        request.width > 0 && request.height > 0,
        "capture size must be non-zero"
    );
    ensure!(
        request.width <= 16_384 && request.height <= 16_384,
        "capture size exceeds 16384 pixels"
    );
    thread::sleep(request.settle);
    let started = Instant::now();
    let native = loop {
        match gpui_mcp_capture::frame(request.target, gpui_mcp_capture::CaptureOptions::default()) {
            Ok(capture) => break capture,
            Err(CaptureFailure::TargetNotFound { .. }) if started.elapsed() < request.timeout => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(error) => return Err(error).context("capture GPUI fixture window"),
        }
    };
    let image = native.image;
    if let Some(path) = &request.raw_output {
        save_png(&image, path)?;
    }
    let normalized = normalize_capture(&image, request.width, request.height, native.scale_factor)?;
    save_png(&normalized, &request.output)?;
    let scale = f64::from(normalized.width()) / f64::from(request.width);
    let reported_size = native.reported_size;
    println!(
        "CAPTURED {}x{} -> {}x{} at {scale:.2}x",
        reported_size.0,
        reported_size.1,
        normalized.width(),
        normalized.height()
    );
    Ok(())
}

// The fixed fixture dimensions are exactly representable as f32 values.
#[allow(clippy::cast_precision_loss)]
fn fixture_content_size() -> gpui::Size<gpui::Pixels> {
    size(px(VIEWPORT_WIDTH as f32), px(VIEWPORT_HEIGHT as f32))
}

// The logical dimensions and native scale are bounded before conversion.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn normalize_capture(
    image: &RgbaImage,
    width: u32,
    height: u32,
    scale_factor: f32,
) -> Result<RgbaImage> {
    ensure!(
        scale_factor.is_finite() && (0.25..=8.0).contains(&scale_factor),
        "native display scale factor {scale_factor} is invalid"
    );
    let horizontal_probe = image.height().saturating_mul(3) / 4;
    let vertical_probe = image.width() / 2;
    let left = (0..image.width())
        .find(|x| *image.get_pixel(*x, horizontal_probe) == FIXTURE_BACKGROUND)
        .unwrap_or(0);
    let right = (0..image.width())
        .rev()
        .find(|x| *image.get_pixel(*x, horizontal_probe) == FIXTURE_BACKGROUND)
        .map_or(image.width(), |x| x.saturating_add(1));
    let top = (0..image.height())
        .find(|y| *image.get_pixel(vertical_probe, *y) == FIXTURE_BACKGROUND)
        .unwrap_or(0);
    let bottom = (0..image.height())
        .rev()
        .find(|y| *image.get_pixel(vertical_probe, *y) == FIXTURE_BACKGROUND)
        .map_or(image.height(), |y| y.saturating_add(1));
    ensure!(
        right > left && bottom > top,
        "native capture contains no fixture surface"
    );
    let content_width = right - left;
    let content_height = bottom - top;
    let scaled_width = (width as f32 * scale_factor).round() as u32;
    let scaled_height = (height as f32 * scale_factor).round() as u32;
    let frame_allowance = (8.0 * scale_factor).ceil() as u32;
    ensure!(
        content_width.abs_diff(scaled_width) <= frame_allowance,
        "native client width {content_width} does not match scaled target width {scaled_width} within the frame allowance"
    );
    ensure!(
        content_height.abs_diff(scaled_height) <= frame_allowance,
        "native client surface {content_width}x{content_height} does not match scaled target {scaled_width}x{scaled_height} within the frame allowance"
    );

    let cropped = image::imageops::crop_imm(
        image,
        left,
        top,
        content_width.min(scaled_width),
        content_height.min(scaled_height),
    )
    .to_image();
    let mut normalized = RgbaImage::from_pixel(scaled_width, scaled_height, FIXTURE_BACKGROUND);
    image::imageops::replace(&mut normalized, &cropped, 0, 0);
    Ok(normalized)
}

fn save_png(image: &RgbaImage, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("create screenshot directory {}", parent.display()))?;
    }
    DynamicImage::ImageRgba8(image.clone())
        .save_with_format(path, ImageFormat::Png)
        .with_context(|| format!("write PNG {}", path.display()))
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};

    use super::{FIXTURE_BACKGROUND, normalize_capture};

    #[test]
    fn native_frame_is_trimmed_without_resampling_content() {
        let mut native = RgbaImage::from_pixel(9, 8, Rgba([0, 0, 0, 255]));
        for y in 1..7 {
            for x in 1..9 {
                native.put_pixel(x, y, FIXTURE_BACKGROUND);
            }
        }
        native.put_pixel(2, 2, Rgba([255, 0, 0, 255]));
        let result = normalize_capture(&native, 8, 6, 1.0);
        assert!(result.is_ok(), "normalization failed: {:?}", result.err());
        let Some(result) = result.ok() else {
            return;
        };
        assert_eq!(result.dimensions(), (8, 6));
        assert_eq!(*result.get_pixel(1, 1), Rgba([255, 0, 0, 255]));
    }

    #[test]
    fn high_density_capture_preserves_native_pixels() {
        let mut native = RgbaImage::from_pixel(18, 14, Rgba([0, 0, 0, 255]));
        for y in 1..13 {
            for x in 1..17 {
                native.put_pixel(x, y, FIXTURE_BACKGROUND);
            }
        }
        native.put_pixel(3, 3, Rgba([255, 0, 0, 255]));
        let result = normalize_capture(&native, 8, 6, 2.0);
        assert!(result.is_ok(), "normalization failed: {:?}", result.err());
        let Some(result) = result.ok() else {
            return;
        };
        assert_eq!(result.dimensions(), (16, 12));
        assert_eq!(*result.get_pixel(2, 2), Rgba([255, 0, 0, 255]));
    }

    #[test]
    fn native_scale_preserves_target_size_when_one_edge_pixel_is_framed() {
        let mut native = RgbaImage::from_pixel(10, 8, Rgba([0, 0, 0, 255]));
        for y in 1..7 {
            for x in 1..9 {
                native.put_pixel(x, y, FIXTURE_BACKGROUND);
            }
        }
        native.put_pixel(2, 2, Rgba([255, 0, 0, 255]));
        native.put_pixel(8, 6, Rgba([0, 0, 0, 255]));

        let result = normalize_capture(&native, 8, 6, 1.0);
        assert!(result.is_ok(), "normalization failed: {:?}", result.err());
        let Some(result) = result.ok() else {
            return;
        };
        assert_eq!(result.dimensions(), (8, 6));
        assert_eq!(*result.get_pixel(1, 1), Rgba([255, 0, 0, 255]));
    }
}
