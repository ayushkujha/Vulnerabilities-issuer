//! The interactive home screen that `bugraiser` opens in a terminal when it is run
//! without a command: a banner, the state of this workspace, and a prompt where
//! every BugRaiser command can be typed. Each line runs exactly as the same command
//! would on the command line, with the same checks.

use std::{
    io::Write,
    path::{MAIN_SEPARATOR, Path, PathBuf},
};

use anstream::{AutoStream, ColorChoice};
use anstyle::{Ansi256Color, Color, Style};
use clap::Parser;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::{
    cli::{self, Cli},
    config::{home_dir, load_config},
    disclosure,
    store::{AppState, Finding},
    terminal_text,
};

const fn colour(code: u8) -> Style {
    Style::new().fg_color(Some(Color::Ansi256(Ansi256Color(code))))
}
const ORANGE: Style = colour(208).bold();
const RED: Style = colour(160);
const DARK: Style = colour(239);
const WHITE: Style = colour(255);
const GREEN: Style = colour(42);
const AMBER: Style = colour(220);
const DIM: Style = Style::new().dimmed();
/// The wordmark's drop shadow, a darker orange.
const SHADOW: Style = colour(130);
const PROMPT_WIDTH: usize = 72;

/// Five-row block letters spelling BUGRAISER, with two-column strokes.
const LETTERS: [[&str; 5]; 9] = [
    ["█████ ", "██  ██", "█████ ", "██  ██", "█████ "],
    ["██  ██", "██  ██", "██  ██", "██  ██", " ████ "],
    [" █████", "██    ", "██ ███", "██  ██", " █████"],
    ["█████ ", "██  ██", "█████ ", "██ ██ ", "██  ██"],
    [" ████ ", "██  ██", "██████", "██  ██", "██  ██"],
    ["████", " ██ ", " ██ ", " ██ ", "████"],
    [" █████", "██    ", " ████ ", "    ██", "█████ "],
    ["██████", "██    ", "█████ ", "██    ", "██████"],
    ["█████ ", "██  ██", "█████ ", "██ ██ ", "██  ██"],
];
/// The ladybug mascot, one pixel per character: red shell, dark head, legs, and
/// spots, white eyes.
const MASCOT: [&str; 9] = [
    "...k...k...",
    "....kkk....",
    "...kwkwk...",
    "..rrrkrrr..",
    "krkkrkrkkrk",
    ".rrrrkrrrr.",
    "krkrrkrrkrk",
    "..rrrkrrr..",
    "...rrkrr...",
];

/// What a line typed at the prompt asks for.
#[derive(Debug, PartialEq)]
enum Input {
    Empty,
    Quit,
    Help,
    Status,
    Clear,
    Command(Vec<String>),
}

/// Styles text when the terminal shows colour, and leaves it plain otherwise.
struct Theme {
    colour: bool,
}

impl Theme {
    fn paint(&self, style: Style, text: &str) -> String {
        if self.colour {
            format!("{style}{text}{style:#}")
        } else {
            text.to_owned()
        }
    }
}

pub(crate) async fn run(config: Option<PathBuf>) -> Result<(), Box<dyn std::error::Error>> {
    let colour = AutoStream::choice(&std::io::stdout()) != ColorChoice::Never;
    // Turns on escape-code handling in Windows consoles for the boxed prompt.
    let mut out = AutoStream::new(
        std::io::stdout(),
        if colour {
            ColorChoice::AlwaysAnsi
        } else {
            ColorChoice::Never
        },
    );
    let theme = Theme { colour };
    write_home(&mut out, &theme, config.clone())?;
    loop {
        let Some(line) = prompt(&mut out, &theme)? else {
            break;
        };
        match parse_input(&line) {
            Ok(Input::Empty) => {}
            Ok(Input::Quit) => break,
            Ok(Input::Help) => writeln!(out, "{}", help(&theme))?,
            Ok(Input::Status) => write_status(&mut out, &theme, config.clone())?,
            Ok(Input::Clear) => {
                if colour {
                    write!(out, "\x1b[2J\x1b[H")?;
                }
                write_home(&mut out, &theme, config.clone())?;
            }
            Ok(Input::Command(words)) => {
                let arguments = std::iter::once("bugraiser".to_owned()).chain(words);
                match Cli::try_parse_from(arguments) {
                    Ok(Cli {
                        config: own,
                        command: Some(command),
                    }) => {
                        if let Err(error) =
                            cli::execute(own.or_else(|| config.clone()), command).await
                        {
                            let message = format!("error: {}", terminal_text(&error.to_string()));
                            writeln!(out, "{}", theme.paint(RED, &message))?;
                        }
                    }
                    Ok(Cli { command: None, .. }) => {}
                    // clap's own usage errors and --help output.
                    Err(error) => error.print()?,
                }
            }
            Err(message) => writeln!(out, "{}", theme.paint(RED, &format!("error: {message}")))?,
        }
    }
    writeln!(
        out,
        "{}",
        theme.paint(DIM, "Bye. Nothing is sent without your review.")
    )?;
    Ok(())
}

