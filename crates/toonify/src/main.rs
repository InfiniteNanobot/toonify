use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufWriter, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use toonify::{Error, Options};

const HELP: &str = "toonify 0.1.0 — deterministic JSON to TOON\n\nUsage: toonify [OPTIONS] [FILE]\n\nArguments:\n  [FILE]                JSON file (otherwise piped/redirected stdin)\n\nOptions:\n  -r, --root <PATH>      Dot-separated object/array path\n  -f, --fields <FIELDS>  Comma-separated object-array fields\n  -i, --indent <NUM>     Spaces per level, 1..256 [default: 2]\n      --stats           Print byte/token statistics to stderr\n  -h, --help            Print help\n  -V, --version         Print version\n\nUse -- before a filename beginning with a hyphen.\n";

struct Cli {
    file: Option<PathBuf>,
    options: Options,
    stats: bool,
    help: bool,
    version: bool,
}

fn cli(args: impl IntoIterator<Item = OsString>) -> Result<Cli, Error> {
    let mut args = args.into_iter();
    let mut file = None;
    let mut root = None;
    let mut fields = None;
    let mut indent = 2;
    let mut stats = false;
    let mut help = false;
    let mut version = false;
    let mut positional = false;
    let mut seen = HashSet::new();
    while let Some(arg) = args.next() {
        if !positional && arg == "--" {
            positional = true;
            continue;
        }
        if !positional && arg.as_encoded_bytes().starts_with(b"-") && arg != "-" {
            let text = arg
                .to_str()
                .ok_or_else(|| Error::new(1, "options must be valid UTF-8"))?;
            let (name, inline) = if !text.starts_with("--")
                && text.len() > 2
                && matches!(text.as_bytes().get(1), Some(b'r' | b'f' | b'i'))
            {
                let value = &text[2..];
                (
                    &text[..2],
                    Some(value.strip_prefix('=').unwrap_or(value).to_owned()),
                )
            } else if let Some((name, value)) = text.split_once('=') {
                (name, Some(value.to_owned()))
            } else {
                (text, None)
            };
            let canonical = match name {
                "-r" | "--root" => "root",
                "-f" | "--fields" => "fields",
                "-i" | "--indent" => "indent",
                "--stats" => "stats",
                "-h" | "--help" => "help",
                "-V" | "--version" => "version",
                _ => return Err(Error::new(1, format!("unknown option {name:?}"))),
            };
            if !seen.insert(canonical) {
                return Err(Error::new(1, format!("duplicate option {name}")));
            }
            if matches!(canonical, "root" | "fields" | "indent") {
                let value = inline
                    .or_else(|| args.next().and_then(|s| s.into_string().ok()))
                    .ok_or_else(|| Error::new(1, format!("{name} requires a UTF-8 value")))?;
                match canonical {
                    "root" => root = Some(value),
                    "fields" => fields = Some(value),
                    _ => {
                        if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                            return Err(Error::new(1, "indent must be an integer from 1 to 256"));
                        }
                        indent = value.parse().map_err(|_| {
                            Error::new(1, "indent must be an integer from 1 to 256")
                        })?;
                    }
                }
            } else {
                if inline.is_some() {
                    return Err(Error::new(1, format!("{name} does not accept a value")));
                }
                match canonical {
                    "stats" => stats = true,
                    "help" => help = true,
                    _ => version = true,
                }
            }
        } else if file.replace(PathBuf::from(arg)).is_some() {
            return Err(Error::new(1, "only one input file is allowed"));
        }
    }
    Ok(Cli {
        file,
        options: Options::new(root.as_deref(), fields.as_deref(), indent)?,
        stats,
        help,
        version,
    })
}

fn run() -> Result<(), Error> {
    let cli = cli(std::env::args_os().skip(1))?;
    let stdout = io::stdout();
    let mut output = BufWriter::new(stdout.lock());
    if cli.help || cli.version {
        let text = if cli.help { HELP } else { "toonify 0.1.0\n" };
        output
            .write_all(text.as_bytes())
            .and_then(|()| output.flush())
            .map_err(|e| Error::new(4, format!("stdout write failed: {e}")))?;
        return Ok(());
    }
    let metrics = if let Some(path) = cli.file {
        let mut input = File::open(&path)
            .map_err(|e| Error::new(1, format!("cannot open {}: {e}", path.display())))?;
        toonify::convert(&mut input, &mut output, &cli.options)?
    } else {
        let stdin = io::stdin();
        if stdin.is_terminal() {
            return Err(Error::new(
                1,
                "no input file and stdin is an interactive terminal",
            ));
        }
        toonify::convert(&mut stdin.lock(), &mut output, &cli.options)?
    };
    if cli.stats {
        let mut stderr = io::stderr().lock();
        stderr
            .write_all(toonify::stats(&metrics).as_bytes())
            .and_then(|()| stderr.flush())
            .map_err(|e| Error::new(4, format!("stderr write failed: {e}")))?;
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let mut stderr = io::stderr().lock();
            let _ = writeln!(stderr, "toonify: {}", error.message);
            if error.code == 1 {
                let _ = stderr.write_all(HELP.as_bytes());
            }
            ExitCode::from(error.code)
        }
    }
}
