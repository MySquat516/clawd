//! Clawd – ein kleiner Claude-Code-Kumpel, der über den Schreibtisch läuft.
//!
//! Etappe 1, der Probebau: Ein Clawd läuft unten am Bildschirm entlang, lässt Klicks neben sich
//! durch, nimmt nie den Fokus und lässt sich ziehen. Der Kern (`core`) kommt ohne Systemcode aus
//! und ist mit `cargo test` geprüft, `render` malt ihn in ein Pixelbild, `platform` spricht mit
//! dem Betriebssystem.

pub mod app;
pub mod cli;
pub mod core;
pub mod platform;
pub mod render;
