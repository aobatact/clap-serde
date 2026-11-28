use clap::{Parser, ValueEnum};
use clap_serde_env::{env_vars, EnvOptions};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Parse the arguments with a clap-serde definition and run a program with the result
/// as environment variables.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Prefix of the environment variables.
    #[arg(long, default_value = "ARG_")]
    prefix: String,

    /// Separator to join the values of an arg with multiple values.
    #[arg(long, default_value = "\n", hide_default_value = true)]
    separator: OsString,

    /// Format of the definition. Inferred from the extension if omitted.
    #[arg(long, value_enum)]
    format: Option<Format>,

    /// Definition of the command (TOML, JSON or YAML) for clap-serde.
    config: PathBuf,

    /// Program to run with the environment variables, and the arguments to parse with the definition.
    /// All the arguments after PROGRAM (including `--help`) are parsed with the definition.
    #[arg(
        value_names = ["PROGRAM", "ARGS"],
        required = true,
        num_args = 1..,
        trailing_var_arg = true,
        allow_hyphen_values = true
    )]
    program_and_args: Vec<OsString>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Toml,
    Json,
    Yaml,
}

impl Format {
    fn from_path(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()? {
            "toml" => Some(Format::Toml),
            "json" => Some(Format::Json),
            "yaml" | "yml" => Some(Format::Yaml),
            _ => None,
        }
    }
}

fn load(path: &Path, format: Option<Format>) -> Result<clap::Command, String> {
    let format = format.or_else(|| Format::from_path(path)).ok_or_else(|| {
        format!(
            "cannot infer the format of {}. Use --format.",
            path.display()
        )
    })?;
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let wrap: Result<clap_serde::CommandWrap, String> = match format {
        Format::Toml => toml::from_str(&text).map_err(|e| e.to_string()),
        Format::Json => serde_json::from_str(&text).map_err(|e| e.to_string()),
        Format::Yaml => serde_yaml::from_str(&text).map_err(|e| e.to_string()),
    };
    wrap.map(Into::into)
        .map_err(|e| format!("invalid definition in {}: {e}", path.display()))
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let mut rest = cli.program_and_args.into_iter();
    let program_name = rest.next().expect("PROGRAM is required");
    let command = match load(&cli.config, cli.format) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("clap-serde-env: {e}");
            return ExitCode::from(2);
        }
    };

    // Prints the help, the version or the error and exits, as clap does.
    let name = command.get_name().to_string();
    let matches = command
        .clone()
        .get_matches_from(std::iter::once(OsString::from(name)).chain(rest));

    let options = EnvOptions {
        prefix: cli.prefix,
        separator: cli.separator,
    };
    let mut program = std::process::Command::new(&program_name);
    program.envs(env_vars(&command, &matches, &options));
    run(program, &program_name)
}

#[cfg(unix)]
fn run(mut program: std::process::Command, name: &OsString) -> ExitCode {
    use std::os::unix::process::CommandExt;
    // `exec` returns only on failure.
    let e = program.exec();
    eprintln!("clap-serde-env: cannot run {}: {e}", name.to_string_lossy());
    ExitCode::from(127)
}

#[cfg(not(unix))]
fn run(mut program: std::process::Command, name: &OsString) -> ExitCode {
    match program.status() {
        Ok(status) => match status.code() {
            Some(code) => ExitCode::from(code.clamp(0, 255) as u8),
            None => ExitCode::FAILURE,
        },
        Err(e) => {
            eprintln!("clap-serde-env: cannot run {}: {e}", name.to_string_lossy());
            ExitCode::from(127)
        }
    }
}