fn write_home(out: &mut impl Write, theme: &Theme, config: Option<PathBuf>) -> std::io::Result<()> {
    writeln!(out)?;
    for line in banner(theme) {
        writeln!(out, "{line}")?;
    }
    writeln!(out)?;
    writeln!(
        out,
        "  Find, review, and responsibly report vulnerabilities. Type a command below,"
    )?;
    writeln!(
        out,
        "  or {} for help. Nothing is ever sent without your review.",
        theme.paint(ORANGE, "/help")
    )?;
    write_status(out, theme, config)
}

/// The wordmark beside the mascot: nine rows, at most 90 columns wide.
fn banner(theme: &Theme) -> Vec<String> {
    let pixels = (0..5)
        .map(|row| {
            LETTERS
                .iter()
                .map(|letter| letter[row])
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .map(|cell| cell == '█')
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let lit = |row: usize, column: usize| {
        pixels
            .get(row)
            .and_then(|cells| cells.get(column))
            .copied()
            .unwrap_or(false)
    };
    // One extra row and column for the shadow, drawn one cell down and right.
    let width = pixels[0].len() + 1;
    let wordmark = (0..6).map(|row| {
        let line = (0..width)
            .map(|column| {
                if lit(row, column) {
                    theme.paint(ORANGE, "█")
                } else if theme.colour && row > 0 && column > 0 && lit(row - 1, column - 1) {
                    theme.paint(SHADOW, "█")
                } else {
                    " ".to_owned()
                }
            })
            .collect::<String>();
        (line, width)
    });
    let version = format!("v{} · review before you report", env!("CARGO_PKG_VERSION"));
    let mut left = vec![
        (String::new(), 0),
        (theme.paint(WHITE.bold(), "Welcome to"), "Welcome to".len()),
    ];
    left.extend(wordmark);
    left.push((theme.paint(DIM, &version), version.chars().count()));
    left.into_iter()
        .zip(MASCOT)
        .map(|((text, shown), pixels)| {
            let padding = " ".repeat(width.saturating_sub(shown));
            let mascot = pixels
                .chars()
                .map(|pixel| match pixel {
                    'r' => theme.paint(RED, "██"),
                    'k' => theme.paint(DARK, "██"),
                    'w' => theme.paint(WHITE, "██"),
                    _ => "  ".to_owned(),
                })
                .collect::<String>();
            format!("  {text}{padding}   {mascot}")
        })
        .collect()
}

fn write_status(
    out: &mut impl Write,
    theme: &Theme,
    config: Option<PathBuf>,
) -> std::io::Result<()> {
    let good = |text: &str| format!("  {} {text}", theme.paint(GREEN, "●"));
    let notice = |text: &str| format!("  {} {text}", theme.paint(AMBER, "○"));
    writeln!(out)?;
    let config = match load_config(config) {
        Ok(config) => config,
        Err(error) => {
            let message = format!("Configuration: {}", terminal_text(&error.to_string()));
            return writeln!(out, "{}", notice(&message));
        }
    };
    let database = match cli::database_path(&config) {
        Ok(path) => path,
        Err(error) => {
            let message = format!("Database: {}", terminal_text(&error.to_string()));
            return writeln!(out, "{}", notice(&message));
        }
    };
    let shown = terminal_text(&shorten_home(Path::new(&database)));
    // Only an existing database is opened, so looking around never creates one.
    let line = if !Path::new(&database).exists() {
        notice(&format!(
            "Database {shown} not created yet; your first scan creates it"
        ))
    } else {
        match AppState::open(&database)
            .map_err(|error| error.to_string())
            .and_then(|state| state.finding_counts().map_err(|error| error.to_string()))
        {
            Ok((total, 0)) => good(&format!(
                "Database {shown} · {total} findings, none need review"
            )),
            Ok((total, waiting)) => notice(&format!(
                "Database {shown} · {total} findings, {waiting} need review: {}",
                theme.paint(ORANGE, "/review")
            )),
            Err(error) => notice(&format!("Database {shown}: {}", terminal_text(&error))),
        }
    };
    writeln!(out, "{line}")?;
    let line = if config.safety.responsible_use_accepted.is_some() {
        good("Responsible-use rules accepted")
    } else {
        notice(&format!(
            "Responsible-use rules not accepted; website scans need {}",
            theme.paint(ORANGE, "/init --accept-responsible-use")
        ))
    };
    writeln!(out, "{line}")?;
    let line = if disclosure::github_token().is_some() {
        good("GitHub token set for submitting reports")
    } else {
        notice("No GitHub token; needed only to submit reports to GitHub")
    };
    writeln!(out, "{line}")
}

/// Draws the input box and reads one line; `None` at the end of input.
fn prompt(out: &mut impl Write, theme: &Theme) -> std::io::Result<Option<String>> {
    let directory = std::env::current_dir().unwrap_or_default();
    let mut place = terminal_text(&shorten_home(&directory));
    if let Some(branch) = git_branch(&directory) {
        place.push_str(&format!(
            " [{}]",
            theme.paint(ORANGE, &terminal_text(&branch))
        ));
    }
    writeln!(out)?;
    writeln!(out, " {place}")?;
    let mut line = String::new();
    if theme.colour {
        let border = "─".repeat(PROMPT_WIDTH);
        writeln!(out, "{}", theme.paint(DIM, &format!("╭{border}╮")))?;
        writeln!(
            out,
            "{} {} {}{}",
            theme.paint(DIM, "│"),
            theme.paint(ORANGE, ">"),
            " ".repeat(PROMPT_WIDTH - 3),
            theme.paint(DIM, "│")
        )?;
        writeln!(out, "{}", theme.paint(DIM, &format!("╰{border}╯")))?;
        writeln!(
            out,
            "{}",
            theme.paint(
                DIM,
                "  /scan repo .  ·  /review  ·  /findings list  ·  /help  ·  /quit"
            )
        )?;
        // Back up into the box to type, then below the hint afterwards.
        write!(out, "\x1b[3A\x1b[5G")?;
        out.flush()?;
        let read = std::io::stdin().read_line(&mut line)?;
        write!(out, "{}\r", if read == 0 { "\x1b[3B" } else { "\x1b[2B" })?;
        if read == 0 {
            return Ok(None);
        }
    } else {
        write!(out, "bugraiser> ")?;
        out.flush()?;
        if std::io::stdin().read_line(&mut line)? == 0 {
            return Ok(None);
        }
    }
    Ok(Some(line))
}

fn help(theme: &Theme) -> String {
    let rows = [
        (
            "/scan repo <path>",
            "Check lockfiles and committed secrets (--offline keeps package names local)",
        ),
        ("/review", "Decide each finding that needs review"),
        ("/findings list", "List stored findings with their IDs"),
        ("/findings show <id>", "One finding and its audit trail"),
        (
            "/disclosure route <id> --package npm:<name>",
            "Where to report",
        ),
        (
            "/findings report <id> security --output report.md",
            "Draft a report",
        ),
        (
            "/disclosure raise <id> --channel email --report report.md",
            "Dry run; add --confirm to send",
        ),
        ("/status  /clear  /quit", "Refresh status, redraw, or leave"),
    ];
    let mut text = String::from("\n");
    for (command, purpose) in rows {
        text.push_str(&format!(
            "  {}\n      {purpose}\n",
            theme.paint(ORANGE, command)
        ));
    }
    text.push_str(
        "  Every bugraiser command works here, with or without the /. Add --help to any of them.",
    );
    text
}

/// Stored findings as a bordered table, `columns` wide at most where it can be:
/// IDs are cut to their first eight characters (any unique start is accepted
/// back), status and severity are coloured, and titles and targets share the
/// width left over, shortened with … to keep each row on one line.
pub(crate) fn findings_table(findings: &[Finding], columns: usize) -> String {
    const HEADERS: [&str; 6] = ["ID", "STATUS", "SEVERITY", "CONF", "TITLE", "TARGET"];
    // A border and two spaces of padding per column, plus the closing border.
    const FRAME: usize = 3 * HEADERS.len() + 1;
    let mut rows = findings
        .iter()
        .map(|finding| {
            [
                terminal_text(&finding.id.chars().take(8).collect::<String>()),
                terminal_text(&finding.status),
                terminal_text(finding.severity.as_deref().unwrap_or("-")),
                finding
                    .confidence
                    .map_or_else(|| "-".to_owned(), |value| format!("{value:.2}")),
                terminal_text(&finding.title),
                terminal_text(&finding.target),
            ]
        })
        .collect::<Vec<_>>();
    let mut widths: [usize; 6] = std::array::from_fn(|column| {
        rows.iter()
            .map(|row| row[column].width())
            .chain([HEADERS[column].len()])
            .max()
            .unwrap_or(0)
    });
    // TITLE and TARGET share the room left; the target gets at most 40% of it.
    let room = columns.saturating_sub(widths[..4].iter().sum::<usize>() + FRAME);
    widths[5] = widths[5].min((room * 2 / 5).max(HEADERS[5].len()));
    widths[4] = widths[4].min(room.saturating_sub(widths[5]).max(HEADERS[4].len()));
    for row in &mut rows {
        for column in [4, 5] {
            row[column] = shorten(&row[column], widths[column]);
        }
    }
    let border = |left: &str, middle: &str, right: &str| {
        let segments = widths.map(|width| "─".repeat(width + 2));
        format!("{DIM}{left}{}{right}{DIM:#}", segments.join(middle))
    };
    let line = |cells: [String; 6], styles: [Style; 6]| {
        let mut text = format!("{DIM}│{DIM:#}");
        for ((cell, style), width) in cells.iter().zip(styles).zip(widths) {
            let padding = " ".repeat(width - cell.width());
            text.push_str(&format!(" {style}{cell}{style:#}{padding} {DIM}│{DIM:#}"));
        }
        text
    };
    let mut table = vec![
        border("╭", "┬", "╮"),
        line(HEADERS.map(str::to_owned), [Style::new().bold(); 6]),
        border("├", "┼", "┤"),
    ];
    for row in rows {
        let status = match row[1].as_str() {
            "needs-review" => AMBER,
            "approved" | "submitted" | "acknowledged" | "fixed" | "disclosed" => GREEN,
            _ => DIM,
        };
        let severity = match row[2].as_str() {
            "critical" | "high" => RED.bold(),
            "medium" | "moderate" => AMBER,
            _ => DIM,
        };
        let plain = Style::new();
        table.push(line(row, [DIM, status, severity, plain, plain, DIM]));
    }
    table.push(border("╰", "┴", "╯"));
    table.join("\n")
}

/// `text` cut to at most `limit` columns, ending in … when shortened.
fn shorten(text: &str, limit: usize) -> String {
    if text.width() <= limit {
        return text.to_owned();
    }
    let (mut shortened, mut width) = (String::new(), 0);
    for character in text.chars() {
        let columns = character.width().unwrap_or(0);
        if width + columns > limit - 1 {
            break;
        }
        width += columns;
        shortened.push(character);
    }
    shortened.push('…');
    shortened
}

fn parse_input(line: &str) -> Result<Input, &'static str> {
    let line = line.trim();
    let command = line.strip_prefix('/').unwrap_or(line);
    Ok(match command {
        "" => Input::Empty,
        "quit" | "exit" | "q" => Input::Quit,
        "help" | "?" => Input::Help,
        "status" => Input::Status,
        "clear" => Input::Clear,
        _ => Input::Command(split_words(command)?),
    })
}

/// Splits a line into arguments: whitespace separates them and single or double
/// quotes keep spaces in one. Backslashes are literal, for Windows paths.
fn split_words(line: &str) -> Result<Vec<String>, &'static str> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut quote = None;
    for character in line.chars() {
        match quote {
            Some(open) if character == open => quote = None,
            Some(_) => word.push(character),
            None if matches!(character, '"' | '\'') => {
                quote = Some(character);
                in_word = true;
            }
            None if character.is_whitespace() => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            None => {
                word.push(character);
                in_word = true;
            }
        }
    }
    if quote.is_some() {
        return Err("a quote is not closed");
    }
    if in_word {
        words.push(word);
    }
    Ok(words)
}

