//! Executables: the implementation side of a differential test.

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use tpt_mathica_counterexample::Val;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecError {
    /// The command could not be started.
    Spawn(String),
    /// The command exceeded its time limit.
    Timeout,
    /// The command exited with an error status.
    Exit { code: Option<i32>, stderr: String },
    /// The output was not a number or `true`/`false`.
    BadOutput(String),
}

impl std::fmt::Display for ExecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExecError::Spawn(e) => write!(f, "could not start the implementation: {e}"),
            ExecError::Timeout => write!(f, "the implementation timed out"),
            ExecError::Exit { code, stderr } => {
                write!(f, "the implementation exited with {code:?}: {}", stderr.trim())
            }
            ExecError::BadOutput(o) => {
                write!(f, "expected a number or true/false, got `{}`", o.trim())
            }
        }
    }
}

impl std::error::Error for ExecError {}

/// Something that computes a result from `Nat` arguments.
pub trait Executable {
    fn call(&self, args: &[u128]) -> Result<Val, ExecError>;
}

/// An in-process Rust function.
pub struct ClosureExec<F: Fn(&[u128]) -> Val>(pub F);

impl<F: Fn(&[u128]) -> Val> Executable for ClosureExec<F> {
    fn call(&self, args: &[u128]) -> Result<Val, ExecError> {
        Ok((self.0)(args))
    }
}

/// An external program. Arguments are appended to `prefix` as decimal strings,
/// one process per call. The program must print a number, or `true` or `false`,
/// on stdout.
#[derive(Debug, Clone)]
pub struct CommandExec {
    pub prefix: Vec<String>,
    pub timeout: Duration,
}

impl CommandExec {
    /// Split a command line on whitespace: `python impl.py`.
    pub fn from_command_line(line: &str, timeout: Duration) -> Result<Self, ExecError> {
        let prefix: Vec<String> = line.split_whitespace().map(String::from).collect();
        if prefix.is_empty() {
            return Err(ExecError::Spawn("empty command".into()));
        }
        Ok(CommandExec { prefix, timeout })
    }
}

impl Executable for CommandExec {
    fn call(&self, args: &[u128]) -> Result<Val, ExecError> {
        let mut cmd = Command::new(&self.prefix[0]);
        cmd.args(&self.prefix[1..])
            .args(args.iter().map(u128::to_string))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| ExecError::Spawn(e.to_string()))?;

        // Drain both pipes on their own threads so a chatty child cannot block.
        let mut out_pipe = child.stdout.take();
        let mut err_pipe = child.stderr.take();
        let out_t = thread::spawn(move || {
            let mut s = String::new();
            if let Some(p) = out_pipe.as_mut() {
                let _ = p.read_to_string(&mut s);
            }
            s
        });
        let err_t = thread::spawn(move || {
            let mut s = String::new();
            if let Some(p) = err_pipe.as_mut() {
                let _ = p.read_to_string(&mut s);
            }
            s
        });

        let deadline = Instant::now() + self.timeout;
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break st,
                Ok(None) => {
                    if Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(ExecError::Timeout);
                    }
                    thread::sleep(Duration::from_millis(2));
                }
                Err(e) => return Err(ExecError::Spawn(e.to_string())),
            }
        };
        let stdout = out_t.join().unwrap_or_default();
        let stderr = err_t.join().unwrap_or_default();
        if !status.success() {
            return Err(ExecError::Exit {
                code: status.code(),
                stderr,
            });
        }
        parse_output(&stdout)
    }
}

/// Parse the implementation's stdout.
pub fn parse_output(s: &str) -> Result<Val, ExecError> {
    let t = s.trim();
    match t {
        "true" => Ok(Val::Bool(true)),
        "false" => Ok(Val::Bool(false)),
        _ => t
            .parse::<u128>()
            .map(Val::Nat)
            .map_err(|_| ExecError::BadOutput(t.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_numbers_and_booleans() {
        assert_eq!(parse_output("42\n"), Ok(Val::Nat(42)));
        assert_eq!(parse_output(" true "), Ok(Val::Bool(true)));
        assert!(matches!(parse_output("nope"), Err(ExecError::BadOutput(_))));
    }

    #[test]
    fn closure_executable_calls_function() {
        let e = ClosureExec(|a: &[u128]| Val::Nat(a[0] + a[1]));
        assert_eq!(e.call(&[2, 3]), Ok(Val::Nat(5)));
    }
}
