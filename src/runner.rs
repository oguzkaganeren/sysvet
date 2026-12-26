use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::Instant;

const MAX_LOG_LINES: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    Idle,
    Running,
    Succeeded,
    Failed(i32),
}

#[derive(Debug, Clone)]
pub struct CommandStep {
    pub label: String,
    pub command: String,
    pub requires_root: bool,
}

#[derive(Debug, Clone)]
pub struct TaskSpec {
    pub title: String,
    pub steps: Vec<CommandStep>,
}

#[derive(Debug, Clone)]
pub struct RunnerState {
    pub title: String,
    pub status: TaskStatus,
    pub lines: Vec<String>,
    pub started_at: Option<Instant>,
    pub finished_elapsed_ms: Option<u64>,
    pub current_step: usize,
    pub total_steps: usize,
}

impl Default for RunnerState {
    fn default() -> Self {
        Self {
            title: String::new(),
            status: TaskStatus::Idle,
            lines: Vec::new(),
            started_at: None,
            finished_elapsed_ms: None,
            current_step: 0,
            total_steps: 0,
        }
    }
}

impl RunnerState {
    pub fn elapsed_secs(&self) -> f32 {
        if let Some(ms) = self.finished_elapsed_ms {
            ms as f32 / 1000.0
        } else if let Some(started) = self.started_at {
            started.elapsed().as_secs_f32()
        } else {
            0.0
        }
    }

    fn push_line(&mut self, line: String) {
        if self.lines.len() >= MAX_LOG_LINES {
            self.lines.remove(0);
        }
        self.lines.push(line);
    }
}

#[derive(Clone)]
pub struct TaskHandle {
    pub state: Arc<Mutex<RunnerState>>,
    pub cancel_flag: Arc<AtomicBool>,
}

impl TaskHandle {
    pub fn snapshot(&self) -> RunnerState {
        self.state
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    pub fn is_running(&self) -> bool {
        self.state
            .lock()
            .is_ok_and(|s| s.status == TaskStatus::Running)
    }

    #[allow(dead_code)]
    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }
}

pub fn spawn_task(spec: TaskSpec) -> TaskHandle {
    let total_steps = spec.steps.len();
    let state = Arc::new(Mutex::new(RunnerState {
        title: spec.title.clone(),
        status: TaskStatus::Running,
        lines: Vec::new(),
        started_at: Some(Instant::now()),
        finished_elapsed_ms: None,
        current_step: 0,
        total_steps,
    }));
    let cancel_flag = Arc::new(AtomicBool::new(false));

    let state_bg = Arc::clone(&state);
    let cancel_bg = Arc::clone(&cancel_flag);

    thread::spawn(move || {
        let started = Instant::now();
        let (user_steps, root_steps): (Vec<_>, Vec<_>) =
            spec.steps.into_iter().partition(|s| !s.requires_root);

        let mut overall_rc: i32 = 0;
        let mut completed: usize = 0;

        for step in user_steps {
            if cancel_bg.load(Ordering::SeqCst) {
                if let Ok(mut st) = state_bg.lock() {
                    st.push_line("==> Task cancelled by user.".to_string());
                }
                overall_rc = 130;
                break;
            }
            completed += 1;
            if let Ok(mut st) = state_bg.lock() {
                st.current_step = completed;
                st.push_line(format!("==> {}", step.label));
            }
            let rc = run_streaming("bash", &["-c", &step.command], &state_bg);
            if rc != 0 && overall_rc == 0 {
                overall_rc = rc;
            }
        }

        if !root_steps.is_empty() && !cancel_bg.load(Ordering::SeqCst) {
            let mut script_parts = vec!["rc=0".to_string()];
            for step in &root_steps {
                let banner = format!("printf '\\n==> %s\\n' {}", shell_quote(&step.label));
                script_parts.push(banner);
                script_parts.push(format!("({}) || rc=$?", step.command));
            }
            script_parts.push("exit $rc".to_string());
            let combined_script = script_parts.join("\n");

            if let Ok(mut st) = state_bg.lock() {
                st.current_step = completed + 1;
                st.push_line(format!(
                    "==> Requesting administrator authorization for {} step(s)...",
                    root_steps.len()
                ));
            }

            let rc = run_streaming("pkexec", &["sh", "-c", &combined_script], &state_bg);
            if (rc == 126 || rc == 127)
                && let Ok(mut st) = state_bg.lock()
            {
                st.push_line("Authentication cancelled or pkexec unavailable.".to_string());
            }
            if rc != 0 && overall_rc == 0 {
                overall_rc = rc;
            }
            completed += root_steps.len();
        }

        let elapsed_ms = started.elapsed().as_millis() as u64;
        if let Ok(mut st) = state_bg.lock() {
            st.current_step = completed.min(st.total_steps);
            st.finished_elapsed_ms = Some(elapsed_ms);
            st.status = if overall_rc == 0 {
                st.push_line(format!(
                    "==> Completed successfully in {:.1}s.",
                    elapsed_ms as f32 / 1000.0
                ));
                TaskStatus::Succeeded
            } else {
                st.push_line(format!(
                    "==> Finished with exit code {overall_rc} ({:.1}s).",
                    elapsed_ms as f32 / 1000.0
                ));
                TaskStatus::Failed(overall_rc)
            };
        }
    });

    TaskHandle { state, cancel_flag }
}

