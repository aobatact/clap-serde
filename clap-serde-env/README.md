# clap-serde-env

Parse command line arguments with a [clap-serde](https://crates.io/crates/clap-serde) definition
(TOML, JSON or YAML), and run a program with the result as environment variables.

This lets shell scripts use the argument parsing of [clap](https://crates.io/crates/clap)
(help, validation and error messages) without writing `getopts` by hand.

```sh
cargo install clap-serde-env
```

## Usage

```text
clap-serde-env [OPTIONS] <CONFIG> <PROGRAM> [ARGS]...
```

All the arguments after `PROGRAM` (including `--help`) are parsed with the definition in `CONFIG`.
Then `PROGRAM` is run with the environment variables (with `exec` on Unix).
`--help`, `--version` and the parse errors are handled by clap, and `PROGRAM` is not run in that case.

For example, with `backup.toml`:

```toml
name = "backup"
about = "Back up the files"

[[args]]
[args.target]
required = true
help = "Directory to back up"

[[args]]
[args.verbose]
short = "v"
action = "count"

[[args]]
[args.exclude]
long = "exclude"
action = "append"
```

a wrapper script `backup`:

```sh
#!/bin/sh
exec clap-serde-env /path/to/backup.toml /path/to/backup-impl.sh "$@"
```

and `backup-impl.sh`:

```sh
#!/bin/sh
echo "target: $ARG_TARGET (verbose: $ARG_VERBOSE)"
# ARG_EXCLUDE is not set if --exclude is not given
if [ -n "${ARG_EXCLUDE+x}" ]; then
    printf '%s\n' "$ARG_EXCLUDE" | while read -r pattern; do
        echo "exclude: $pattern"
    done
fi
```

```console
$ backup -vv --exclude '*.tmp' --exclude '*.log' /home
target: /home (verbose: 2)
exclude: *.tmp
exclude: *.log
$ backup --help
Back up the files

Usage: backup [OPTIONS] <target>
...
```

## Variables

| arg | variable |
| - | - |
| `set_true` / `set_false` | `true` or `false` |
| `count` | the number |
| others | the value. Multiple values are joined by the separator (newline by default) |
| not given and no default value | not set |
| help / version | not set |

- The name is `<PREFIX><ID>`, where the id is uppercased and the characters other than
  ASCII alphanumerics are replaced with `_` (e.g. `in-file` → `ARG_IN_FILE`).
- The name of the subcommand is `<PREFIX>SUBCOMMAND`, and the args of the subcommand use the prefix
  `<PREFIX><SUBCOMMAND NAME>_` (e.g. `ARG_REMOTE_ADD_NAME` for the arg `name` of `remote-add`).

## Options

| option | description |
| - | - |
| `--prefix <PREFIX>` | Prefix of the variables. `ARG_` by default, so as not to overwrite variables like `PATH`. |
| `--separator <SEPARATOR>` | Separator for multiple values. Newline by default. |
| `--format <FORMAT>` | `toml`, `json` or `yaml`. Inferred from the extension of `CONFIG` by default. |

## License

MIT OR Apache-2.0
