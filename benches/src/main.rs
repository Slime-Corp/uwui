//! uwui's benchmarks (`docs/adr/0394-each-interface-budget-in-the-repository-of-the-code-it-judges.md`):
//! each runs a scenario of the size that uwui aims at, many times, and prints what it measured as
//! rows of a Markdown table. `benches/README.md` lists them, and says how their figures are read.
//!
//! ```sh
//! cargo run --release -p uwui-benches              # every benchmark
//! cargo run --release -p uwui-benches -- ui.tree   # those whose name starts with `ui.tree`
//! cargo run --release -p uwui-benches -- --list    # their names, and what each measures
//! cargo run -p uwui-benches -- --counters          # the counters and ratios alone, checked
//! ```

mod allocations;
mod counters;
mod editor;
mod kdl;
mod long_text;
mod look;
mod measure;
mod parts_list;
mod signals;
mod tasks;
mod text;
mod tree;
mod widgets;

use std::process::ExitCode;

use counters::Counter;
use measure::{Check, Context, Row};

/// Counts the allocations of each thread, which the benchmarks report.
#[global_allocator]
static ALLOCATOR: allocations::Counting = allocations::Counting;

/// A benchmark: its name, by which the command line selects it, what it measures, and the function
/// that measures it.
struct Benchmark {
    name: &'static str,
    about: &'static str,
    /// Whether it gives counters, which `--counters` runs it for.
    counts: bool,
    run: fn(&Context) -> Result<Vec<Row>, String>,
}

const BENCHMARKS: &[Benchmark] = &[
    Benchmark {
        name: "ui.text.labels.1k",
        about: "1 000 labels of 12 to 30 letters laid out, each on a line of its own",
        counts: false,
        run: text::labels_1k,
    },
    Benchmark {
        name: "ui.text.paragraphs",
        about: "paragraphs of 2 000 characters in seven writing systems laid out, then broken again",
        counts: false,
        run: text::paragraphs,
    },
    Benchmark {
        name: "ui.text.raster",
        about: "Latin letters, Chinese characters and emoji rasterized at 14, 32 and 64 pixels",
        counts: false,
        run: text::raster,
    },
    Benchmark {
        name: "ui.text.long",
        about: "a text of 100 000 characters: pasted in an area, a letter typed in it, streamed into a label",
        counts: true,
        run: long_text::measure,
    },
    Benchmark {
        name: "ui.tree.editor",
        about: "a tree of an editor's size, 12 500 elements: first built, one value changed, still",
        counts: true,
        run: tree::editor,
    },
    Benchmark {
        name: "ui.tree.look",
        about: "the tree of `ui.tree.editor` under the look of uwui's tests: its colours changed, its transitions, its size of text",
        counts: true,
        run: look::tree,
    },
    Benchmark {
        name: "ui.kdl.read",
        about: "uwui's reader of KDL: a document of a program's look's size, 28 kB, one of 4 MB, and 2^20 nodes",
        counts: true,
        run: kdl::read,
    },
    Benchmark {
        name: "ui.tree.list.100k",
        about: "a list of 100 000 rows, of which only those that show are built: scrolled, still",
        counts: true,
        run: tree::list,
    },
    Benchmark {
        name: "ui.widgets",
        about: "a widget written on the contract: 1 000 check boxes given again, each changed, each the same",
        counts: true,
        run: widgets::measure,
    },
    Benchmark {
        name: "ui.parts.list",
        about: "a list of 100 000 rows that each hold a check box, drawn by its crate, then by the pieces of a look",
        counts: true,
        run: parts_list::list,
    },
    Benchmark {
        name: "ui.signals",
        about: "signals: the memory of each, a screen of 40 songs that opens and closes, one label changed",
        counts: true,
        run: signals::signals,
    },
    Benchmark {
        name: "ui.tasks",
        about: "tasks: the memory of each, 1,000 that wait, 10,000 messages read, a live value, another thread's message",
        counts: true,
        run: tasks::tasks,
    },
];

const USAGE: &str =
    "usage: uwui-benches [--list | --counters | --write-counters] [<name or name prefix>...]";

/// What the command line asks.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// Every figure, as a table.
    Measure,
    /// The counters and ratios, checked against `benches/counters.txt` and their bounds.
    Check,
    /// The counters written into `benches/counters.txt`.
    Write,
}

