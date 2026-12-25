use std::process::Command;

/// Launches an interactive user terminal emulator running `cmd` and waits for Enter before closing.
pub fn run_in_terminal(cmd: &str) -> Result<&'static str, String> {
    let wrapped = format!(
        "printf '\\033[1;36m[sysvet]\\033[0m Running: %s\\n\\n' {quoted}; {cmd}; echo; read -r -p 'Press Enter to close...' _",
        quoted = shell_single_quote(cmd)
    );

    let candidates: &[(&str, &[&str])] = &[
        ("konsole", &["-e", "bash", "-c"]),
        ("kitty", &["bash", "-c"]),
        ("alacritty", &["-e", "bash", "-c"]),
        ("ghostty", &["-e", "bash", "-c"]),
        ("wezterm", &["start", "--", "bash", "-c"]),
        ("foot", &["bash", "-c"]),
        ("gnome-terminal", &["--", "bash", "-c"]),
        ("xfce4-terminal", &["-e"]),
        ("xterm", &["-e", "bash", "-c"]),
    ];

    for (term, prefix) in candidates {
        if !command_exists(term) {
            continue;
        }
        let mut command = Command::new(term);
        if *term == "xfce4-terminal" {
            command.args(*prefix).arg(format!("bash -c {}", shell_single_quote(&wrapped)));
        } else {
            command.args(*prefix).arg(&wrapped);
        }
        if command.spawn().is_ok() {
            return Ok(term);
        }
    }

    Err("No supported terminal emulator found (tried konsole, kitty, alacritty, ghostty, wezterm, foot, gnome-terminal, xfce4-terminal, xterm)".to_string())
}

fn command_exists(program: &str) -> bool {
    Command::new("which")
        .arg(program)
        .output()
        .is_ok_and(|o| o.status.success())
}

fn shell_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
