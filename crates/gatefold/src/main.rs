//! Gatefold command-line entry point.
//!
//! Milestone 1 commands only: inspect and test the panel. `serve` comes later.

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use gatefold_panel::{IndexedFrame, Panel, PanelProfile, RefreshSpeed, Simulator};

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
    /// Inspect and test the panel.
    Panel {
        #[command(subcommand)]
        command: PanelCommand,
    },
}

#[derive(Subcommand)]
enum PanelCommand {
    /// Read the HAT EEPROM and show the selected profile.
    Info {
        /// I²C bus of the HAT EEPROM.
        #[arg(long, default_value = "/dev/i2c-1")]
        i2c: String,
    },
    /// Show a test pattern and report the refresh times.
    Test {
        #[arg(long, value_enum, default_value_t = Pattern::Bands)]
        pattern: Pattern,
        #[arg(long, default_value = "fast", value_parser = parse_speed)]
        speed: RefreshSpeed,
        /// Write a PNG to this file instead of using the panel.
        #[arg(long)]
        simulator: Option<PathBuf>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Pattern {
    /// Six vertical colour bands.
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
        Command::Panel {
            command: PanelCommand::Info { i2c },
        } => panel_info(&i2c),
        Command::Panel {
            command:
                PanelCommand::Test {
                    pattern,
                    speed,
                    simulator,
                },
        } => panel_test(pattern, speed, simulator),
    }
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
            let b = p.buttons;
            println!("buttons:  A={} B={} C={} D={} (BCM)", b.a, b.b, b.c, b.d);
            for s in RefreshSpeed::ALL {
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

fn panel_test(pattern: Pattern, speed: RefreshSpeed, simulator: Option<PathBuf>) -> Result<()> {
    let profile = PanelProfile::inky_impression_13();
    let frame = match pattern {
        Pattern::Bands => IndexedFrame::colour_bands(profile.width, profile.height),
        Pattern::Reference => IndexedFrame::reference_pattern(profile.width, profile.height),
        Pattern::White => {
            IndexedFrame::filled(profile.width, profile.height, gatefold_panel::Colour::White)
        }
    };
    let mut panel: Box<dyn Panel> = match simulator {
        Some(path) => Box::new(Simulator::new(profile, path)),
        None => open_hardware()?,
    };
    println!(
        "showing the {} pattern at {} speed",
        pattern_name(pattern),
        speed.name()
    );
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

#[cfg(target_os = "linux")]
fn open_hardware() -> Result<Box<dyn Panel>> {
    use gatefold_panel::hal::{LinuxHal, Wiring};
    let hal = LinuxHal::open(Wiring::default()).context("opening the panel GPIO and SPI")?;
    Ok(Box::new(gatefold_panel::El133uf1::new(hal)))
}

#[cfg(not(target_os = "linux"))]
fn open_hardware() -> Result<Box<dyn Panel>> {
    anyhow::bail!("the panel driver needs Linux. Use --simulator FILE.png")
}
