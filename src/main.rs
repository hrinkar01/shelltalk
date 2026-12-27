use clap::Parser;
use shelltalk::{
    app::AppState,
    cli::{Cli, Command},
    paths::AppPaths,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    if matches!(cli.command, Some(Command::Version)) {
        println!("shelltalk {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let paths = AppPaths::resolve(cli.profile).ok_or("Could not resolve app directories")?;
    paths.ensure_dirs()?;

    let mut app = AppState::new(cli.profile, paths.vault_path.exists());
    shelltalk::ui::start_tui(&mut app, &paths)?;

    Ok(())
}
