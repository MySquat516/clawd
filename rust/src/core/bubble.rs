//! Sprechblasen und kleine Effekte als Daten (Port von `Bubble` und `Effect` aus Clawd.swift).
//! Gezeichnet werden sie in Etappe 3.

/// Eine Sprechblase. `until == f64::INFINITY`: Sie bleibt, bis sich Claudes Zustand ändert.
#[derive(Clone, Debug, PartialEq)]
pub struct Bubble {
    pub text: String,
    /// Mit drehendem Claude-Kringel davor (Denkblase).
    pub spinner: bool,
    pub until: f64,
}

impl Bubble {
    pub fn lasting(&self) -> bool {
        self.until == f64::INFINITY
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectKind {
    Heart,
    Zee,
    Bang,
}

/// Ein Herz, ein „z“ oder ein „!“ über Clawds Kopf.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    pub kind: EffectKind,
    pub born: f64,
    pub life: f64,
    /// Start relativ zum Kopf; `dy` und `rise` zählen wie in der Mac-App nach oben.
    pub dx: f64,
    pub dy: f64,
    /// Bewegung in Punkten pro Sekunde.
    pub drift: f64,
    pub rise: f64,
}
