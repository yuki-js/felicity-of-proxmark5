//! Board button input.

/// Board button.
pub trait Button {
    /// Returns true while the button is pressed.
    fn pressed(&mut self) -> bool;
}
