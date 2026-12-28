//! Cross-platform Arch Linux (`pacman`/`paru`) and `Flatpak` command builder & output parsers
//! for `LottusStore` (`#![forbid(unsafe_code)]`).
//!
//! Compiled on both Windows and Linux so command generation, `db.lck` checks, and `flatpak list`
//! parsers are unit-tested deterministically on every platform.

use lottus_core::{PackageSource, PacmanLocalPackage, validate_package_id};

use crate::dedup::canonical_app_key;
use crate::error::{StoreError, StoreResult};
use crate::model::{AppCategory, InstallState, PackageAction, SourcePackage};

/// Structured Linux package command ready to spawn via `tokio::process::Command`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinuxPackageCommand {
    /// Executable program (`pkexec`, `pacman`, `paru`, or `flatpak`).
    pub program: String,
    /// Ordered CLI arguments.
    pub args: Vec<String>,
    /// Whether this command mutates the Arch `pacman` database (requiring `db.lck` check).
    pub requires_pacman_lock_check: bool,
}

/// Builds a validated `pacman` / `paru` / `flatpak` command (with `pkexec` when non-root).
pub fn build_linux_package_command(
    action: PackageAction,
    package_id: &str,
    source: PackageSource,
    is_root: bool,
) -> StoreResult<LinuxPackageCommand> {
    let clean_id =
        validate_package_id(package_id).map_err(|err| StoreError::Backend(err.to_string()))?;

    let (base_program, base_args, needs_pacman_lock): (&str, Vec<String>, bool) =
        match (source, action) {
            (PackageSource::Flatpak, PackageAction::Install) => (
                "flatpak",
                vec![
                    "install".to_owned(),
                    "-y".to_owned(),
                    "flathub".to_owned(),
                    clean_id.to_owned(),
                ],
                false,
            ),
            (PackageSource::Flatpak, PackageAction::Remove) => (
                "flatpak",
                vec!["uninstall".to_owned(), "-y".to_owned(), clean_id.to_owned()],
                false,
            ),
            (PackageSource::Flatpak, PackageAction::Update) => (
                "flatpak",
                vec!["update".to_owned(), "-y".to_owned(), clean_id.to_owned()],
                false,
            ),
            (PackageSource::Aur, PackageAction::Install) => (
                "paru",
                vec![
                    "-S".to_owned(),
                    "--noconfirm".to_owned(),
                    clean_id.to_owned(),
                ],
                true,
            ),
            (PackageSource::Aur, PackageAction::Update) => (
                "paru",
                vec![
                    "-Syu".to_owned(),
                    "--noconfirm".to_owned(),
                    clean_id.to_owned(),
                ],
                true,
            ),
            (_, PackageAction::Install) => (
                "pacman",
                vec![
                    "-S".to_owned(),
                    "--noconfirm".to_owned(),
                    clean_id.to_owned(),
                ],
                true,
            ),
            (_, PackageAction::Remove) => (
                "pacman",
                vec![
                    "-Rns".to_owned(),
                    "--noconfirm".to_owned(),
                    clean_id.to_owned(),
                ],
                true,
            ),
            (_, PackageAction::Update) => (
                "pacman",
                vec!["-Syu".to_owned(), "--noconfirm".to_owned()],
                true,
            ),
        };

    if base_program == "pacman" && !is_root {
        let mut elevated = Vec::with_capacity(base_args.len() + 1);
        elevated.push(base_program.to_owned());
        elevated.extend(base_args);
        return Ok(LinuxPackageCommand {
            program: "pkexec".to_owned(),
            args: elevated,
            requires_pacman_lock_check: needs_pacman_lock,
        });
    }

    Ok(LinuxPackageCommand {
        program: base_program.to_owned(),
        args: base_args,
        requires_pacman_lock_check: needs_pacman_lock,
    })
}

