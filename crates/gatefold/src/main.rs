//! Gatefold command-line entry point.
//!
//! The Gatefold program: `serve`, plus commands to inspect and test the panel
//! and the photo pipeline.

mod accounts;
mod auth;
mod photos;
mod scene;
mod server;
mod store;
mod update;

use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use gatefold_panel::{IndexedFrame, Panel, PanelProfile, RefreshSpeed, Simulator};
use gatefold_render::{Dither, Fit, Orientation};

#[derive(Parser)]
#[command(
    name = "gatefold",
    version,
    about = "Colour e-paper photo frame and now-playing display"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run Gatefold: the web API, the slideshow and the panel.
    Serve {
        /// The data directory (settings and photos).
        #[arg(long, default_value = "/var/lib/gatefold")]
        data: PathBuf,
        /// The address for the web UI and the API. The default accepts
        /// connections from the local network.
        #[arg(long, default_value = "0.0.0.0:8080")]
        listen: SocketAddr,
        /// Write each frame to this PNG file instead of using the panel.
        #[arg(long)]
        simulator: Option<PathBuf>,
        /// With --simulator: wait for the expected refresh time of the panel.
        #[arg(long, requires = "simulator")]
        realistic_timing: bool,
        /// The panel model. The default is the panel that the HAT EEPROM
        /// names, or with --simulator the 13.3" panel. `gatefold panel list`
        /// shows the models.
        #[arg(long, value_name = "MODEL")]
        panel: Option<String>,
    },
    /// Inspect and test the panel.
    Panel {
        #[command(subcommand)]
        command: PanelCommand,
    },
    /// Test the photo pipeline.
    Photo {
        #[command(subcommand)]
        command: PhotoCommand,
    },
    /// Find and install releases.
    Update {
        #[command(subcommand)]
        command: UpdateCommand,
    },
}

#[derive(Subcommand)]
enum UpdateCommand {
    /// Show the latest release on GitHub.
    Check,
    /// Download a release and check its signature. Install nothing.
    Fetch {
        /// For example 1.1.0.
        version: String,
        /// An empty folder for the files.
        #[arg(long)]
        dir: PathBuf,
    },
    /// Install the release that the web UI staged. gatefold-update.service
    /// runs this as root. It does nothing when there is no request.
    Apply {
        /// The data directory of the service.
        #[arg(long, default_value = "/var/lib/gatefold")]
        data: PathBuf,
        /// A URL that answers 200 when the service runs.
        #[arg(long, default_value = "http://127.0.0.1:8080/api/v1/auth")]
        health: String,
        /// The folder for the previous binary. Only root can write it.
        #[arg(long, default_value = "/usr/local/lib/gatefold")]
        lib: PathBuf,
    },
}

