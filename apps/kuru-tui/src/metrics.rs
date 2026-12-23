//! Local reporting. Neither rendering nor output holds the operation counters.

use std::io::Write;

use kuru_runtime::{OperationMetric, OperationMetrics};
use serde::Serialize;

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum MetricsFormat {
    Text,
    Json,
}

#[derive(Serialize)]
struct Report {
    version: u8,
    scope: &'static str,
    metrics: Vec<OperationMetric>,
}

impl Report {
    fn snapshot(metrics: &OperationMetrics) -> Self {
        Self {
            version: 1,
            scope: "current_harness",
            metrics: metrics.snapshot(),
        }
    }

    fn text(&self) -> String {
        let mut text = String::from("Settled in this Kuru invocation");
        if self.metrics.is_empty() {
            text.push_str("\nNo settled work yet.");
            return text;
        }
        // A compact two-column label keeps the common cases readable even
        // in a 40-column terminal. All category names are fixed ASCII.
        let width = self
            .metrics
            .iter()
            .map(|row| row.name.len() + 1 + row.outcome.len())
            .max()
            .unwrap_or_default()
            .max("name outcome".len());
        text.push_str(&format!("\n{:<width$} count total_ms", "name outcome"));
        for row in &self.metrics {
            let label = format!("{} {}", row.name, row.outcome);
            text.push_str(&format!(
                "\n{label:<width$} {:>5} {:>8}",
                row.count, row.elapsed_ms
            ));
        }
        text
    }
}

impl MetricsFormat {
    /// Reporting happens after cleanup and cannot replace the command result.
    pub(crate) fn report(self, metrics: &OperationMetrics, mut destination: impl Write) {
        let report = Report::snapshot(metrics);
        let text = match self {
            Self::Text => Ok(report.text()),
            Self::Json => serde_json::to_string(&report),
        };
        if let Ok(text) = text {
            let _ = writeln!(destination, "{text}");
        }
    }
}

pub(crate) fn terminal(metrics: &OperationMetrics, args: &str) -> String {
    match args {
        "" => Report::snapshot(metrics).text(),
        "json" => serde_json::to_string_pretty(&Report::snapshot(metrics))
            .unwrap_or_else(|_| "Metrics unavailable".into()),
        _ => "Usage: /metrics [json]".into(),
    }
}
