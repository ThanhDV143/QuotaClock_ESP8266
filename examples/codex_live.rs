use std::env;
use std::error::Error;
use std::path::PathBuf;
use std::time::Duration;

use quotaclock::codex::read_usage;
use tokio::process::Command;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    let executable = args
        .next()
        .map(PathBuf::from)
        .ok_or("Provide the absolute path to Codex.")?;
    let name = if cfg!(windows) { "codex.exe" } else { "codex" };
    if args.next().is_some()
        || !executable.is_absolute()
        || executable.file_name().is_none_or(|file| file != name)
    {
        return Err("Provide only the absolute path to the official Codex executable.".into());
    }

    let mut command = Command::new(executable);
    command.args(["app-server", "--listen", "stdio://"]);
    command.current_dir(env::temp_dir());

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let snapshot = runtime.block_on(read_usage(command, Duration::from_secs(30)))?;
    println!("{}", serde_json::to_string_pretty(&snapshot)?);
    Ok(())
}
