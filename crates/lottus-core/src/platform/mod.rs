//! Conditional compilation boundary selecting Windows dev or Linux production backends.

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
compile_error!("LottusOS supports only Windows (development host) and Linux (production target).");

use crate::error::CoreResult;
use crate::traits::PlatformContext;

/// Concrete platform context type compiled for the active target operating system.
#[cfg(target_os = "windows")]
pub type ActivePlatform = windows::WindowsPlatform;

/// Concrete platform context type compiled for the active target operating system.
#[cfg(target_os = "linux")]
pub type ActivePlatform = linux::LinuxPlatform;

/// Creates the concrete [`ActivePlatform`] for the host operating system.
pub fn active_platform() -> CoreResult<ActivePlatform> {
    ActivePlatform::detect()
}

/// Creates a trait-object [`PlatformContext`] suitable for dependency injection across crates.
pub fn active_platform_boxed() -> CoreResult<Box<dyn PlatformContext>> {
    Ok(Box::new(active_platform()?))
}