fn shorten_home(directory: &Path) -> String {
    match home_dir().and_then(|home| directory.strip_prefix(home).ok().map(Path::to_owned)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~{MAIN_SEPARATOR}{}", rest.display()),
        None => directory.display().to_string(),
    }
}

/// The checked-out branch of the repository containing `directory`, if any.
fn git_branch(directory: &Path) -> Option<String> {
    let head = directory
        .ancestors()
        .find_map(|folder| std::fs::read_to_string(folder.join(".git").join("HEAD")).ok())?;
    head.trim()
        .strip_prefix("ref: refs/heads/")
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_words_with_quotes_and_literal_backslashes() {
        assert_eq!(
            split_words(r#"scan repo "C:\My Projects\app" --offline"#).unwrap(),
            ["scan", "repo", r"C:\My Projects\app", "--offline"]
        );
        assert_eq!(
            split_words("  findings   list ").unwrap(),
            ["findings", "list"]
        );
        assert_eq!(split_words("review ''").unwrap(), ["review", ""]);
        assert!(split_words(r#"scan repo "unclosed"#).is_err());
    }

    #[test]
    fn reads_shell_commands_with_or_without_a_slash() {
        assert_eq!(parse_input("  \n"), Ok(Input::Empty));
        for quit in ["/quit", "exit", "q"] {
            assert_eq!(parse_input(quit), Ok(Input::Quit));
        }
        assert_eq!(parse_input("?"), Ok(Input::Help));
        assert_eq!(parse_input("/status"), Ok(Input::Status));
        assert_eq!(
            parse_input("/scan repo ."),
            Ok(Input::Command(vec![
                "scan".into(),
                "repo".into(),
                ".".into()
            ]))
        );
        assert_eq!(
            parse_input("review"),
            Ok(Input::Command(vec!["review".into()]))
        );
        // clap's own help subcommand is passed through.
        assert_eq!(
            parse_input("help scan"),
            Ok(Input::Command(vec!["help".into(), "scan".into()]))
        );
    }

    #[test]
    fn banner_fits_ninety_columns_in_colour_and_without() {
        for colour in [false, true] {
            let lines = banner(&Theme { colour });
            assert_eq!(lines.len(), 9);
            for line in &lines {
                let plain = anstream::adapter::strip_str(line).to_string();
                assert!(plain.chars().count() <= 90, "{plain}");
                assert_eq!(line.contains('\u{1b}'), colour && !plain.trim().is_empty());
            }
            assert!(lines[8].contains(env!("CARGO_PKG_VERSION")));
        }
    }

    #[test]
    fn findings_table_fits_the_terminal_with_short_ids() {
        let finding = |id: &str, title: &str| Finding {
            id: id.to_owned(),
            title: title.to_owned(),
            target: "./project/src/settings.py".to_owned(),
            status: "needs-review".to_owned(),
            severity: Some("high".to_owned()),
            confidence: Some(0.8),
            ..Finding::default()
        };
        let findings = [
            finding(
                "1e5e29b5-9bed-4155-9446-9ecb797eb0cc",
                "O'Brien's \"café\" page (日本語 ok)",
            ),
            finding(
                "e4cbceb2-9225-4e33-91f0-2fec37c7ba7a",
                &"Very long title ".repeat(10),
            ),
            finding(
                "8cb11ebe-0616-4a8b-b8f5-d1598ccef685",
                "Hostile \u{1b}[31mRED",
            ),
        ];
        for columns in [80, 120] {
            let table = findings_table(&findings, columns);
            assert!(table.contains('\u{1b}'), "colours are added for terminals");
            let plain = anstream::adapter::strip_str(&table).to_string();
            let lines = plain.lines().collect::<Vec<_>>();
            assert_eq!(lines.len(), 7);
            // Every row as wide as the border, and the border within the terminal.
            assert!(
                lines.iter().all(|line| line.width() == lines[0].width()),
                "{plain}"
            );
            assert!(lines[0].width() <= columns, "{columns}: {plain}");
            assert!(plain.contains("│ 1e5e29b5 │") && !plain.contains("9bed-4155"));
            assert!(plain.contains("Very long") && plain.contains('…'));
            assert!(!plain.contains('\u{1b}'));
        }
        // A wide terminal shows long text in full.
        let wide = anstream::adapter::strip_str(&findings_table(&findings, 250)).to_string();
        assert!(wide.contains(&"Very long title ".repeat(10).trim_end().to_owned()));
        assert!(wide.contains("Hostile \\u{1b}[31mRED"));
    }

    #[test]
    fn shortens_by_terminal_columns_including_emoji() {
        // Each clock takes two columns, so 23 of them and … fill 47 of 48 columns.
        let shortened = shorten(&"⏰".repeat(30), 48);
        assert_eq!(shortened, format!("{}…", "⏰".repeat(23)));
        assert_eq!(shorten("日本語", 6), "日本語");
        assert_eq!(shorten("日本語 ok", 6), "日本…");
    }

    #[test]
    fn finds_the_branch_of_the_enclosing_repository() {
        let root = std::env::temp_dir().join(format!("bugraiser-branch-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(root.join("src/deep")).unwrap();
        std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/feature/x\n").unwrap();
        assert_eq!(
            git_branch(&root.join("src/deep")),
            Some("feature/x".to_owned())
        );
        std::fs::write(root.join(".git/HEAD"), "0123456789abcdef\n").unwrap();
        assert_eq!(git_branch(&root), None);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
