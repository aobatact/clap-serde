//! Convert the result of parsing with a [`clap::Command`] into environment variables.
//!
//! See the README for the command line tool `clap-serde-env`.
use clap::{ArgAction, ArgMatches, Command};
use std::ffi::{OsStr, OsString};

/// Options for the names and values of the environment variables.
#[derive(Debug, Clone)]
pub struct EnvOptions {
    /// Prepended to the names of all the variables.
    pub prefix: String,
    /// Joins the values of an arg which has multiple values.
    pub separator: OsString,
}

impl Default for EnvOptions {
    fn default() -> Self {
        Self {
            prefix: "ARG_".into(),
            separator: "\n".into(),
        }
    }
}

/// Convert an id or a subcommand name to a part of a variable name:
/// uppercase, and the characters other than ASCII alphanumerics are replaced with `_`.
pub fn var_name(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// The environment variables for the matches of `command`.
///
/// - Each arg is `<prefix><ID>`.
///   Flags (`set_true` / `set_false`) are `true` or `false`, `count` is the number,
///   and the other args are the values joined by the separator.
///   Args without values (not given and no default) are not included.
/// - The help and version flags are not included.
/// - The name of the subcommand is `<prefix>SUBCOMMAND`, and the args of the subcommand
///   are converted with the prefix `<prefix><SUBCOMMAND NAME>_`.
pub fn env_vars(
    command: &Command,
    matches: &ArgMatches,
    options: &EnvOptions,
) -> Vec<(String, OsString)> {
    let mut vars = Vec::new();
    collect(command, matches, &options.prefix, options, &mut vars);
    vars
}

fn collect(
    command: &Command,
    matches: &ArgMatches,
    prefix: &str,
    options: &EnvOptions,
    vars: &mut Vec<(String, OsString)>,
) {
    for arg in command.get_arguments() {
        let id = arg.get_id().as_str();
        let name = format!("{prefix}{}", var_name(id));
        let value: Option<OsString> = match arg.get_action() {
            ArgAction::SetTrue | ArgAction::SetFalse => {
                Some(matches.get_flag(id).to_string().into())
            }
            ArgAction::Count => Some(matches.get_count(id).to_string().into()),
            ArgAction::Help | ArgAction::HelpShort | ArgAction::HelpLong | ArgAction::Version => {
                None
            }
            _ => matches
                .get_raw(id)
                .map(|values| join(values, &options.separator)),
        };
        if let Some(value) = value {
            vars.push((name, value));
        }
    }
    if let Some((sub_name, sub_matches)) = matches.subcommand() {
        vars.push((format!("{prefix}SUBCOMMAND"), sub_name.into()));
        if let Some(sub) = command.find_subcommand(sub_name) {
            let sub_prefix = format!("{prefix}{}_", var_name(sub_name));
            collect(sub, sub_matches, &sub_prefix, options, vars);
        }
    }
}

fn join<'a>(values: impl Iterator<Item = &'a OsStr>, separator: &OsStr) -> OsString {
    let mut s = OsString::new();
    for (i, v) in values.enumerate() {
        if i > 0 {
            s.push(separator);
        }
        s.push(v);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Arg;

    fn vars(command: Command, args: &[&str]) -> Vec<(String, String)> {
        let matches = command.clone().try_get_matches_from(args).unwrap();
        let mut command = command;
        command.build();
        env_vars(&command, &matches, &EnvOptions::default())
            .into_iter()
            .map(|(k, v)| (k, v.into_string().unwrap()))
            .collect()
    }

    fn get<'a>(vars: &'a [(String, String)], name: &str) -> Option<&'a str> {
        vars.iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    #[test]
    fn values() {
        let c = Command::new("app")
            .arg(Arg::new("in-file").long("in-file"))
            .arg(Arg::new("mode").long("mode").default_value("fast"))
            .arg(Arg::new("unset").long("unset"))
            .arg(Arg::new("flag").long("flag").action(ArgAction::SetTrue))
            .arg(Arg::new("off").long("off").action(ArgAction::SetTrue))
            .arg(Arg::new("verbose").short('v').action(ArgAction::Count))
            .arg(Arg::new("tag").long("tag").action(ArgAction::Append))
            .arg(Arg::new("rest").num_args(1..).trailing_var_arg(true));
        let v = vars(
            c,
            &[
                "app",
                "--in-file",
                "a b",
                "--flag",
                "-vv",
                "--tag",
                "x",
                "--tag",
                "y",
                "r1",
                "-r2",
            ],
        );
        assert_eq!(get(&v, "ARG_IN_FILE"), Some("a b"));
        assert_eq!(get(&v, "ARG_MODE"), Some("fast"));
        assert_eq!(get(&v, "ARG_UNSET"), None);
        assert_eq!(get(&v, "ARG_FLAG"), Some("true"));
        assert_eq!(get(&v, "ARG_OFF"), Some("false"));
        assert_eq!(get(&v, "ARG_VERBOSE"), Some("2"));
        assert_eq!(get(&v, "ARG_TAG"), Some("x\ny"));
        assert_eq!(get(&v, "ARG_REST"), Some("r1\n-r2"));
        // help and version are not included
        assert!(v.iter().all(|(k, _)| k != "ARG_HELP" && k != "ARG_VERSION"));
    }

    #[test]
    fn subcommands() {
        let c = Command::new("app")
            .arg(Arg::new("global").long("global").action(ArgAction::SetTrue))
            .subcommand(
                Command::new("remote-add")
                    .arg(Arg::new("name").required(true))
                    .subcommand(Command::new("nested").arg(Arg::new("x").long("x"))),
            );
        let v = vars(c, &["app", "remote-add", "origin", "nested", "--x", "1"]);
        assert_eq!(get(&v, "ARG_GLOBAL"), Some("false"));
        assert_eq!(get(&v, "ARG_SUBCOMMAND"), Some("remote-add"));
        assert_eq!(get(&v, "ARG_REMOTE_ADD_NAME"), Some("origin"));
        assert_eq!(get(&v, "ARG_REMOTE_ADD_SUBCOMMAND"), Some("nested"));
        assert_eq!(get(&v, "ARG_REMOTE_ADD_NESTED_X"), Some("1"));
    }

    #[test]
    fn options() {
        let c = Command::new("app").arg(Arg::new("tag").long("tag").action(ArgAction::Append));
        let matches = c
            .clone()
            .try_get_matches_from(["app", "--tag", "a", "--tag", "b"])
            .unwrap();
        let opts = EnvOptions {
            prefix: "MY_".into(),
            separator: ",".into(),
        };
        assert_eq!(
            env_vars(&c, &matches, &opts),
            vec![("MY_TAG".to_string(), OsString::from("a,b"))]
        );
    }
}
