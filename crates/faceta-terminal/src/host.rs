//! The interactive terminal host.
//!
//! [`Host`] owns the terminal: it enters raw mode and the alternate screen,
//! writes only the cells that changed, and restores the terminal when it is
//! dropped or [`Host::finish`] is called. The ANSI encoding itself is pure and
//! tested without a terminal.

use std::{
    io::{self, IsTerminal, Write},
    time::Duration,
};

use faceta_core::input::{InputEvent, Key, Modifiers, Pointer};
use faceta_style::Color;

use super::{
    capability::{Capabilities, resolve},
    cells::Cells,
    output::{Diff, diff},
};

/// A terminal host with an owned, restorable mode.
pub struct Host {
    active: bool,
    capabilities: Capabilities,
    previous: Option<Cells>,
    output: io::Stdout,
}

impl Host {
    /// Enters raw mode and the alternate screen.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when the terminal cannot be configured, which
    /// includes running without a terminal at all.
    pub fn enter() -> io::Result<Self> {
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            return Err(io::Error::other("not attached to a terminal"));
        }
        crossterm::terminal::enable_raw_mode()?;
        let mut output = io::stdout();
        crossterm::execute!(output, crossterm::terminal::EnterAlternateScreen)?;
        crossterm::execute!(output, crossterm::cursor::Hide)?;
        output.flush()?;
        Ok(Self {
            active: true,
            capabilities: Capabilities::detect(),
            previous: None,
            output,
        })
    }

    /// Returns what the terminal can display.
    pub fn capabilities(&self) -> Capabilities {
        self.capabilities
    }

    /// Draws a full cell buffer, emitting only the changed cells.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when writing fails.
    pub fn draw(&mut self, cells: &Cells) -> io::Result<Diff> {
        let changed = match &self.previous {
            Some(previous) => diff(previous, cells),
            None => diff(&Cells::new(cells.width(), cells.height()), cells),
        };
        let encoded = encode(cells, &changed, self.capabilities);
        self.output.write_all(encoded.as_bytes())?;
        self.output.flush()?;
        self.previous = Some(cells.clone());
        Ok(changed)
    }

    /// Blocks for one input event, or returns `None` on timeout.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when reading from the terminal fails.
    pub fn read(&mut self, timeout: Duration) -> io::Result<Option<InputEvent>> {
        if !crossterm::event::poll(timeout)? {
            return Ok(None);
        }
        match crossterm::event::read()? {
            crossterm::event::Event::Key(event) => {
                let modifiers = Modifiers {
                    shift: event
                        .modifiers
                        .contains(crossterm::event::KeyModifiers::SHIFT),
                    control: event
                        .modifiers
                        .contains(crossterm::event::KeyModifiers::CONTROL),
                    alt: event
                        .modifiers
                        .contains(crossterm::event::KeyModifiers::ALT),
                    super_key: event
                        .modifiers
                        .contains(crossterm::event::KeyModifiers::SUPER),
                };
                let key = match event.code {
                    crossterm::event::KeyCode::Char(ch) => Key::Character(ch),
                    crossterm::event::KeyCode::Enter => Key::Enter,
                    crossterm::event::KeyCode::Tab => Key::Tab,
                    crossterm::event::KeyCode::Esc => Key::Escape,
                    crossterm::event::KeyCode::Backspace => Key::Backspace,
                    crossterm::event::KeyCode::Delete => Key::Delete,
                    crossterm::event::KeyCode::Home => Key::Home,
                    crossterm::event::KeyCode::End => Key::End,
                    crossterm::event::KeyCode::PageUp => Key::PageUp,
                    crossterm::event::KeyCode::PageDown => Key::PageDown,
                    crossterm::event::KeyCode::Left => {
                        Key::Arrow(faceta_core::input::Direction::Backward)
                    }
                    crossterm::event::KeyCode::Right => {
                        Key::Arrow(faceta_core::input::Direction::Forward)
                    }
                    crossterm::event::KeyCode::Up => {
                        Key::Arrow(faceta_core::input::Direction::Backward)
                    }
                    crossterm::event::KeyCode::Down => {
                        Key::Arrow(faceta_core::input::Direction::Forward)
                    }
                    _ => return Ok(None),
                };
                Ok(Some(InputEvent::KeyPressed { key, modifiers }))
            }
            crossterm::event::Event::Mouse(mouse) => {
                let pointer = Pointer {
                    x: f32::from(mouse.column),
                    y: f32::from(mouse.row),
                };
                Ok(Some(match mouse.kind {
                    crossterm::event::MouseEventKind::Down(_) => {
                        InputEvent::PointerPressed(pointer)
                    }
                    crossterm::event::MouseEventKind::Up(_) => InputEvent::PointerReleased(pointer),
                    crossterm::event::MouseEventKind::ScrollDown => {
                        InputEvent::Scrolled { delta_y: 1.0 }
                    }
                    crossterm::event::MouseEventKind::ScrollUp => {
                        InputEvent::Scrolled { delta_y: -1.0 }
                    }
                    _ => InputEvent::PointerMoved(pointer),
                }))
            }
            crossterm::event::Event::Resize(width, height) => Ok(Some(InputEvent::Resized {
                width: f32::from(width),
                height: f32::from(height),
                scale: 1.0,
            })),
            _ => Ok(None),
        }
    }

    /// Restores the terminal. Calling it twice is harmless.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when the terminal cannot be restored.
    pub fn finish(&mut self) -> io::Result<()> {
        if !self.active {
            return Ok(());
        }
        self.active = false;
        crossterm::execute!(self.output, crossterm::cursor::Show)?;
        crossterm::execute!(self.output, crossterm::terminal::LeaveAlternateScreen)?;
        self.output.flush()?;
        crossterm::terminal::disable_raw_mode()
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        // Restoration must happen even on an early return or a panic.
        let _ = self.finish();
    }
}

