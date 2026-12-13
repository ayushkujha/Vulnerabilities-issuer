//! `bugraiser review`: steps through the findings that need review, one at a time.
//!
//! Every value that came from a scan target is escaped before it is shown, and each
//! decision must be confirmed, because a reviewed finding cannot be reviewed again.

use std::io::{BufRead, Write};

use axum::http::StatusCode;

use crate::{
    cli::{Decision, finding_lines},
    store::{AppState, Finding},
    terminal_text,
};

/// Findings loaded per session; run the command again for more.
const MAX_QUEUE: u32 = 1_000;
const CHOICES: &str = "[a]pprove [r]eject [d]uplicate [f]alse positive [n]ext [p]revious [q]uit > ";

pub(crate) fn run(
    state: &AppState,
    mut input: impl BufRead,
    mut output: impl Write,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut queue = state.findings_to_review(MAX_QUEUE)?;
    if queue.is_empty() {
        writeln!(output, "No findings need review.")?;
        return Ok(());
    }
    if queue.len() == MAX_QUEUE as usize {
        writeln!(
            output,
            "Showing the newest {MAX_QUEUE} findings that need review."
        )?;
    }
    let (mut index, mut reviewed, mut show) = (0, 0, true);
    while let Some(finding) = queue.get(index) {
        if show {
            show_finding(&mut output, finding, index, queue.len())?;
        }
        show = false;
        let Some(choice) = prompt(&mut input, &mut output, CHOICES)? else {
            break;
        };
        let decision = match choice.as_str() {
            "a" => Decision::Approved,
            "r" => Decision::Rejected,
            "d" => Decision::Duplicate,
            "f" => Decision::FalsePositive,
            "n" | "" if index + 1 < queue.len() => {
                (index, show) = (index + 1, true);
                continue;
            }
            "n" | "" => {
                writeln!(output, "This is the last finding.")?;
                continue;
            }
            "p" if index > 0 => {
                (index, show) = (index - 1, true);
                continue;
            }
            "p" => {
                writeln!(output, "This is the first finding.")?;
                continue;
            }
            "q" => break,
            _ => {
                writeln!(output, "Choose a, r, d, f, n, p, or q.")?;
                continue;
            }
        };
        let question = format!(
            "Mark \"{}\" as {}? [y/N] > ",
            terminal_text(&finding.title),
            decision.as_str()
        );
        if prompt(&mut input, &mut output, &question)?.as_deref() != Some("y") {
            writeln!(output, "Not changed.")?;
            continue;
        }
        let outcome = match state.decide_finding(&finding.id, decision.as_str()) {
            Ok(updated) => {
                reviewed += 1;
                format!(
                    "{} marked {}.",
                    terminal_text(&updated.id),
                    terminal_text(&updated.status)
                )
            }
            // Reviewed or removed elsewhere since this session started.
            Err(error) if matches!(error.0, StatusCode::CONFLICT | StatusCode::NOT_FOUND) => {
                format!("Not changed: {error}.")
            }
            // Anything else means the confirmed decision was not saved.
            Err(error) => return Err(error.into()),
        };
        writeln!(output, "{outcome}")?;
        queue.remove(index);
        index = index.min(queue.len().saturating_sub(1));
        show = true;
    }
    writeln!(
        output,
        "Reviewed {reviewed}; {} left in this session.",
        queue.len()
    )?;
    Ok(())
}

fn show_finding(
    output: &mut impl Write,
    finding: &Finding,
    index: usize,
    total: usize,
) -> std::io::Result<()> {
    writeln!(
        output,
        "\nFinding {} of {total} that need review",
        index + 1
    )?;
    for line in finding_lines(finding) {
        writeln!(output, "{line}")?;
    }
    writeln!(output, "Details:")?;
    for line in finding.details.as_deref().unwrap_or("-").lines() {
        writeln!(output, "  {}", terminal_text(line))?;
    }
    Ok(())
}