fn main() -> ExitCode {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.iter().any(|argument| argument == "--list") {
        for benchmark in BENCHMARKS {
            let note = if benchmark.counts { " (counted)" } else { "" };
            println!("{}: {}{note}", benchmark.name, benchmark.about);
        }
        return ExitCode::SUCCESS;
    }
    let mode = match arguments.first().map(String::as_str) {
        Some("--counters") => Mode::Check,
        Some("--write-counters") => Mode::Write,
        _ => Mode::Measure,
    };
    if mode != Mode::Measure {
        arguments.remove(0);
    }
    if let Some(option) = arguments.iter().find(|argument| argument.starts_with('-')) {
        eprintln!("unknown option {option}\n{USAGE}");
        return ExitCode::FAILURE;
    }
    let selected: Vec<&Benchmark> = BENCHMARKS
        .iter()
        .filter(|benchmark| mode == Mode::Measure || benchmark.counts)
        .filter(|benchmark| {
            arguments.is_empty()
                || arguments
                    .iter()
                    .any(|prefix| benchmark.name.starts_with(prefix.as_str()))
        })
        .collect();
    if selected.is_empty() {
        let which = if mode == Mode::Measure {
            "no benchmark"
        } else {
            "no benchmark that counts"
        };
        eprintln!("{which} has a name that starts with one of {arguments:?}\n{USAGE}");
        return ExitCode::FAILURE;
    }
    let context = Context::new(mode != Mode::Measure);
    println!("{}\n", Context::machine());
    println!("| Benchmark | Measure | Value |");
    println!("|---|---|---|");
    let mut failed = false;
    let mut counted = Vec::new();
    for benchmark in &selected {
        eprintln!("running {}", benchmark.name);
        match (benchmark.run)(&context) {
            Ok(rows) => {
                for row in rows {
                    match row.check {
                        Check::None if mode != Mode::Measure => continue,
                        Check::None => {}
                        Check::Count(value) => counted.push(Counter {
                            benchmark: benchmark.name.to_owned(),
                            what: row.what.clone(),
                            value,
                        }),
                        Check::Ratio { value, at_most } => {
                            if mode == Mode::Check && row.check.over_target() {
                                eprintln!(
                                    "`{}`: {} is {value:.2}, over its target of {at_most}",
                                    benchmark.name, row.what
                                );
                                failed = true;
                            }
                        }
                    }
                    println!("| `{}` | {} | {} |", benchmark.name, row.what, row.value);
                }
            }
            Err(error) => {
                eprintln!("{} failed: {error}", benchmark.name);
                failed = true;
            }
        }
    }
    if mode != Mode::Measure && !failed && !compare(mode, &selected, &counted) {
        failed = true;
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// Compares the counters of the benchmarks `run` with those that `benches/counters.txt` records,
/// or writes them there, as `mode` asks: whether they agree, or were written.
fn compare(mode: Mode, run: &[&Benchmark], counted: &[Counter]) -> bool {
    let file = Context::root().join(counters::FILE);
    let recorded = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            eprintln!("cannot read {}: {error}", file.display());
            return false;
        }
    };
    let run: Vec<&str> = run.iter().map(|benchmark| benchmark.name).collect();
    let known: Vec<&str> = BENCHMARKS
        .iter()
        .filter(|benchmark| benchmark.counts)
        .map(|benchmark| benchmark.name)
        .collect();
    if mode == Mode::Write {
        return match counters::written(&recorded, counted, &run, &known)
            .and_then(|text| std::fs::write(&file, text).map_err(|error| error.to_string()))
        {
            Ok(()) => {
                eprintln!("wrote {}", file.display());
                true
            }
            Err(error) => {
                eprintln!("cannot write {}: {error}", file.display());
                false
            }
        };
    }
    match counters::differences(&recorded, counted, &run, &known) {
        Ok(differences) if differences.is_empty() => true,
        Ok(differences) => {
            for difference in differences {
                eprintln!("{difference}");
            }
            eprintln!(
                "a change that changes a counter on purpose writes {} again: \
                 cargo run -p uwui-benches -- --write-counters [<name>...]",
                counters::FILE
            );
            false
        }
        Err(error) => {
            eprintln!("{error}");
            false
        }
    }
}