#[derive(Subcommand)]
enum PhotoCommand {
    /// Decode, fit and dither one photo, then show it.
    Show {
        /// A JPEG, PNG or WebP file.
        file: PathBuf,
        #[arg(long, value_enum, default_value_t = OrientationArg::Landscape)]
        orientation: OrientationArg,
        /// `cover` fills the screen and crops. `contain` shows all of the photo
        /// on white.
        #[arg(long, value_enum, default_value_t = FitArg::Cover)]
        fit: FitArg,
        /// Focus point for `cover`, as X,Y from 0 to 1.
        #[arg(long, default_value = "0.5,0.5", value_parser = parse_focus)]
        focus: (f32, f32),
        #[arg(long, value_enum, default_value_t = DitherArg::Pimoroni)]
        dither: DitherArg,
        /// Make the shadows lighter before the dither: 0 (no change) to 1.
        #[arg(long, default_value_t = 0.0)]
        shadow_lift: f32,
        #[arg(long, default_value = "normal", value_parser = parse_speed)]
        speed: RefreshSpeed,
        /// Write a PNG to this file instead of using the panel.
        #[arg(long)]
        simulator: Option<PathBuf>,
        /// The panel model. The default is the panel that the HAT EEPROM
        /// names, or with --simulator the 13.3" panel. `gatefold panel list`
        /// shows the models.
        #[arg(long, value_name = "MODEL")]
        panel: Option<String>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum OrientationArg {
    Landscape,
    Portrait,
}

#[derive(Clone, Copy, ValueEnum)]
enum FitArg {
    Cover,
    Contain,
}

#[derive(Clone, Copy, ValueEnum)]
enum DitherArg {
    /// Gatefold's Floyd–Steinberg in linear light.
    FloydSteinberg,
    Atkinson,
    /// Pimoroni's `inky` method (Pillow's Floyd–Steinberg in sRGB).
    Pimoroni,
    Nearest,
}

fn parse_focus(s: &str) -> Result<(f32, f32), String> {
    let (x, y) = s.split_once(',').ok_or("use X,Y, for example 0.5,0.3")?;
    let x: f32 = x.trim().parse().map_err(|_| "X is not a number")?;
    let y: f32 = y.trim().parse().map_err(|_| "Y is not a number")?;
    if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
        return Err("X and Y must be from 0 to 1".into());
    }
    Ok((x, y))
}

#[derive(Subcommand)]
enum PanelCommand {
    /// Read the HAT EEPROM and show the selected profile.
    Info {
        /// I²C bus of the HAT EEPROM.
        #[arg(long, default_value = "/dev/i2c-1")]
        i2c: String,
    },
    /// Show the panel models that Gatefold supports.
    List,
    /// Show a test pattern and report the refresh times.
    Test {
        #[arg(long, value_enum, default_value_t = Pattern::Bands)]
        pattern: Pattern,
        #[arg(long, default_value = "fast", value_parser = parse_speed)]
        speed: RefreshSpeed,
        /// Write a PNG to this file instead of using the panel.
        #[arg(long)]
        simulator: Option<PathBuf>,
        /// The panel model. The default is the panel that the HAT EEPROM
        /// names, or with --simulator the 13.3" panel. `gatefold panel list`
        /// shows the models.
        #[arg(long, value_name = "MODEL")]
        panel: Option<String>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Pattern {
    /// One vertical band for each colour of the panel, with a white square
    /// in the top-left corner and a red square in the bottom-right corner.
    Bands,
    /// The pattern used by the driver transcript test.
    Reference,
    /// All white. Use this to clear the panel.
    White,
}

fn parse_speed(s: &str) -> Result<RefreshSpeed, String> {
    s.parse()
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Update {
            command: UpdateCommand::Check,
        } => {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let release = runtime.block_on(async {
                let client = gatefold_providers::http_client()?;
                update::latest(&client).await
            })?;
            let current = update::Version::current();
            let latest = update::Version::parse(&release.version);
            println!("installed: {current}");
            println!("latest:    {} ({})", release.version, release.url);
            if latest > Some(current) {
                println!("An update is available.");
            }
            Ok(())
        }
        Command::Update {
            command: UpdateCommand::Fetch { version, dir },
        } => {
            let version = update::Version::parse(&version)
                .ok_or_else(|| anyhow::anyhow!("{version} is not a version"))?;
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let build = runtime.block_on(async {
                let client = gatefold_providers::http_client()?;
                update::stage(&client, &dir, version).await
            })?;
            let staged = update::Paths::new(&dir).staged();
            println!(
                "{} {} ({}): signature and SHA-256 OK, in {}",
                build.tag,
                build.platform,
                &build.source_commit[..build.source_commit.len().min(12)],
                staged.display()
            );
            Ok(())
        }
        Command::Update {
            command: UpdateCommand::Apply { data, health, lib },
        } => {
            let binary = std::env::current_exe()?.canonicalize()?;
            let install = update::Install { binary, lib };
            let system = update::Systemd {
                health,
                wait: std::time::Duration::from_secs(180),
            };
            match update::apply(&data, &install, &update::release_key(), &system) {
                Ok(()) => Ok(()),
                Err(e) => {
                    eprintln!("update: {e:#}");
                    std::process::exit(1)
                }
            }
        }
        Command::Serve {
            data,
            listen,
            simulator,
            realistic_timing,
            panel,
        } => {
            tracing_subscriber::fmt()
                .with_env_filter(
                    tracing_subscriber::EnvFilter::try_from_default_env()
                        .unwrap_or_else(|_| "info".into()),
                )
                .init();
            let buttons = simulator.is_none();
            let panel: Box<dyn Panel> = match simulator {
                Some(path) => {
                    let mut sim = Simulator::new(select_profile(panel.as_deref(), true)?, path);
                    sim.realistic_timing = realistic_timing;
                    Box::new(sim)
                }
                None => open_panel(None, panel.as_deref())?,
            };
            tracing::info!("panel: {}", panel.profile().name);
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()?;
            runtime.block_on(server::serve(
                server::ServeOptions {
                    data,
                    listen,
                    buttons,
                },
                panel,
            ))
        }
        Command::Panel {
            command: PanelCommand::Info { i2c },
        } => panel_info(&i2c),
        Command::Panel {
            command: PanelCommand::List,
        } => {
            panel_list();
            Ok(())
        }
        Command::Panel {
            command:
                PanelCommand::Test {
                    pattern,
                    speed,
                    simulator,
                    panel,
                },
        } => panel_test(pattern, speed, simulator, panel.as_deref()),
        Command::Photo {
            command:
                PhotoCommand::Show {
                    file,
                    orientation,
                    fit,
                    focus,
                    dither,
                    shadow_lift,
                    speed,
                    simulator,
                    panel,
                },
        } => {
            let orientation = match orientation {
                OrientationArg::Landscape => Orientation::Landscape,
                OrientationArg::Portrait => Orientation::Portrait,
            };
            let fit = match fit {
                FitArg::Cover => Fit::Cover { focus },
                FitArg::Contain => Fit::Contain {
                    background: [255, 255, 255],
                },
            };
            let dither = match dither {
                DitherArg::FloydSteinberg => Dither::FloydSteinberg,
                DitherArg::Atkinson => Dither::Atkinson,
                DitherArg::Pimoroni => Dither::Pimoroni,
                DitherArg::Nearest => Dither::Nearest,
            };
            photo_show(
                &file,
                orientation,
                fit,
                dither,
                shadow_lift,
                speed,
                open_panel(simulator, panel.as_deref())?,
            )
        }
    }
}

fn photo_show(
    file: &std::path::Path,
    orientation: Orientation,
    fit: Fit,
    dither: Dither,
    shadow_lift: f32,
    speed: RefreshSpeed,
    mut panel: Box<dyn Panel>,
) -> Result<()> {
    let profile = panel.profile().clone();
    let bytes = std::fs::read(file).with_context(|| format!("reading {}", file.display()))?;
    let started = std::time::Instant::now();
    let mut image = gatefold_render::prepare(&bytes, &profile)?;
    gatefold_render::tone::lift_shadows(&mut image, shadow_lift);
    let frame = gatefold_render::render_view(&image, &profile, orientation, fit, dither);
    println!("render {:.2} s", started.elapsed().as_secs_f32());
    drop(bytes);
    forget_panel_frame();
    let stats = panel.show(&frame, speed)?;
    println!(
        "setup {:.2} s, transfer {:.2} s, refresh {:.2} s, total {:.2} s",
        stats.setup.as_secs_f32(),
        stats.transfer.as_secs_f32(),
        stats.refresh.as_secs_f32(),
        stats.total.as_secs_f32()
    );
    for w in &stats.warnings {
        println!("warning: {w}");
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn panel_info(i2c: &str) -> Result<()> {
    let e = gatefold_panel::eeprom::read(i2c)
        .with_context(|| format!("reading the HAT EEPROM on {i2c}"))?;
    println!(
        "EEPROM:   {}×{}, colour {}, PCB {}, written {}",
        e.width, e.height, e.colour, e.pcb_variant, e.write_time
    );
    println!("variant:  {} ({})", e.display_variant, e.variant_name());
    match PanelProfile::for_display_variant(e.display_variant) {
        Some(p) => {
            println!("profile:  {} [{}]", p.name, p.id);
            println!(
                "size:     {} × {}, {} colours",
                p.width,
                p.height,
                p.palette.len()
            );
            let b = p.buttons;
            println!("buttons:  A={} B={} C={} D={} (BCM)", b.a, b.b, b.c, b.d);
            for s in p.speeds() {
                let t = p.refresh_times(s);
                println!(
                    "speed:    {:<6} ~{:.1} s warm, ~{:.1} s cold (idle > {} s)",
                    s.name(),
                    t.warm.as_secs_f32(),
                    t.cold.as_secs_f32(),
                    p.warm_window.as_secs()
                );
            }
        }
        None => println!("profile:  none. Gatefold does not support this panel yet."),
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn panel_info(_i2c: &str) -> Result<()> {
    anyhow::bail!("reading the EEPROM needs Linux")
}

fn panel_list() {
    for p in PanelProfile::all() {
        println!(
            "{:<30} {} ({} × {}, {} colours)",
            p.id,
            p.name,
            p.width,
            p.height,
            p.palette.len()
        );
    }
}

fn panel_test(
    pattern: Pattern,
    speed: RefreshSpeed,
    simulator: Option<PathBuf>,
    model: Option<&str>,
) -> Result<()> {
    let mut panel = open_panel(simulator, model)?;
    let profile = panel.profile().clone();
    let colours = profile.colours();
    let frame = match pattern {
        Pattern::Bands => IndexedFrame::colour_bands(profile.width, profile.height, &colours),
        Pattern::Reference => {
            IndexedFrame::reference_pattern(profile.width, profile.height, &colours)
        }
        Pattern::White => {
            IndexedFrame::filled(profile.width, profile.height, gatefold_panel::Colour::White)
        }
    };
    if profile.speeds().len() > 1 {
        println!(
            "{}: showing the {} pattern at {} speed",
            profile.name,
            pattern_name(pattern),
            speed.name()
        );
    } else {
        println!(
            "{}: showing the {} pattern (the panel has one speed)",
            profile.name,
            pattern_name(pattern)
        );
    }
    forget_panel_frame();
    let stats = panel.show(&frame, speed)?;
    println!(
        "setup {:.2} s, transfer {:.2} s, refresh {:.2} s, total {:.2} s",
        stats.setup.as_secs_f32(),
        stats.transfer.as_secs_f32(),
        stats.refresh.as_secs_f32(),
        stats.total.as_secs_f32()
    );
    for w in &stats.warnings {
        println!("warning: {w}");
    }
    Ok(())
}

fn pattern_name(p: Pattern) -> &'static str {
    match p {
        Pattern::Bands => "bands",
        Pattern::Reference => "reference",
        Pattern::White => "white",
    }
}

/// The profile for `--panel MODEL`. With no model: the 13.3" panel for the
/// simulator, and the panel that the HAT EEPROM names for hardware.
fn select_profile(model: Option<&str>, simulator: bool) -> Result<PanelProfile> {
    match model {
        Some(id) => PanelProfile::by_id(id).with_context(|| {
            let ids: Vec<&str> = PanelProfile::all().iter().map(|p| p.id).collect();
            format!("unknown panel model '{id}'. Use one of: {}", ids.join(", "))
        }),
        None if simulator => Ok(PanelProfile::inky_impression_13()),
        None => detect_profile(),
    }
}

/// The simulator, or the driver for the panel on this computer.
fn open_panel(simulator: Option<PathBuf>, model: Option<&str>) -> Result<Box<dyn Panel>> {
    let profile = select_profile(model, simulator.is_some())?;
    match simulator {
        Some(path) => Ok(Box::new(Simulator::new(profile, path))),
        None => open_hardware(profile),
    }
}

/// Read the HAT EEPROM and select the profile.
#[cfg(target_os = "linux")]
fn detect_profile() -> Result<PanelProfile> {
    let e = gatefold_panel::eeprom::read("/dev/i2c-1").context("reading the HAT EEPROM")?;
    let profile = PanelProfile::for_display_variant(e.display_variant).with_context(|| {
        format!(
            "Gatefold does not support this panel ({}, variant {})",
            e.variant_name(),
            e.display_variant
        )
    })?;
    tracing::info!(variant = e.display_variant, "detected {}", profile.name);
    Ok(profile)
}

#[cfg(not(target_os = "linux"))]
fn detect_profile() -> Result<PanelProfile> {
    anyhow::bail!("the panel driver needs Linux. Use --simulator FILE.png")
}

#[cfg(target_os = "linux")]
fn open_hardware(profile: PanelProfile) -> Result<Box<dyn Panel>> {
    gatefold_panel::open(profile).context("opening the panel GPIO and SPI")
}

#[cfg(not(target_os = "linux"))]
fn open_hardware(_profile: PanelProfile) -> Result<Box<dyn Panel>> {
    anyhow::bail!("the panel driver needs Linux. Use --simulator FILE.png")
}

/// A test command changes the panel. The service then must not trust the
/// hash of the frame that it drew before.
fn forget_panel_frame() {
    let _ =
        std::fs::remove_file(std::path::Path::new("/var/lib/gatefold").join(server::PANEL_FRAME));
}
