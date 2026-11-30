//! The probe's verdict and CSV report.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

use crate::watch::{Outcome, ms};

/// Everything the probe saw, ready to summarize.
pub(crate) struct Report {
    outcomes: Vec<Outcome>,
}

impl Report {
    pub(crate) fn new(outcomes: Vec<Outcome>) -> Self {
        Self { outcomes }
    }

    /// Prints the answer to phase 0 question 1.
    pub(crate) fn print_summary(&self) {
        let heard: Vec<&Outcome> = self
            .outcomes
            .iter()
            .filter(|o| o.first_sound_at.is_some())
            .collect();
        let protected = heard.iter().filter(|o| o.protected() == Some(true)).count();
        let silent = self.outcomes.len() - heard.len();

        println!("\nResultado");
        println!("  Sessões vigiadas: {}", self.outcomes.len());
        println!(
            "  Com som: {}  ·  protegidas antes do primeiro som: {protected}",
            heard.len()
        );
        if silent > 0 {
            println!("  Sem som durante a escuta: {silent}");
        }
        if let Some(worst) = self
            .outcomes
            .iter()
            .map(|o| o.opened.applied_at - o.opened.created_at)
            .max()
        {
            println!("  Maior tempo para aplicar o volume: {}", ms(worst));
        }
    }

    /// Writes one row per session.
    pub(crate) fn write_csv(&self, path: &Path) -> io::Result<()> {
        let mut csv = String::from("app,aplicado_ms,primeiro_som_ms,protegido,erro\n");
        for outcome in &self.outcomes {
            let opened = &outcome.opened;
            let applied = (opened.applied_at - opened.created_at).as_secs_f64() * 1000.0;
            let sound = outcome
                .first_sound_at
                .map(|s| format!("{:.3}", (s - opened.created_at).as_secs_f64() * 1000.0))
                .unwrap_or_default();
            let protected = match outcome.protected() {
                Some(true) => "sim",
                Some(false) => "não",
                None => "sem som",
            };
            let error = opened.error.as_deref().unwrap_or("").replace(',', ";");
            let app = &opened.app;
            let _ = writeln!(csv, "{app},{applied:.3},{sound},{protected},{error}");
        }
        fs::write(path, csv)
    }
}
