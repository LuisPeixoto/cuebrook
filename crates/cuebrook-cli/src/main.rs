//! `cuebrook`, for a terminal and for other programs. It works on a library of its own that lasts as long as the command, so it never touches the
//! one of the app, that can be open.

mod plugin;
mod say;
mod work;

use std::io::{BufReader, BufWriter};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};

/// Speech into text, and text into any language, on your own computer.
#[derive(Parser)]
#[command(name = "cuebrook", version, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    order: Order,
}

#[derive(Subcommand)]
enum Order {
    /// Transcribe files, and translate and export them if you want
    Transcribe(Transcribe),
    /// Convert or list subtitles
    Convert(Convert),
    /// See, download and remove models
    Models {
        #[command(subcommand)]
        order: Option<Models>,
    },
    /// Make and check plugins
    Plugin {
        #[command(subcommand)]
        order: Plugin,
    },
    /// The box where a plugin runs. The app starts it
    #[command(hide = true)]
    PluginHost { code: PathBuf },
}

#[derive(Args)]
pub struct Transcribe {
    /// Audio and video files
    #[arg(required = true)]
    pub files: Vec<PathBuf>,
    /// A model that is installed. Without it, the best one that is
    #[arg(long)]
    pub model: Option<String>,
    /// The language that is spoken, such as pt. Without it, it is found
    #[arg(long)]
    pub language: Option<String>,
    /// Tell who speaks: "auto", or how many people there are
    #[arg(long, value_name = "auto|N", value_parser = people)]
    pub speakers: Option<People>,
    /// Languages to translate to, with commas, such as pt-BR,es
    #[arg(long, value_delimiter = ',')]
    pub translate: Vec<String>,
    /// Files to make, with commas: txt, srt, vtt, ass, ssa, sbv, csv, json, docx, pdf, xlsx
    #[arg(long, value_delimiter = ',', default_value = "srt")]
    pub export: Vec<String>,
    /// Where the files go. Without it, beside each original
    #[arg(long, value_name = "FOLDER")]
    pub out: Option<PathBuf>,
    /// Names to expect, with commas
    #[arg(long, default_value = "")]
    pub names: String,
    /// Say what happens as lines of JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum People {
    Auto,
    Some(usize),
}

fn people(text: &str) -> Result<People, String> {
    match (text, text.parse()) {
        ("auto", _) => Ok(People::Auto),
        (_, Ok(count @ 1..=20)) => Ok(People::Some(count)),
        _ => Err("it is \"auto\", or a number from 1 to 20".into()),
    }
}

#[derive(Args)]
pub struct Convert {
    /// Subtitles in any format and encoding
    pub file: PathBuf,
    /// Where to write. The end of the name says the format
    pub out: PathBuf,
}

#[derive(Subcommand)]
pub enum Models {
    /// The models that there are, and which ones are here
    List,
    /// Bring a model
    Get { id: String },
    /// Bring the models that are in a folder, such as the one of the full installation
    Bring { folder: PathBuf },
    /// Take a model away
    Remove { id: String },
}

#[derive(Subcommand)]
pub enum Plugin {
    /// Start a plugin from a template
    New {
        folder: PathBuf,
        /// transcription, translation, speakers, audio, export or ai
        #[arg(long = "type", default_value = "export")]
        kind: String,
    },
    /// Make the key that signs your plugins. Keep it secret
    Key { file: PathBuf },
    /// Put a folder in a .cueplugin file
    Pack {
        folder: PathBuf,
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
        /// The key that signs it
        #[arg(long, value_name = "FILE")]
        key: Option<PathBuf>,
    },
    /// Check a .cueplugin file or a folder, and run it with an example
    Check { path: PathBuf },
}

fn main() -> ExitCode {
    let done = match Cli::parse().order {
        Order::Transcribe(ask) => work::transcribe(&ask),
        Order::Convert(ask) => work::convert(&ask),
        Order::Models { order } => work::models(&order.unwrap_or(Models::List)),
        Order::Plugin { order } => plugin::run(&order),
        Order::PluginHost { code } => {
            let input = BufReader::new(std::io::stdin());
            let output = BufWriter::new(std::io::stdout());
            std::fs::read(code)
                .map_err(|error| error.to_string())
                .and_then(|code| cuebrook_plugins::cage::run(&code, cuebrook_plugins::cage::MEMORY, input, output))
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    use super::*;

    #[test]
    fn the_orders_are_well_made_and_a_mistake_is_said_before_anything_starts() {
        Cli::command().debug_assert();
        let read = |text: &str| Cli::try_parse_from(text.split(' '));
        let Order::Transcribe(ask) =
            read("cuebrook transcribe a.mp4 b.wav --speakers auto --translate pt-BR,es --export srt,docx")
                .unwrap()
                .order
        else {
            panic!("another order")
        };
        assert_eq!(
            (ask.files.len(), ask.speakers, ask.translate.len(), ask.export.len()),
            (2, Some(People::Auto), 2, 2)
        );
        assert_eq!(people("3"), Ok(People::Some(3)));
        for bad in [
            "cuebrook transcribe",
            "cuebrook transcribe a.mp4 --speakers 0",
            "cuebrook transcribe a.mp4 --speakers many",
            "cuebrook fly",
        ] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }
}
