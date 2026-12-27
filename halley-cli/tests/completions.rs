use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_halleyctl"))
        .args(args)
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("XDG_RUNTIME_DIR")
        .output()
        .unwrap()
}

fn stdout(args: &[&str]) -> String {
    let output = run(args);
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn help_and_errors_follow_cli_conventions() {
    let help = stdout(&["completions"]);
    assert!(help.contains("halleyctl completions bash|zsh|fish"));
    for flag in ["-h", "--help"] {
        assert_eq!(stdout(&["completions", flag]), help);
        assert!(stdout(&[flag]).contains("completions"));
    }
    for args in [
        &["tcsh"][..],
        &["--bad"],
        &["bash", "fish"],
        &["zsh", "--json"],
    ] {
        let output = run(&[&["completions"][..], args].concat());
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.starts_with("halleyctl: "));
        assert!(error.contains(args.last().unwrap()));
        assert!(error.contains("Usage: halleyctl"));
    }
}

#[test]
fn scripts_cover_the_public_cli_without_a_session() {
    let help = stdout(&["--help"]);
    let commands = help
        .split_once("Commands:\n")
        .unwrap()
        .1
        .split_once("\n\n")
        .unwrap()
        .0;
    for (shell, registration) in [
        ("bash", "complete -F _halleyctl halleyctl"),
        ("zsh", "compdef _halleyctl halleyctl"),
        ("fish", "complete -c halleyctl"),
    ] {
        let script = stdout(&["completions", shell]);
        assert_eq!(script, stdout(&["completions", shell]));
        assert!(script.contains(registration));
        assert!(script.ends_with('\n'));
        let tokens: Vec<_> = script
            .split(|c: char| c.is_whitespace() || c == '\'')
            .collect();
        for command in commands
            .lines()
            .map(|line| line.split_whitespace().next().unwrap())
        {
            assert!(tokens.contains(&command), "{shell}: {command}");
        }
        for word in "-h --help -V --version -o --output -c --config --json --silent --rect --distance bash fish zsh drop-behind fetch-behind pick-up put-down send-back geometry workspaces windows screen fullscreen maximize resize toggle transfer verify version".split_whitespace() {
            assert!(tokens.contains(&word), "{shell}: {word}");
        }
    }
}

#[test]
fn scripts_offer_only_commands_that_exist() {
    let help = stdout(&["--help"]);
    let script = stdout(&["completions", "bash"]);
    let offered = script
        .split_once("'') choices='")
        .unwrap()
        .1
        .split_once('\'')
        .unwrap()
        .0;
    for word in offered.split(' ') {
        // `node` is the old name of `window`, which the help leaves out.
        let known = word == "node" || help.contains(&format!("\n  {word} "));
        assert!(word.starts_with('-') || known, "{word}");
    }
}

fn check_shell(shell: &str, args: &[&str], checks: &str) {
    let script = stdout(&["completions", shell]);
    let setup = if shell == "zsh" {
        r#"expected=--distance
compdef() { [[ $1 == _halleyctl && $2 == halleyctl ]] }
compadd() { [[ " $* " == *" $expected "* ]] }"#
    } else {
        ""
    };
    let result = Command::new(shell)
        .args(args)
        .arg(format!("{setup}\n{script}\n{checks}"))
        .output();
    if let Err(error) = &result
        && error.kind() == std::io::ErrorKind::NotFound
    {
        eprintln!("skipping runtime check, {shell} is not installed");
        return;
    }
    let output = result.unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[test]
fn bash_completes_in_context() {
    check_shell(
        "bash",
        &["--noprofile", "--norc", "-c"],
        r#"
check() {
    local expected=$1
    shift
    COMP_WORDS=(halleyctl "$@")
    COMP_CWORD=$(($#))
    _halleyctl
    [[ " ${COMPREPLY[*]} " == *" $expected "* ]] || {
        echo "expected $expected for $*, got ${COMPREPLY[*]}" >&2
        exit 1
    }
}
check completions comp
check --version --v
check fish completions f
check region capture r
check --rect capture region --r
check --silent capture window 42 --s
check --output dpms on --o
check --config config edit --c
check --json portal version --j
check --json workspace list --j
check --json window info focused --j
check --distance window move right latest --d
check --distance node move up --d
check --output window move to -30 20 --o
check left tiling move l
check toggle pins t
check all carry put-down a
check screen events windows s
check latest browse bring l
check --output pins show --o
check right monitor transfer r
check fit zoom f
check down pan d
check --output window move to 0 0 --
[[ " ${COMPREPLY[*]} " != *--distance* ]] || exit 1
check --silent capture screen --
[[ " ${COMPREPLY[*]} " != *--rect* ]]
"#,
    );
}

#[test]
fn fish_completes_in_context() {
    check_shell(
        "fish",
        &["--no-config", "-c"],
        r#"
contains -- fish (complete -C 'halleyctl completions f'); or exit 1
contains -- --rect (complete -C 'halleyctl capture region --r'); or exit 1
contains -- --json (complete -C 'halleyctl window list --j'); or exit 1
"#,
    );
}

#[test]
fn zsh_completes_in_context() {
    check_shell(
        "zsh",
        &["-f", "-c"],
        r#"
words=(halleyctl window move left --d)
CURRENT=5
_halleyctl || exit 1
words=(halleyctl completions f)
CURRENT=3
expected=fish
_halleyctl
"#,
    );
}
