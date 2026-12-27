//! Bounded original-PC installation discovery for desktop entry points.
//! Explicit roots remain untouched so the asset reader owns validation/mods.
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InstallationOrigin {
    ExplicitArgument,
    Environment,
    ExecutableDirectory,
    BundleResources,
    BesideApplicationBundle,
    WorkingDirectory,
    
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Installation {
    pub root: PathBuf,
    pub origin: InstallationOrigin,
}

/// Explicit argument wins over environment; neither is silently replaced.
/// Auto-discovery only recognizes the existing case-sensitive PC layout.
/// This is a location check, not validation of executable/asset contents.
pub(crate) fn locate(
    explicit: Option<PathBuf>,
    environment: Option<PathBuf>,
    executable: &Path,
    working_directory: &Path,
) -> Result<Installation, String> {
    if let Some(root) = explicit {
        return Ok(Installation {
            root,
            origin: InstallationOrigin::ExplicitArgument,
        });
    }
    if let Some(root) = environment {
        return Ok(Installation {
            root,
            origin: InstallationOrigin::Environment,
        });
    }

    let executable = if executable.is_absolute() {
        executable.to_path_buf()
    } else {
        working_directory.join(executable)
    };
    let mut candidates = Vec::new();
    if let Some(directory) = executable.parent() {
        candidates.push((
            directory.to_path_buf(),
            InstallationOrigin::ExecutableDirectory,
        ));
        //Only the standard immediate.app/Contents/MacOS shape is relevant.
        if directory.file_name().is_some_and(|name| name == "MacOS") {
            if let Some(contents) = directory
                .parent()
                .filter(|path| path.file_name().is_some_and(|name| name == "Contents"))
            {
                if let Some(bundle) = contents
                    .parent()
                    .filter(|path| path.extension().is_some_and(|extension| extension == "app"))
                {
                    candidates.push((
                        contents.join("Resources"),
                        InstallationOrigin::BundleResources,
                    ));
                    if let Some(beside_bundle) = bundle.parent() {
                        candidates.push((
                            beside_bundle.to_path_buf(),
                            InstallationOrigin::BesideApplicationBundle,
                        ));
                    }
                }
            }
        }
    }
    candidates.push((
        working_directory.to_path_buf(),
        InstallationOrigin::WorkingDirectory,
    ));
    

    let mut searched = Vec::new();
    for (root, origin) in candidates {
        if searched.contains(&root) {
            continue;
        }
        if root.join("FFORCE.EXE").is_file() && root.join("WADS").is_dir() {
            return Ok(Installation { root, origin });
        }
        searched.push(root);
    }
    let help = "Could not find the original Fighting Force game files. Expected FFORCE.EXE (a file) and WADS (a directory) in the same game directory. Put the remaster beside those files, or pass the game directory as the first argument.";
    if cfg!(feature = "distribution") {
        return Err(help.to_owned());
    }
    let paths = searched.iter().map(|p| p.display().to_string()).collect::<Vec<_>>();
    Err(format!("{help} Searched: {}", paths.join("; ")))
}


