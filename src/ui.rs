use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use std::io::{self, Stdout};

use crate::app::AppState;
use crate::app::Screen;
use crate::paths::AppPaths;

struct TerminalGuard {
    terminal: Terminal<CrosstermBackend<Stdout>>,
}
impl TerminalGuard {
    fn new() -> io::Result<Self> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::new(backend)?;
        Ok(Self { terminal })
    }
}
impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(self.terminal.backend_mut(), LeaveAlternateScreen);
        let _ = self.terminal.show_cursor();
    }
}

pub fn start_tui(app: &mut AppState, paths: &AppPaths) -> io::Result<()> {
    let mut guard = TerminalGuard::new()?;
    let mut input = zeroize::Zeroizing::new(String::new());
    let mut confirm: Option<zeroize::Zeroizing<String>> = None;
    let mut error_msg: Option<String> = None;

    loop {
        guard.terminal.draw(|frame| {
            let text = match &app.screen {
                Screen::FirstRun => {
                    let prompt = if confirm.is_none() {
                        "Create password (min 12 chars or 4 words), No recovery if forgotten: "
                    }
                    else {
                        "Confirm password: "
                    };
                    format!("{prompt}\n\n{}", error_msg.as_deref().unwrap_or(""))
                }
                // `Screen::LockScreen` is the lock screen variant in `app.rs`.
                Screen::LockScreen => {
                    format!("Enter password to unlock:\n\n{}", error_msg.as_deref().unwrap_or(""))
                }
                // `{ fingerprint }` unpacks the `fingerprint` string stored inside `Screen::Shell`.
                Screen::Shell { fingerprint } => {
                    let dev = if app.profile.is_dev() { "DEV" } else { "default" };
                    format!("[{dev}] {fingerprint} | Transport: not started | Courier: not running | Queue: 0\n\nNo contacts yet.\nNo conversation selected.\n\n[l] lock  [q] quit")
                }
            };
            // Render the `text` string as a Paragraph filling the entire terminal area.
            frame.render_widget(ratatui::widgets::Paragraph::new(text), frame.area());
        })?;
        use crossterm::event::{self, Event, KeyCode, KeyModifiers};
        if let Event::Key(key) = event::read()? {
            if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
                app.lock();
                break;
            }
            match &app.screen {
                Screen::FirstRun => match key.code {
                    KeyCode::Char(c) => input.push(c),
                    KeyCode::Backspace => {
                        input.pop();
                    }
                    KeyCode::Enter => {
                        error_msg = None;
                        if let Some(first) = confirm.take() {
                            if *first == *input {
                                let id = crate::identity::Identity::generate();
                                match crate::vault::create_vault(&paths.vault_path, &input, &id) {
                                    Ok(()) => app.unlock_with(id),
                                    Err(e) => error_msg = Some(e.to_string()),
                                }
                            } else {
                                error_msg = Some("Passphrases did not match.".into());
                            }
                            input.clear();
                        } else {
                            match crate::vault::validate_passphrase(&input) {
                                Ok(()) => {
                                    confirm = Some(std::mem::replace(
                                        &mut input,
                                        zeroize::Zeroizing::new(String::new()),
                                    ));
                                }
                                Err(e) => {
                                    error_msg = Some(e.to_string());
                                    input.clear();
                                }
                            }
                        }
                    }
                    _ => {}
                },
                Screen::LockScreen => match key.code {
                    KeyCode::Char(c) => input.push(c),
                    KeyCode::Backspace => {
                        input.pop();
                    }
                    KeyCode::Enter => {
                        error_msg = None;
                        match crate::vault::unlock_vault(&paths.vault_path, &input) {
                            Ok(id) => app.unlock_with(id),
                            Err(e) => error_msg = Some(e.to_string()),
                        }
                        input.clear();
                    }
                    _ => {}
                },
                Screen::Shell { .. } => match key.code {
                    KeyCode::Char('q') => {
                        app.lock();
                        break;
                    }
                    KeyCode::Char('l') => {
                        app.lock();
                    }
                    _ => {}
                },
            }
        }
    }
    Ok(())
}
