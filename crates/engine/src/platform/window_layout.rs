//! Physical-pixel, DPI-independent startup placement for Windows desktop testing.
use winit::dpi::{PhysicalPosition, PhysicalSize};

/// Physical monitor coordinates. Deliberately independent from DPI scale factor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonitorRect {
    pub origin: PhysicalPosition<i32>,
    pub size: PhysicalSize<u32>,
}

/// Compute top-centered *outer* window coordinates in physical desktop pixels.
///
/// Windows at 125% scale uses 1.25 logical-to-physical conversion. The desired
/// client resolution is already physical pixels, so it must not be scaled again.
pub fn top_centered(monitor: MonitorRect, outer: PhysicalSize<u32>) -> PhysicalPosition<i32> {
    let dx = (i64::from(monitor.size.width) - i64::from(outer.width)) / 2;
    PhysicalPosition::new(
        monitor
            .origin
            .x
            .saturating_add(dx.clamp(i32::MIN as i64, i32::MAX as i64) as i32),
        monitor.origin.y,
    )
}

/// Return the exact physical size of the WGPU render surface, not a logical size.
pub const fn client_size(width: u32, height: u32) -> PhysicalSize<u32> {
    PhysicalSize::new(width, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolution_never_scales_to_1600_at_125_percent() {
        let intended = client_size(1280, 720);
        assert_eq!(intended, PhysicalSize::new(1280, 720));
        let monitor = MonitorRect {
            origin: PhysicalPosition::new(0, 0),
            size: PhysicalSize::new(1920, 1080),
        };
        let outer = PhysicalSize::new(1300, 760);
        assert_eq!(top_centered(monitor, outer), PhysicalPosition::new(310, 0));
    }
    #[test]
    fn secondary_monitor_top_centering_uses_desktop_origin() {
        let monitor = MonitorRect {
            origin: PhysicalPosition::new(-2560, 80),
            size: PhysicalSize::new(2560, 1440),
        };
        assert_eq!(
            top_centered(monitor, PhysicalSize::new(1300, 760)),
            PhysicalPosition::new(-1930, 80)
        );
    }
}
