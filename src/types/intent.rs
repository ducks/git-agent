//! Intent type representing the "why" behind changes.
//!
//! Intent captures the goal, assumptions, and success criteria
//! for a development session.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Intent metadata for a session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Intent {
    /// Short summary of the intent
    pub summary: String,

    /// Detailed description of why this work is being done
    pub description: Option<String>,

    /// Rationale for the approach
    pub rationale: Option<String>,

    /// External reference (issue, ticket, etc.)
    pub source: Option<IntentSource>,

    /// Assumptions being made
    pub assumptions: Vec<String>,

    /// Criteria for success
    pub acceptance_criteria: Vec<String>,

    /// When the intent was created
    pub created_at: DateTime<Utc>,

    /// When the intent was closed (if closed)
    pub closed_at: Option<DateTime<Utc>>,

    /// Final outcome if closed
    pub outcome: Option<IntentOutcome>,
}

/// External source for an intent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentSource {
    /// Type of source (github_issue, jira, etc.)
    #[serde(rename = "type")]
    pub source_type: String,

    /// Reference ID (e.g., "owner/repo#123")
    #[serde(rename = "ref")]
    pub reference: String,

    /// Title of the source
    pub title: Option<String>,
}

/// Outcome when an intent is closed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentOutcome {
    /// How the intent was resolved
    pub status: IntentStatus,

    /// Summary of what was accomplished
    pub summary: Option<String>,

    /// Git commits created from this intent
    pub commits: Vec<String>,

    /// PR reference if one was created
    pub pr: Option<String>,
}

/// Status of intent resolution.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum IntentStatus {
    /// Successfully completed
    Success,
    /// Failed to complete
    Failure,
    /// Abandoned before completion
    Abandoned,
}

impl Intent {
    /// Create a new intent with a summary.
    pub fn new(summary: impl Into<String>) -> Self {
        Self {
            summary: summary.into(),
            description: None,
            rationale: None,
            source: None,
            assumptions: Vec::new(),
            acceptance_criteria: Vec::new(),
            created_at: Utc::now(),
            closed_at: None,
            outcome: None,
        }
    }

    /// Set the description.
    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    /// Set the source.
    pub fn with_source(mut self, source_type: &str, reference: &str) -> Self {
        self.source = Some(IntentSource {
            source_type: source_type.into(),
            reference: reference.into(),
            title: None,
        });
        self
    }

    /// Add an assumption.
    pub fn with_assumption(mut self, assumption: impl Into<String>) -> Self {
        self.assumptions.push(assumption.into());
        self
    }

    /// Add an acceptance criterion.
    pub fn with_criterion(mut self, criterion: impl Into<String>) -> Self {
        self.acceptance_criteria.push(criterion.into());
        self
    }

    /// Close the intent with an outcome.
    pub fn close(&mut self, status: IntentStatus, summary: Option<String>, commits: Vec<String>) {
        self.closed_at = Some(Utc::now());
        self.outcome = Some(IntentOutcome {
            status,
            summary,
            commits,
            pr: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_intent_creation() {
        let intent = Intent::new("Fix parser bug")
            .with_description("Parser crashes on empty input")
            .with_source("github_issue", "owner/repo#123")
            .with_assumption("Input validation happens in caller")
            .with_criterion("No panic on empty string");

        assert_eq!(intent.summary, "Fix parser bug");
        assert_eq!(intent.assumptions.len(), 1);
        assert_eq!(intent.acceptance_criteria.len(), 1);
    }

    #[test]
    fn test_intent_close() {
        let mut intent = Intent::new("Test intent");
        intent.close(
            IntentStatus::Success,
            Some("All done".into()),
            vec!["abc123".into()],
        );

        assert!(intent.closed_at.is_some());
        let outcome = intent.outcome.as_ref().unwrap();
        assert_eq!(outcome.status, IntentStatus::Success);
    }
}
