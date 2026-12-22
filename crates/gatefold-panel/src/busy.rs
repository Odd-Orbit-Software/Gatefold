//! Busy-line waits for the drivers of the panels that the project cannot
//! test: the AC073TC1A, the E640 and the E673.
//!
//! Pimoroni's drivers read the busy line one time, immediately after a
//! command. If the panel does not hold the line low at that moment, they
//! sleep for a fixed time. On the 5.7" panel (UC8159), the line goes low
//! about 15 ms after a command, so that read always comes too early.
//!
//! These waits follow the busy line when the panel uses it. When the panel
//! does not pull the line low, they wait for the fixed time of Pimoroni's
//! driver. So a wait is never shorter than the panel needs, and never
//! longer than the wait of Pimoroni's driver.
//!
//! The time is the sum of the sleeps, so a [`Hal`] that does not block
//! still stops.

use std::time::Duration;

use crate::PanelError;
use crate::hal::Hal;

/// Poll interval while the driver waits for the panel to pull busy low.
pub(crate) const ASSERT_POLL: Duration = Duration::from_millis(2);
/// Poll interval while the panel is busy.
pub(crate) const BUSY_POLL: Duration = Duration::from_millis(10);
/// The longest time that the driver looks for the start of a busy pulse.
const ASSERT_WINDOW: Duration = Duration::from_secs(1);
/// The limit for a refresh that holds the busy line low.
pub(crate) const REFRESH_TIMEOUT: Duration = Duration::from_secs(60);

/// Wait for the panel to pull the busy line low. Returns `false` if it did
/// not do so within `window`.
fn wait_asserted<H: Hal>(hal: &mut H, window: Duration) -> Result<bool, PanelError> {
    let mut waited = Duration::ZERO;
    while !hal.busy()? {
        if waited >= window {
            return Ok(false);
        }
        hal.sleep(ASSERT_POLL);
        waited += ASSERT_POLL;
    }
    Ok(true)
}

/// Wait while the panel holds the busy line low. Returns `false` on a
/// timeout.
fn wait_released<H: Hal>(hal: &mut H, timeout: Duration) -> Result<bool, PanelError> {
    let mut waited = Duration::ZERO;
    while hal.busy()? {
        if waited >= timeout {
            return Ok(false);
        }
        hal.sleep(BUSY_POLL);
        waited += BUSY_POLL;
    }
    Ok(true)
}

/// A short wait: after the reset, after PON and after POF. `fixed` is the
/// time that Pimoroni's driver sleeps there (1 s or less).
pub(crate) fn settle<H: Hal>(
    hal: &mut H,
    fixed: Duration,
    what: &str,
    warnings: &mut Vec<String>,
) -> Result<(), PanelError> {
    if wait_asserted(hal, fixed)? && !wait_released(hal, Duration::from_secs(2))? {
        warnings.push(format!("the panel was busy for more than 2 s after {what}"));
    }
    Ok(())
}

/// The wait for a refresh, after DRF. `fixed` is the time that Pimoroni's
/// driver sleeps there. The driver must not send POF during a refresh.
pub(crate) fn refresh<H: Hal>(
    hal: &mut H,
    fixed: Duration,
    warnings: &mut Vec<String>,
) -> Result<(), PanelError> {
    if wait_asserted(hal, ASSERT_WINDOW)? {
        if !wait_released(hal, REFRESH_TIMEOUT)? {
            warnings.push(format!(
                "refresh timed out after {:.0} s",
                REFRESH_TIMEOUT.as_secs_f32()
            ));
        }
    } else {
        // The panel did not show that it is busy. Wait as long as
        // Pimoroni's driver waits.
        hal.sleep(fixed.saturating_sub(ASSERT_WINDOW));
        warnings.push(format!(
            "the panel did not go busy after DRF: the driver waited {:.0} s",
            fixed.as_secs_f32()
        ));
    }
    Ok(())
}
