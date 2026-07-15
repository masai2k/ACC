use std::process::Command;

use anyhow::{anyhow, bail, Result};

pub fn open_application(name_or_path: &str) -> Result<()> {
    let value = name_or_path.trim();
    if value.is_empty() {
        bail!("Nome o percorso applicazione vuoto");
    }

    #[cfg(target_os = "macos")]
    {
        let status = if value.ends_with(".app") || value.contains('/') {
            Command::new("open").arg(value).status()?
        } else {
            Command::new("open").args(["-a", value]).status()?
        };
        if !status.success() {
            bail!("macOS open ha restituito {}", status);
        }
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    {
        let escaped = value.replace('"', "\"");
        let status = Command::new("cmd")
            .args(["/C", "start", "", &escaped])
            .status()?;
        if !status.success() {
            bail!("Windows start ha restituito {}", status);
        }
        return Ok(());
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let status = Command::new("xdg-open").arg(value).status()?;
        if !status.success() {
            bail!("xdg-open ha restituito {}", status);
        }
        return Ok(());
    }

    #[allow(unreachable_code)]
    Err(anyhow!("Sistema operativo non supportato"))
}

pub fn open_folder(path: &str) -> Result<()> {
    open_path_with_app(path, None)
}

pub fn open_file(path: &str, app: Option<&str>) -> Result<()> {
    open_path_with_app(path, app)
}

fn open_path_with_app(path: &str, app: Option<&str>) -> Result<()> {
    let path = path.trim();
    if path.is_empty() {
        bail!("Percorso vuoto");
    }
    let app = app.map(str::trim).filter(|value| !value.is_empty());

    #[cfg(target_os = "macos")]
    {
        let mut command = Command::new("open");
        if let Some(app) = app {
            command.args(["-a", app]);
        }
        let status = command.arg(path).status()?;
        if !status.success() {
            bail!("macOS open ha restituito {}", status);
        }
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    {
        let status = match app {
            Some(app) => Command::new("cmd")
                .args(["/C", "start", "", app, path])
                .status()?,
            None => Command::new("cmd")
                .args(["/C", "start", "", path])
                .status()?,
        };
        if !status.success() {
            bail!("Windows start ha restituito {}", status);
        }
        return Ok(());
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let status = match app {
            Some(app) => Command::new(app).arg(path).status()?,
            None => Command::new("xdg-open").arg(path).status()?,
        };
        if !status.success() {
            bail!("Apertura file ha restituito {}", status);
        }
        return Ok(());
    }

    #[allow(unreachable_code)]
    Err(anyhow!("Sistema operativo non supportato"))
}