/// Writes `question` and reads one answer; `None` at the end of the input.
fn prompt(
    input: &mut impl BufRead,
    output: &mut impl Write,
    question: &str,
) -> std::io::Result<Option<String>> {
    write!(output, "{question}")?;
    output.flush()?;
    let mut answer = String::new();
    if input.read_line(&mut answer)? == 0 {
        writeln!(output)?;
        return Ok(None);
    }
    Ok(Some(answer.trim().to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::NewFinding;

    fn state_with(findings: &[(&str, Option<&str>)]) -> AppState {
        let state = AppState::open(":memory:").unwrap();
        for (title, details) in findings {
            state
                .add_finding(NewFinding {
                    title: (*title).to_owned(),
                    target: "repo".to_owned(),
                    scanner: "manual".to_owned(),
                    details: details.map(str::to_owned),
                    ..NewFinding::default()
                })
                .unwrap();
        }
        state
    }

    fn review(state: &AppState, keys: &str) -> String {
        let mut output = Vec::new();
        run(state, keys.as_bytes(), &mut output).unwrap();
        String::from_utf8(output).unwrap()
    }

    fn status(state: &AppState, finding: &Finding) -> String {
        state.get_finding(&finding.id).unwrap().status
    }

    #[test]
    fn decisions_are_recorded_only_after_confirmation() {
        let state = state_with(&[("Exposed key", None)]);
        let finding = state.findings_to_review(10).unwrap().remove(0);

        assert!(review(&state, "a\nn\nq\n").contains("Not changed."));
        assert_eq!(status(&state, &finding), "needs-review");

        let output = review(&state, "a\ny\n");
        assert!(output.contains("marked approved."));
        assert!(output.contains("Reviewed 1; 0 left in this session."));
        assert_eq!(status(&state, &finding), "approved");
        assert_eq!(review(&state, ""), "No findings need review.\n");
    }

    #[test]
    fn each_choice_records_its_decision() {
        for (key, expected) in [
            ("r", "rejected"),
            ("d", "duplicate"),
            ("f", "false-positive"),
        ] {
            let state = state_with(&[("Finding", None)]);
            let finding = state.findings_to_review(10).unwrap().remove(0);
            review(&state, &format!("{key}\ny\n"));
            assert_eq!(status(&state, &finding), expected);
        }
    }

    #[test]
    fn moves_between_findings_and_stops_at_either_end() {
        let state = state_with(&[("First", None), ("Second", None)]);
        let queue = state.findings_to_review(10).unwrap();

        let output = review(&state, "p\nn\nn\nx\nq\n");
        assert!(output.contains("This is the first finding."));
        assert!(output.contains("Finding 2 of 2 that need review"));
        assert!(output.contains("This is the last finding."));
        assert!(output.contains("Choose a, r, d, f, n, p, or q."));

        review(&state, "n\nr\ny\nq\n");
        assert_eq!(status(&state, &queue[0]), "needs-review");
        assert_eq!(status(&state, &queue[1]), "rejected");
    }

    #[test]
    fn target_text_is_escaped_and_details_keep_their_lines() {
        let state = state_with(&[("Bad\u{1b}[2J title", Some("line one\nline\u{7} two"))]);
        let output = review(&state, "q\n");
        assert!(!output.contains('\u{1b}') && !output.contains('\u{7}'));
        assert!(output.contains("Title: Bad\\u{1b}[2J title"));
        assert!(output.contains("\n  line one\n  line\\u{7} two\n"));
    }

    /// Input that runs `change` before the first answer is read, as another
    /// writer could while a review session is open.
    struct ChangedMeanwhile<'a, F: FnMut()> {
        keys: &'a [u8],
        change: Option<F>,
    }

    impl<F: FnMut()> std::io::Read for ChangedMeanwhile<'_, F> {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            if let Some(mut change) = self.change.take() {
                change();
            }
            self.keys.read(buffer)
        }
    }

    fn review_after(
        state: &AppState,
        keys: &str,
        change: impl FnMut(),
    ) -> (Result<(), String>, String) {
        let input = std::io::BufReader::new(ChangedMeanwhile {
            keys: keys.as_bytes(),
            change: Some(change),
        });
        let mut output = Vec::new();
        let result = run(state, input, &mut output).map_err(|error| error.to_string());
        (result, String::from_utf8(output).unwrap())
    }

    #[test]
    fn findings_reviewed_elsewhere_are_reported_and_skipped() {
        let state = state_with(&[("Finding", None)]);
        let finding = state.findings_to_review(10).unwrap().remove(0);
        let (result, output) = review_after(&state, "a\ny\n", || {
            state.decide_finding(&finding.id, "rejected").unwrap();
        });
        assert!(result.is_ok());
        assert!(output.contains("Not changed: finding already reviewed."));
        assert!(output.contains("Reviewed 0; 0 left in this session."));
        assert_eq!(status(&state, &finding), "rejected");
    }

    #[test]
    fn storage_failures_stop_the_review_with_an_error() {
        let state = state_with(&[("Finding", None)]);
        let finding = state.findings_to_review(10).unwrap().remove(0);
        let read_only = |on: bool| {
            state
                .connection()
                .unwrap()
                .execute_batch(&format!("PRAGMA query_only = {on}"))
                .unwrap();
        };
        let (result, output) = review_after(&state, "a\ny\nq\n", || read_only(true));
        assert_eq!(result.unwrap_err(), "storage unavailable");
        assert!(!output.contains("Reviewed"));
        read_only(false);
        assert_eq!(status(&state, &finding), "needs-review");
    }

    #[test]
    fn end_of_input_stops_without_changes() {
        let state = state_with(&[("Finding", None)]);
        let finding = state.findings_to_review(10).unwrap().remove(0);
        assert!(review(&state, "a\n").contains("Not changed."));
        assert_eq!(status(&state, &finding), "needs-review");
    }
}
