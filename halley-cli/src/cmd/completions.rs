use super::Action;
use std::collections::BTreeSet;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
}

pub(super) fn parse(args: &[String]) -> Result<Action, String> {
    let shell = match args.first().map(String::as_str) {
        None | Some("-h" | "--help") => return Ok(Action::CompletionsHelp),
        Some("bash") => Shell::Bash,
        Some("zsh") => Shell::Zsh,
        Some("fish") => Shell::Fish,
        Some(other) => {
            return Err(format!(
                "unknown completion shell {other:?}, expected bash, zsh or fish"
            ));
        }
    };
    if let Some(extra) = args.get(1) {
        return Err(format!("unexpected completions argument {extra:?}"));
    }
    Ok(Action::Completions(shell))
}

const DIRECTIONS: &str = "left right up down";
const SELECTORS: &str = "focused latest id: title: app:";
const OUTPUT: &str = "-o --output";

// Match the words before the cursor. A trailing * also accepts further
// arguments, so flags remain available after a selector or coordinates.
fn rules(mut add: impl FnMut(&str, &str)) {
    let commands = [
        ("outputs", "--json"),
        ("reload", ""),
        ("basics", ""),
        ("capture", "menu region screen window"),
        ("dpms", "off on toggle -o --output"),
        (
            "window",
            "list info focus move close resize fullscreen maximize pin",
        ),
        ("workspace", "list switch move"),
        (
            "tiling",
            "on off toggle tile float move rotate even drop-behind fetch-behind",
        ),
        ("browse", "open close toggle bring send-back"),
        ("carry", "pick-up put-down drawer"),
        ("pins", "show hide toggle"),
        ("zoom", "in out reset fit"),
        ("overview", "open close toggle frame"),
        ("pan", DIRECTIONS),
        ("monitor", "focus transfer"),
        ("events", ""),
        ("portal", "status version"),
        ("config", "edit verify"),
        ("completions", "bash zsh fish"),
        ("quit", ""),
    ];
    let mut root = String::from("-h --help -V --version node");
    for (name, choices) in commands {
        write!(root, " {name}").unwrap();
        if !matches!(name, "outputs" | "reload" | "quit" | "events") {
            add(name, &format!("{choices} -h --help"));
        } else if !choices.is_empty() {
            add(name, choices);
        }
    }
    add("", &root);
    let topics = super::events::TOPICS
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(" ");
    add("events*", &format!("{topics} -h --help"));
    for mode in ["menu", "screen", "region"] {
        let rect = if mode == "region" { " --rect" } else { "" };
        add(
            &format!("capture {mode}*"),
            &format!("{OUTPUT} --silent{rect}"),
        );
    }
    add("capture window*", "--silent");
    add("dpms *", &format!("on off toggle {OUTPUT}"));
    for command in ["workspace list", "window list", "window info"] {
        let selectors = if command == "window info" {
            SELECTORS
        } else {
            ""
        };
        add(
            &format!("{command}*"),
            &format!("{OUTPUT} --json {selectors}"),
        );
    }
    add("workspace switch*", OUTPUT);
    add("workspace move*", &format!("{OUTPUT} {SELECTORS}"));
    add(
        "window focus",
        &format!("{DIRECTIONS} {SELECTORS} {OUTPUT}"),
    );
    add("window move", &format!("{DIRECTIONS} to"));
    add("window move to*", &format!("{SELECTORS} {OUTPUT}"));
    add("window move *", &format!("{SELECTORS} {OUTPUT} --distance"));
    for command in ["window resize", "tiling move"] {
        add(command, DIRECTIONS);
        add(&format!("{command} *"), &format!("{SELECTORS} {OUTPUT}"));
    }
    for command in ["window fullscreen", "window maximize", "window pin"] {
        add(command, &format!("on off toggle {SELECTORS} {OUTPUT}"));
        add(&format!("{command} *"), &format!("{SELECTORS} {OUTPUT}"));
    }
    for command in [
        "window close",
        "tiling tile",
        "tiling float",
        "browse bring",
    ] {
        add(&format!("{command}*"), &format!("{SELECTORS} {OUTPUT}"));
    }
    add("window focus *", OUTPUT);
    add("browse send-back*", SELECTORS);
    add("carry pick-up", SELECTORS);
    add("carry put-down", &format!("all {SELECTORS}"));
    add("zoom fit", "");
    for command in ["zoom", "pins", "browse", "tiling"] {
        add(&format!("{command} *"), OUTPUT);
    }
    add("monitor focus", DIRECTIONS);
    add("monitor transfer", DIRECTIONS);
    add("portal *", "--json");
    add("config *", "-c --config");
}