/// Encodes the changed cells as ANSI escape sequences.
///
/// Each changed row moves the cursor once and then writes its cells, so the
/// output is proportional to the damage rather than to the whole screen.
pub fn encode(cells: &Cells, changed: &Diff, capabilities: Capabilities) -> String {
    let mut output = String::new();
    for row in &changed.rows {
        output.push_str(&format!(
            "\u{1b}[{};{}H",
            row.row.saturating_add(1),
            row.start.saturating_add(1)
        ));
        let mut open: Option<(Option<Color>, Option<Color>, bool)> = None;
        for column in row.start..=row.end {
            let Some(cell) = cells.get(column, row.row) else {
                continue;
            };
            if cell.continuation {
                continue;
            }
            let resolved = resolve(
                cell.foreground,
                cell.background,
                cell.bold,
                false,
                false,
                capabilities,
            );
            let style = (resolved.foreground, resolved.background, resolved.bold);
            if open != Some(style) {
                output.push_str("\u{1b}[0m");
                if style.2 {
                    output.push_str("\u{1b}[1m");
                }
                if let Some(foreground) = style.0 {
                    output.push_str(&format!(
                        "\u{1b}[38;2;{};{};{}m",
                        foreground.red(),
                        foreground.green(),
                        foreground.blue()
                    ));
                }
                if let Some(background) = style.1 {
                    output.push_str(&format!(
                        "\u{1b}[48;2;{};{};{}m",
                        background.red(),
                        background.green(),
                        background.blue()
                    ));
                }
                open = Some(style);
            }
            output.push_str(if cell.text.is_empty() {
                " "
            } else {
                &cell.text
            });
        }
        output.push_str("\u{1b}[0m");
    }
    output
}

/// Returns the terminal size in cells.
///
/// # Errors
///
/// Returns an I/O error when the size cannot be queried, for example when
/// stdout is not a terminal.
pub fn terminal_size() -> io::Result<(u16, u16)> {
    // `COLUMNS`/`LINES` win when set: a multiplexer or a test harness can pin a
    // size that the underlying tty does not report.
    let env = |name: &str| {
        std::env::var(name)
            .ok()
            .and_then(|value| value.parse().ok())
    };
    match (env("COLUMNS"), env("LINES")) {
        (Some(width), Some(height)) => Ok((width, height)),
        _ => crossterm::terminal::size(),
    }
}