/// Converts a real Arch `/var/lib/pacman/local/*/desc` entry into a [`SourcePackage`] for SQLite sync.
pub fn pacman_local_to_source_package(pkg: &PacmanLocalPackage) -> SourcePackage {
    let summary = if pkg.description.is_empty() {
        format!("Pacote Arch Linux instalado ({})", pkg.name)
    } else {
        pkg.description.clone()
    };
    let category = AppCategory::infer(&[], &pkg.name, &summary);
    SourcePackage {
        package_id: pkg.name.clone(),
        source: PackageSource::PacmanOfficial,
        canonical_key: canonical_app_key(&pkg.name, &pkg.name),
        name: pkg.name.clone(),
        summary,
        category,
        version: pkg.version.clone(),
        installed_version: Some(pkg.version.clone()),
        developer: "Arch Linux".to_owned(),
        verified: true,
        featured: false,
        install_state: InstallState::Installed,
    }
}

/// Parses tab-separated output of `flatpak list --app --columns=application,name,version,description`.
pub fn parse_flatpak_list_tsv(stdout: &str) -> Vec<SourcePackage> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        let mut cols = line.split('\t');
        let Some(app_id) = cols.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let name = cols
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(app_id);
        let version = cols
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("flatpak");
        let summary = cols
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Aplicativo Flatpak instalado via Flathub");

        let category = AppCategory::infer(&[], name, summary);
        out.push(SourcePackage {
            package_id: app_id.to_owned(),
            source: PackageSource::Flatpak,
            canonical_key: canonical_app_key(app_id, name),
            name: name.to_owned(),
            summary: summary.to_owned(),
            category,
            version: version.to_owned(),
            installed_version: Some(version.to_owned()),
            developer: "Flathub".to_owned(),
            verified: true,
            featured: false,
            install_state: InstallState::Installed,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_command_builder_uses_pkexec_for_non_root_pacman_and_direct_for_flatpak_and_paru() {
        let non_root_pac = build_linux_package_command(
            PackageAction::Install,
            "firefox",
            PackageSource::PacmanOfficial,
            false,
        )
        .expect("non-root pacman command");
        assert_eq!(non_root_pac.program, "pkexec");
        assert_eq!(
            non_root_pac.args,
            vec!["pacman", "-S", "--noconfirm", "firefox"]
        );
        assert!(non_root_pac.requires_pacman_lock_check);

        let root_remove = build_linux_package_command(
            PackageAction::Remove,
            "firefox",
            PackageSource::PacmanOfficial,
            true,
        )
        .expect("root pacman remove");
        assert_eq!(root_remove.program, "pacman");
        assert_eq!(root_remove.args, vec!["-Rns", "--noconfirm", "firefox"]);

        let flatpak_install = build_linux_package_command(
            PackageAction::Install,
            "com.obsproject.Studio",
            PackageSource::Flatpak,
            false,
        )
        .expect("flatpak install");
        assert_eq!(flatpak_install.program, "flatpak");
        assert_eq!(
            flatpak_install.args,
            vec!["install", "-y", "flathub", "com.obsproject.Studio"]
        );
        assert!(!flatpak_install.requires_pacman_lock_check);

        let aur_install = build_linux_package_command(
            PackageAction::Install,
            "vesktop-bin",
            PackageSource::Aur,
            false,
        )
        .expect("paru install");
        assert_eq!(aur_install.program, "paru");
        assert_eq!(aur_install.args, vec!["-S", "--noconfirm", "vesktop-bin"]);
    }

    #[test]
    fn flatpak_tsv_parser_maps_installed_apps_cleanly() {
        let tsv = "com.obsproject.Studio\tOBS Studio\t31.0.1\tFree and open source video recording\n\
                   org.mozilla.firefox\tFirefox\t134.0\tFast web browser\n";
        let apps = parse_flatpak_list_tsv(tsv);
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].package_id, "com.obsproject.Studio");
        assert_eq!(apps[0].source, PackageSource::Flatpak);
        assert!(apps[0].is_installed());
        assert_eq!(apps[1].canonical_key, "firefox");
    }
}
