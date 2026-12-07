//! Persistent OS clipboard service retaining X11/Wayland ownership across copies.

use crate::logger;

/// Holds a persistent `arboard::Clipboard` handle, lazily creating or recreating it on demand.
#[derive(Default)]
pub struct ClipboardService {
    handle: Option<arboard::Clipboard>,
}

impl ClipboardService {
    /// Creates a lazy clipboard service without touching OS clipboard APIs until first use or warm-up.
    #[must_use]
    pub const fn new() -> Self {
        Self { handle: None }
    }

    /// Eagerly initializes the persistent clipboard handle when running in a live desktop session,
    /// logging non-fatal failures.
    pub fn warm_up(&mut self) {
        if self.handle.is_some() {
            return;
        }
        match arboard::Clipboard::new() {
            Ok(cb) => self.handle = Some(cb),
            Err(err) => {
                logger::warn(
                    "clipboard",
                    &format!("Initial clipboard init deferred: {err}"),
                );
            }
        }
    }

    /// Copies UTF-8 text using the persistent handle, recreating it once on transient errors.
    ///
    /// # Errors
    ///
    /// Returns an error description if opening or writing the OS clipboard fails.
    pub fn copy_text(&mut self, text: &str) -> Result<(), String> {
        if let Some(cb) = self.handle.as_mut() {
            match cb.set_text(text.to_owned()) {
                Ok(()) => return Ok(()),
                Err(err) => {
                    logger::warn(
                        "clipboard",
                        &format!("persistent clipboard handle failed ({err}); recreating"),
                    );
                    self.handle = None;
                }
            }
        }
        let mut fresh = arboard::Clipboard::new().map_err(|err| err.to_string())?;
        fresh
            .set_text(text.to_owned())
            .map_err(|err| err.to_string())?;
        self.handle = Some(fresh);
        Ok(())
    }
}