fn run_streaming(program: &str, args: &[&str], state: &Arc<Mutex<RunnerState>>) -> i32 {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(err) => {
            if let Ok(mut st) = state.lock() {
                st.push_line(format!("ERROR: Failed to launch {program}: {err}"));
            }
            return 127;
        }
    };

    let stdout_handle = child.stdout.take().map(|out| {
        let st_clone = Arc::clone(state);
        thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if let Ok(mut st) = st_clone.lock() {
                    st.push_line(line);
                }
            }
        })
    });

    let stderr_handle = child.stderr.take().map(|err| {
        let st_clone = Arc::clone(state);
        thread::spawn(move || {
            for line in BufReader::new(err).lines().map_while(Result::ok) {
                if let Ok(mut st) = st_clone.lock() {
                    st.push_line(line);
                }
            }
        })
    });

    let status = child.wait();
    if let Some(h) = stdout_handle {
        let _ = h.join();
    }
    if let Some(h) = stderr_handle {
        let _ = h.join();
    }

    match status {
        Ok(s) => s.code().unwrap_or(1),
        Err(err) => {
            if let Ok(mut st) = state.lock() {
                st.push_line(format!("ERROR: Failed waiting for {program}: {err}"));
            }
            1
        }
    }
}

/// POSIX single-quote escaping for safe shell command construction.
pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn is_valid_unit_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'@' | b'_' | b'.' | b':' | b'-'))
}

pub fn is_valid_pkg_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'@' | b'.' | b'_' | b'+' | b'-'))
}

pub fn is_valid_snapshot_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_digit())
}

pub fn is_valid_config_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

/// Returns true only if `path` resolves strictly inside `home` and is not a sensitive config root.
pub fn is_safe_user_delete_path(path: &Path, home: &Path) -> bool {
    let Ok(canon_home) = home.canonicalize() else {
        return false;
    };
    let Ok(canon_path) = path.canonicalize() else {
        return false;
    };
    if !canon_path.starts_with(&canon_home) || canon_path == canon_home {
        return false;
    }
    let Ok(rel) = canon_path.strip_prefix(&canon_home) else {
        return false;
    };
    let Some(first) = rel.components().next() else {
        return false;
    };
    let top = first.as_os_str().to_string_lossy();
    !matches!(
        top.as_ref(),
        ".ssh" | ".gnupg" | ".config" | ".pki" | ".local"
    ) || rel.components().count() >= 2 && top == ".local"
        && rel
            .components()
            .nth(1)
            .is_some_and(|c| c.as_os_str() != "share" || rel.components().count() >= 3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn shell_quote_escapes_single_quotes() {
        assert_eq!(shell_quote("simple"), "'simple'");
        assert_eq!(shell_quote("it's a test"), "'it'\\''s a test'");
        assert_eq!(shell_quote("a; rm -rf /"), "'a; rm -rf /'");
    }

    #[test]
    fn validates_unit_pkg_and_snapshot_ids() {
        assert!(is_valid_unit_name("NetworkManager.service"));
        assert!(is_valid_unit_name("user@1000.service"));
        assert!(!is_valid_unit_name("../bad"));
        assert!(!is_valid_unit_name("foo;id"));
        assert!(!is_valid_unit_name("-flag"));

        assert!(is_valid_pkg_name("linux-cachyos"));
        assert!(is_valid_pkg_name("libc++"));
        assert!(!is_valid_pkg_name("foo bar"));
        assert!(!is_valid_pkg_name("--noconfirm"));

        assert!(is_valid_snapshot_id("42"));
        assert!(!is_valid_snapshot_id("42;rm"));
        assert!(!is_valid_snapshot_id(""));
    }

    #[test]
    fn safe_user_delete_path_checks_boundaries() {
        let base = std::env::temp_dir().join(format!("sysvet_safe_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let cache = base.join(".cache/foo");
        let ssh = base.join(".ssh");
        let config = base.join(".config");
        fs::create_dir_all(&cache).unwrap();
        fs::create_dir_all(&ssh).unwrap();
        fs::create_dir_all(&config).unwrap();

        assert!(is_safe_user_delete_path(&cache, &base));
        assert!(!is_safe_user_delete_path(&base, &base));
        assert!(!is_safe_user_delete_path(&ssh, &base));
        assert!(!is_safe_user_delete_path(&config, &base));
        assert!(!is_safe_user_delete_path(Path::new("/etc"), &base));

        let _ = fs::remove_dir_all(&base);
    }
}
