//! Cross-platform IPC endpoint resolution aligned with `lottus_core::LottusPaths`.

use std::sync::atomic::{AtomicU64, Ordering};

use lottus_core::LottusPaths;

static TEST_ENDPOINT_SEQ: AtomicU64 = AtomicU64::new(1);

/// Returns the canonical local IPC endpoint from [`LottusPaths::detect`].
///
/// - Windows: `\\.\pipe\lottusd`
/// - Linux: `<XDG_RUNTIME_DIR>/lottusd.sock` (or `/tmp/lottusd.sock`)
pub fn default_ipc_endpoint() -> String {
    if let Ok(paths) = LottusPaths::detect() {
        return paths.ipc_endpoint;
    }

    #[cfg(target_os = "windows")]
    {
        r"\\.\pipe\lottusd".to_owned()
    }

    #[cfg(target_os = "linux")]
    {
        "/tmp/lottusd.sock".to_owned()
    }
}

/// Resolves an explicit CLI `--endpoint` override or falls back to [`default_ipc_endpoint`].
pub fn resolve_endpoint(override_endpoint: Option<&str>) -> String {
    override_endpoint
        .map(str::trim)
        .filter(|ep| !ep.is_empty())
        .map_or_else(default_ipc_endpoint, str::to_owned)
}

/// Generates a collision-free local IPC endpoint for parallel automated tests.
///
/// - Windows: unique Named Pipe `\\.\pipe\lottusd-test-<pid>-<seq>-<tag>`
/// - Linux: unique Unix Socket inside `std::env::temp_dir()`
pub fn unique_test_endpoint(tag: &str) -> String {
    let pid = std::process::id();
    let seq = TEST_ENDPOINT_SEQ.fetch_add(1, Ordering::Relaxed);
    let clean_tag: String = tag
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();

    #[cfg(target_os = "windows")]
    {
        format!(r"\\.\pipe\lottusd-test-{pid}-{seq}-{clean_tag}")
    }

    #[cfg(target_os = "linux")]
    {
        std::env::temp_dir()
            .join(format!("lottusd-test-{pid}-{seq}-{clean_tag}.sock"))
            .to_string_lossy()
            .into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_endpoint_matches_lottus_paths_and_supports_override() {
        let paths = LottusPaths::detect().expect("host LottusPaths must resolve");
        assert_eq!(default_ipc_endpoint(), paths.ipc_endpoint);
        assert_eq!(
            resolve_endpoint(Some("  custom-endpoint  ")),
            "custom-endpoint"
        );
        assert_eq!(resolve_endpoint(Some("   ")), paths.ipc_endpoint);
        assert_eq!(resolve_endpoint(None), paths.ipc_endpoint);

        let a = unique_test_endpoint("ping");
        let b = unique_test_endpoint("ping");
        assert_ne!(a, b);
    }
}
