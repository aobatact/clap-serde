#![cfg(unix)]
//! Tests running the `clap-serde-env` binary.
use std::path::PathBuf;
use std::process::{Command, Output};

const TOML: &str = r#"
name = "myapp"
about = "my test app"
[[args]]
[args.input]
long = "input"
[[args]]
[args.verbose]
short = "v"
action = "count"
[[args]]
[args.tag]
long = "tag"
action = "append"
[[subcommands]]
[subcommands.run]
about = "run it"
[[subcommands.run.args]]
[subcommands.run.args.target]
required = true
"#;

fn write(name: &str, content: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, content).unwrap();
    path
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_clap-serde-env"))
        .args(args)
        .env_remove("ARG_INPUT")
        .output()
        .unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

/// The value of the variable in the output of `env`.
fn var(o: &Output, name: &str) -> Option<String> {
    let out = stdout(o);
    let prefix = format!("{name}=");
    let start = out.lines().position(|l| l.starts_with(&prefix))?;
    let lines: Vec<&str> = out.lines().collect();
    // values with newlines span multiple lines; collect until the next `NAME=` line
    let mut value = lines[start][prefix.len()..].to_string();
    for l in &lines[start + 1..] {
        if l.contains('=')
            && l.split('=')
                .next()
                .unwrap()
                .chars()
                .all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit())
        {
            break;
        }
        value.push('\n');
        value.push_str(l);
    }
    Some(value)
}

#[test]
fn sets_variables_and_runs_program() {
    let cfg = write("app.toml", TOML);
    let o = run(&[
        cfg.to_str().unwrap(),
        "env",
        "-vv",
        "--input",
        "a 'b' \"c\"",
        "--tag",
        "x",
        "--tag",
        "y",
        "run",
        "t1",
    ]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(var(&o, "ARG_INPUT").as_deref(), Some("a 'b' \"c\""));
    assert_eq!(var(&o, "ARG_VERBOSE").as_deref(), Some("2"));
    assert_eq!(var(&o, "ARG_TAG").as_deref(), Some("x\ny"));
    assert_eq!(var(&o, "ARG_SUBCOMMAND").as_deref(), Some("run"));
    assert_eq!(var(&o, "ARG_RUN_TARGET").as_deref(), Some("t1"));
}

#[test]
fn prefix_and_separator() {
    let cfg = write("app2.toml", TOML);
    let o = run(&[
        "--prefix",
        "MY_",
        "--separator",
        ",",
        cfg.to_str().unwrap(),
        "env",
        "--tag",
        "x",
        "--tag",
        "y",
    ]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(var(&o, "MY_TAG").as_deref(), Some("x,y"));
    assert_eq!(var(&o, "ARG_TAG"), None);
}

#[test]
fn json_and_yaml() {
    let json = write(
        "app.json",
        r#"{"name": "j", "args": [{"flag": {"long": "flag", "action": "set_true"}}]}"#,
    );
    let yaml = write(
        "app.yml",
        "name: y\nargs:\n  - flag: { long: flag, action: set_true }\n",
    );
    let other = write(
        "app.conf",
        "name: y\nargs:\n  - flag: { long: flag, action: set_true }\n",
    );
    for args in [
        vec![json.to_str().unwrap(), "env", "--flag"],
        vec![yaml.to_str().unwrap(), "env", "--flag"],
        vec!["--format", "yaml", other.to_str().unwrap(), "env", "--flag"],
    ] {
        let o = run(&args);
        assert!(o.status.success(), "{args:?}: {}", stderr(&o));
        assert_eq!(var(&o, "ARG_FLAG").as_deref(), Some("true"), "{args:?}");
    }
    let o = run(&[other.to_str().unwrap(), "env"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("--format"), "{}", stderr(&o));
}

#[test]
fn help_is_of_the_definition() {
    let cfg = write("app3.toml", TOML);
    let o = run(&[cfg.to_str().unwrap(), "env", "--help"]);
    assert!(o.status.success());
    assert!(stdout(&o).contains("my test app"), "{}", stdout(&o));
    assert!(stdout(&o).contains("Usage: myapp"), "{}", stdout(&o));
    // the program is not run
    assert!(!stdout(&o).contains("PATH="));
}

#[test]
fn errors() {
    let cfg = write("app4.toml", TOML);
    // parse error of the definition
    let o = run(&[cfg.to_str().unwrap(), "env", "--nope"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("--nope"), "{}", stderr(&o));
    // invalid definition
    let bad = write("bad.toml", "name = \"x\"\nabuot = \"typo\"\n");
    let o = run(&[bad.to_str().unwrap(), "env"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("invalid definition"), "{}", stderr(&o));
    // program not found
    let o = run(&[cfg.to_str().unwrap(), "./no-such-program-for-test"]);
    assert_eq!(o.status.code(), Some(127));
}

#[test]
fn exit_code_of_program() {
    let cfg = write("app5.toml", TOML);
    let o = run(&[cfg.to_str().unwrap(), "false"]);
    assert_eq!(o.status.code(), Some(1));
}