impl Shell {
    pub fn script(self) -> String {
        let mut script = String::from(match self {
            Self::Bash => {
                r#"_halleyctl() {
    local cur="${COMP_WORDS[COMP_CWORD]}" choices=""
    local -a args=("${COMP_WORDS[@]:1:COMP_CWORD-1}")
    [[ ${args[0]:-} == node ]] && args[0]=window
    COMPREPLY=()
    case "${COMP_WORDS[COMP_CWORD-1]}" in
        -c|--config) compopt -o filenames -o default; return ;;
        -o|--output|--distance) return ;;
    esac
"#
            }
            Self::Zsh => {
                r#"#compdef halleyctl
_halleyctl() {
    local choices
    local -a args
    args=("${(@)words[2,CURRENT-1]}")
    [[ $args[1] == node ]] && args[1]=window
    case "$words[CURRENT-1]" in
        -c|--config) _files; return ;;
        -o|--output|--distance) return ;;
    esac
"#
            }
            Self::Fish => {
                r#"function __halleyctl_candidates
    set -l args (commandline -opc)
    set -e args[1]
    if test "$args[1]" = node
        set args[1] window
    end
    switch "$args[-1]"
        case -c --config
            __fish_complete_path (commandline -ct)
            return
        case -o --output --distance
            return
    end
    switch "$args"
"#
            }
        });
        if self != Self::Fish {
            script.push_str("    case \"${args[*]}\" in\n");
        }
        let mut fish_options = BTreeSet::new();
        rules(|pattern, choices| {
            let choices = choices.split_whitespace().collect::<Vec<_>>().join(" ");
            if self == Self::Fish {
                fish_options.extend(
                    choices
                        .split_whitespace()
                        .filter(|word| word.starts_with('-'))
                        .map(str::to_owned),
                );
                writeln!(
                    script,
                    "        case '{pattern}'\n            printf '%s\\n' {choices}"
                )
                .unwrap();
            } else {
                let pattern = match pattern.strip_suffix('*') {
                    Some(prefix) => format!("'{prefix}'*"),
                    None => format!("'{pattern}'"),
                };
                writeln!(script, "        {pattern}) choices='{choices}' ;;").unwrap();
            }
        });
        script.push_str(match self {
            Self::Bash => {
                r#"    esac
    mapfile -t COMPREPLY < <(compgen -W "$choices" -- "$cur")
}
complete -F _halleyctl halleyctl
"#
            }
            Self::Zsh => {
                r#"    esac
    compadd -- ${=choices}
}
if [[ $funcstack[1] != _halleyctl ]]; then
    compdef _halleyctl halleyctl
else
    _halleyctl "$@"
fi
"#
            }
            Self::Fish => {
                r#"    end
end
complete -c halleyctl -f -a '(__halleyctl_candidates | string match -rv -- "^-")'
"#
            }
        });
        // Let Fish handle option prefixes and short options natively.
        for flag in fish_options {
            let (kind, name) = match flag.strip_prefix("--") {
                Some(long) => ("-l", long),
                None => ("-s", &flag[1..]),
            };
            writeln!(script, "complete -c halleyctl -n 'contains -- {flag} (__halleyctl_candidates)' {kind} {name}").unwrap();
        }
        script
    }
}
