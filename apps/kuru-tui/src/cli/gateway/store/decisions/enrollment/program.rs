//! Register an installed name that will continue to select a replacement.
//! Never use the Linux self-launch handle, a shell command or a PATH search.
use super::*;
#[cfg(unix)]
use kuru_delivery::ownership::{Manager, OwnershipEnv, resolved_manager};
use std::fs::File;
#[cfg(unix)]
use std::path::Path;

pub(super) fn installed() -> Result<PathBuf> {
    let image = File::open(kuru_platform::running_executable()?)?;
    let program = std::env::current_exe()?;
    #[cfg(unix)]
    let program = stable(&program.canonicalize()?, &OwnershipEnv::capture())?;
    ensure!(
        program.is_absolute()
            && regular_file_info(&File::open(&program)?)?.identity
                == regular_file_info(&image)?.identity,
        "installed executable changed. Restart Kuru and review again"
    );
    Ok(program)
}

#[cfg(unix)]
fn stable(path: &Path, env: &OwnershipEnv) -> Result<PathBuf> {
    let Some(manager @ (Manager::Mise | Manager::Homebrew)) = resolved_manager(path, env)? else {
        return Ok(path.to_owned());
    };
    for root in path.ancestors().skip(1) {
        let Some(parent) = root.parent() else {
            continue;
        };
        let suffix = path.strip_prefix(root)?;
        let aliases = match manager {
            // Cellar/<formula>/<version>/bin/kuru
            Manager::Homebrew
                if parent.parent().and_then(Path::file_name) == Some(OsStr::new("Cellar")) =>
            {
                let (Some(prefix), Some(formula)) =
                    (parent.parent().and_then(Path::parent), parent.file_name())
                else {
                    continue;
                };
                [
                    prefix.join("opt").join(formula).join(suffix),
                    prefix.join(suffix),
                ]
            }
            // installs/<tool>/<version>/... or a namespaced backend.
            Manager::Mise
                if parent
                    .ancestors()
                    .any(|dir| dir.file_name() == Some(OsStr::new("installs"))) =>
            {
                [
                    parent.join("global").join(suffix),
                    parent.join("latest").join(suffix),
                ]
            }
            _ => continue,
        };
        for alias in aliases {
            if alias.canonicalize().is_ok_and(|resolved| resolved == path) {
                return Ok(alias);
            }
        }
    }
    // A tool pinned to an explicit release may have no matching alias.
    // Never substitute a different installed release without review.
    Ok(path.to_owned())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};

    #[test]
    fn checkin_program_uses_only_same_image_aliases_and_survives_replacement() -> Result<()> {
        let area = tempfile::tempdir()?;
        let root = area.path().canonicalize()?;
        let env = OwnershipEnv {
            homebrew_prefix: Some(root.clone()),
            mise_data_dir: Some(root.clone()),
            ..Default::default()
        };
        for (version, link) in [
            ("Cellar/kuru/5.1", "opt/kuru"),
            ("installs/kuru/5.1", "installs/kuru/global"),
            ("installs/team/tool/5.1", "installs/team/tool/latest"),
        ] {
            let old = root.join(version);
            let new = old.with_file_name("5.2");
            for p in [&old, &new] {
                fs::create_dir_all(p.join("bin"))?;
                fs::write(p.join("bin/kuru"), b"fixture")?;
            }
            let path = old.join("bin/kuru");
            let alias = root.join(link);
            fs::create_dir_all(alias.parent().unwrap())?;
            symlink(&new, &alias)?;
            assert_eq!(stable(&path, &env)?, path);
            fs::remove_file(&alias)?;
            symlink(&old, &alias)?;
            let installed = stable(&path, &env)?;
            assert_eq!(installed, alias.join("bin/kuru"));
            fs::remove_file(&alias)?;
            symlink(&new, &alias)?;
            assert_eq!(installed.canonicalize()?, new.join("bin/kuru"));
        }
        let direct = root.join("kuru");
        fs::write(&direct, b"old")?;
        let selected = stable(&direct, &env)?;
        fs::write(root.join("update"), b"new")?;
        fs::rename(root.join("update"), &direct)?;
        assert_eq!(fs::read(selected)?, b"new");
        Ok(())
    }
}
