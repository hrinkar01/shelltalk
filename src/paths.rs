use crate::cli::Profile;
use std::path::PathBuf;

pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub vault_path: PathBuf,
}
impl AppPaths {
    pub fn resolve(profile: Profile) -> Option<Self> {
        let proj = directories::ProjectDirs::from("", "", "shelltalk")?;
        let name = match profile {
            Profile::Default => "default",
            Profile::Alice => "alice",
            Profile::Bob => "bob",
        };
        let config_dir = proj.config_dir().join(name);
        let data_dir = proj.data_dir().join(name);
        let vault_path = data_dir.join("vault.v1");
        Some(Self {
            config_dir,
            data_dir,
            vault_path,
        })
    }

    // Actually create the folders on disk and lock down their permissions.
    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        // Create config and data folders (and any missing parent folders).
        std::fs::create_dir_all(&self.config_dir)?;
        std::fs::create_dir_all(&self.data_dir)?;

        // On macOS/Linux, lock folders to owner-only (0o700) so other users cannot open them.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let perms = std::fs::Permissions::from_mode(0o700);
            std::fs::set_permissions(&self.config_dir, perms.clone())?;
            std::fs::set_permissions(&self.data_dir, perms)?;
        }

        // Everything succeeded, return empty Ok(()).
        Ok(())
    }
}
