//! The command line of Husk. The app runs it when it is started with arguments: `husk` alone
//! opens the window, `husk --report` or `husk -v --show all` print the report.
//!
//! The report goes to standard output, the progress to standard error. With `--report` the
//! HTML and CSV files are also written, and the HTML page is opened.

use std::ffi::OsString;
use std::io::{IsTerminal, Write};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use clap::Parser;
use husk_core::report::{self, TextOptions};
use husk_core::scanner::{self, Options};
use husk_core::{VERSION, pathutil, platform};

#[derive(Parser, Debug)]
#[command(
    name = "husk",
    about = "Lists the folders and files left behind by uninstalled programs. Read-only: it never deletes anything.",
    after_help = "Without options, husk opens its window.",
    disable_version_flag = true
)]
struct Args {
    /// Days without changes before a folder is an orphan
    #[arg(long, default_value_t = 90, value_name = "N")]
    days: i64,
    /// Skip folders found by the heuristic below N MB (0: all)
    #[arg(long = "min-mb", default_value_t = 0, value_name = "N")]
    min_mb: u64,
    /// Include system folders
    #[arg(long)]
    all: bool,
    /// Statuses to list: orphan, disposable, suspect, portable, shared, associated, ignored, or all
    #[arg(long, default_value = "orphan,disposable,suspect,portable,shared", value_name = "LIST")]
    show: String,
    /// Print the match and the notes of each folder
    #[arg(short, long)]
    verbose: bool,
    /// Write the HTML/CSV report files and open the HTML page
    #[arg(long)]
    report: bool,
    /// Parent folder of the husk_<date>_<time> report folder (with --report) [default: the temporary folder]
    #[arg(long, value_name = "DIR")]
    out: Option<String>,
    /// With --report, do not open the HTML page
    #[arg(long = "no-open")]
    no_open: bool,
    /// Folders scanned in parallel
    #[arg(long, default_value_t = 8, value_name = "N")]
    workers: usize,
    /// Print the version and exit
    #[arg(short = 'V', long)]
    version: bool,
}

/// Runs the command line with the arguments of the process (the program name first) and returns
/// the exit code.
pub fn run(args: impl IntoIterator<Item = OsString>) -> i32 {
    let args = match Args::try_parse_from(args) {
        Ok(a) => a,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() { 2 } else { 0 };
        }
    };
    if args.version {
        println!("husk {VERSION} ({}/{})", std::env::consts::OS, std::env::consts::ARCH);
        return 0;
    }
    let statuses = match report::parse_statuses(&args.show) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let opt = Options {
        days: args.days,
        min_size: args.min_mb * 1024 * 1024,
        all: args.all,
        workers: args.workers,
    };

    let printer = ProgressPrinter::new();
    let rep =
        scanner::run(opt, &|phase, done, total| printer.show(phase, done, total), &AtomicBool::new(false));
    printer.clear();
    let Ok(rep) = rep else {
        eprintln!("Scan interrupted");
        return 1;
    };

    let stdout = std::io::stdout();
    let mut w = std::io::BufWriter::new(stdout.lock());
    let text = TextOptions { statuses, verbose: args.verbose };
    if report::write_text(&mut w, &rep, &text).is_err() {
        return 1;
    }
    if !args.report {
        return 0;
    }

    let out = args.out.unwrap_or_else(report::default_dir);
    let out = std::path::absolute(&out).map_or(out, |p| p.to_string_lossy().into_owned());
    let files = match report::write(&rep, &pathutil::clean(&out), VERSION) {
        Ok(f) => f,
        Err(e) => {
            let _ = w.flush();
            eprintln!("Cannot write the report: {e}");
            return 1;
        }
    };
    let _ = report::write_file_list(&mut w, &files);
    let _ = w.flush();
    if !args.no_open
        && let Err(e) = platform::open(&files.html)
    {
        eprintln!("Cannot open the report: {e}");
    }
    0
}

/// Shows the phases of the scan on standard error: one live line on a terminal, one line per
/// phase otherwise.
struct ProgressPrinter {
    interactive: bool,
    last: Mutex<String>,
}

impl ProgressPrinter {
    fn new() -> Self {
        ProgressPrinter { interactive: std::io::stderr().is_terminal(), last: Mutex::new(String::new()) }
    }

    fn show(&self, phase: &str, done: usize, total: usize) {
        let mut last = self.last.lock().unwrap();
        let mut err = std::io::stderr().lock();
        if !self.interactive {
            if *last != phase {
                let _ = writeln!(err, "{phase}...");
            }
            *last = phase.into();
            return;
        }
        if *last != phase {
            let _ = write!(err, "\r{:60}\r", "");
            *last = phase.into();
        }
        let _ =
            if total > 0 { write!(err, "\r{phase}: {done}/{total}") } else { write!(err, "\r{phase}...") };
        let _ = err.flush();
    }

    fn clear(&self) {
        if self.interactive {
            let _ = write!(std::io::stderr(), "\r{:60}\r", "");
        }
    }
}
