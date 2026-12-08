use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::{env, fs, io};

pub struct Runner {
    pub prefix: String,
    pub shortcut: String,
}

impl Default for Runner {
    fn default() -> Self {
        Runner {
            prefix: "Default".to_string(),
            shortcut: "Default".to_string(),
        }
    }
}

#[derive(Debug)]
struct LaunchSpec {
    exe: PathBuf,
    args: Vec<String>,
    prefix: PathBuf,
    game_id: String,
    proton_path: String,
}

impl LaunchSpec {
    fn to_command(&self) -> Command {
        let mut cmd = Command::new("umu-run");
        cmd.arg(&self.exe)
            .args(&self.args)
            .env("WINEPREFIX", &self.prefix)
            .env("GAMEID", &self.game_id)
            .env("PROTONPATH", &self.proton_path);

        if let Some(dir) = self.exe.parent() {
            cmd.current_dir(dir);
        }
        cmd
    }
}

impl Runner {
    pub fn run(&self) -> Result<ExitStatus, Box<dyn Error>> {
        let home = PathBuf::from(env::var("HOME")?);
        let spec = self.resolve(&home)?;

        fs::create_dir_all(&spec.prefix)?;

        println!("prefix:   {}", spec.prefix.display());
        println!("shortcut: {}", spec.exe.display());

        let status = spec.to_command().status().map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => "`umu-run` was not found in PATH, is umu-launcher installed?".to_string(),
            _ => format!("failed to start umu-run: {e}"),
        })?;

        Ok(status)
    }

    fn resolve(&self, home: &Path) -> Result<LaunchSpec, Box<dyn Error>> {
        let prefix = home.join("Games/umu").join(&self.prefix);

        let exe = match self.shortcut.to_lowercase().as_str() {
            "animal well" => home.join("Games/ANIMAL WELL/ANIMAL WELL.exe"),
            other => return Err(format!("unknown shortcut: {other:?}").into()),
        };

        Ok(LaunchSpec {
            exe,
            args: Vec::new(),
            prefix,
            game_id: "umu-default".to_string(),
            proton_path: "GE-Proton".to_string(),
        })
    }
}
