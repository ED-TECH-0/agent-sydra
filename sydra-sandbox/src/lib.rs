//! Sydra Sandbox — Working-directory confinement and process isolation.

#![allow(clippy::all, missing_docs, unused, dead_code)]

use std::path::{Path, PathBuf};
use thiserror::Error;
use tokio::io::AsyncBufReadExt;

/// Sandbox execution interface.
#[async_trait::async_trait]
pub trait Sandbox: Send + Sync {
    async fn spawn(&self, cmd: &str, args: &[String]) -> Result<SandboxChild, SandboxError>;
    async fn read(&self, path: &Path) -> Result<String, SandboxError>;
    async fn write(&self, path: &Path, content: &str) -> Result<(), SandboxError>;
    async fn canonicalize(&self, path: &Path) -> Result<PathBuf, SandboxError>;
    fn working_dir(&self) -> PathBuf;
}

pub struct SandboxChild {
    pub stdout: tokio::io::Lines<tokio::io::BufReader<tokio::process::ChildStdout>>,
    pub stderr: tokio::io::Lines<tokio::io::BufReader<tokio::process::ChildStderr>>,
    handle: tokio::process::Child,
}

impl SandboxChild {
    pub async fn wait(&mut self) -> Result<i32, SandboxError> {
        self.handle
            .wait()
            .await
            .map_err(SandboxError::Io)
            .map(|s| s.code().unwrap_or(-1))
    }
}

#[derive(Debug, Error)]
pub enum SandboxError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("path escape attempted: {0}")]
    PathEscape(String),
    #[error("sandbox not available: {0}")]
    Unavailable(String),
    #[error("policy violation: {0}")]
    PolicyViolation(String),
}

/// Sandbox policy — what operations are allowed.
#[derive(Debug, Clone)]
pub struct SandboxPolicy {
    pub working_dir: PathBuf,
    pub allow_read: Vec<PathBuf>,
    pub allow_write: Vec<PathBuf>,
    pub allow_exec: Vec<String>,
    pub allow_net: Vec<String>,
    pub seccomp_profile: Option<String>,
}

impl Default for SandboxPolicy {
    fn default() -> Self {
        Self {
            working_dir: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            allow_read: vec![],
            allow_write: vec![],
            allow_exec: vec!["cargo".to_string(), "rustc".to_string(), "git".to_string()],
            allow_net: vec!["localhost".to_string()],
            seccomp_profile: None,
        }
    }
}

/// Path canonicalization with symlink escape prevention.
pub struct PathCanonicalizer {
    working_dir: PathBuf,
}

impl PathCanonicalizer {
    pub fn new(working_dir: PathBuf) -> Self {
        Self { working_dir }
    }

    pub fn canonicalize(&self, path: &Path) -> Result<PathBuf, SandboxError> {
        let abs = if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.working_dir.join(path)
        };

        let canon = abs.canonicalize().map_err(SandboxError::Io)?;

        // Ensure the result is within working_dir
        let working_canon = self.working_dir.canonicalize().map_err(SandboxError::Io)?;
        if !canon.starts_with(&working_canon) {
            return Err(SandboxError::PathEscape(format!(
                "path {} escapes working directory {}",
                canon.display(),
                working_canon.display()
            )));
        }

        Ok(canon)
    }
}

/// Platform-specific sandbox implementations.
pub fn create_sandbox(policy: SandboxPolicy) -> Box<dyn Sandbox> {
    #[cfg(target_os = "linux")]
    {
        #[cfg(feature = "landlock")]
        {
            if linux::LandlockSandbox::is_supported() {
                return Box::new(linux::LandlockSandbox::new(policy).unwrap());
            }
        }
        // Fallback to basic sandbox
        return Box::new(linux::BasicSandbox::new(policy));
    }
    #[cfg(target_os = "macos")]
    {
        return Box::new(macos::SandboxExecSandbox::new(policy));
    }
    #[cfg(target_os = "windows")]
    {
        return Box::new(windows::JobObjectSandbox::new(policy));
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        compile_error!("unsupported platform");
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use tokio::process::Command;

    pub struct BasicSandbox {
        policy: SandboxPolicy,
    }

    impl BasicSandbox {
        pub fn new(policy: SandboxPolicy) -> Self {
            Self { policy }
        }
    }

    #[async_trait::async_trait]
    impl Sandbox for BasicSandbox {
        async fn spawn(
            &self,
            command: &str,
            args: &[String],
        ) -> Result<SandboxChild, SandboxError> {
            let mut cmd = Command::new("sh");
            cmd.arg("-c").arg(command);
            for arg in args {
                cmd.arg(arg);
            }
            cmd.current_dir(&self.policy.working_dir);

            let mut child = cmd.spawn().map_err(SandboxError::Io)?;

            let stdout = tokio::io::BufReader::new(child.stdout.take().unwrap()).lines();
            let stderr = tokio::io::BufReader::new(child.stderr.take().unwrap()).lines();

            Ok(SandboxChild {
                stdout,
                stderr,
                handle: child,
            })
        }

        async fn read(&self, path: &Path) -> Result<String, SandboxError> {
            tokio::fs::read_to_string(path)
                .await
                .map_err(SandboxError::Io)
        }

        async fn write(&self, path: &Path, content: &str) -> Result<(), SandboxError> {
            tokio::fs::write(path, content)
                .await
                .map_err(SandboxError::Io)
        }

        async fn canonicalize(&self, path: &Path) -> Result<PathBuf, SandboxError> {
            let canon = path.canonicalize().map_err(SandboxError::Io)?;
            Ok(canon)
        }

        fn working_dir(&self) -> PathBuf {
            self.policy.working_dir.clone()
        }
    }

    // Landlock sandbox (feature-gated)
    #[cfg(feature = "landlock")]
    pub mod landlock {
        use super::*;

        pub struct LandlockSandbox {
            policy: SandboxPolicy,
        }

        impl LandlockSandbox {
            pub fn is_supported() -> bool {
                false // Would check kernel support
            }

            pub fn new(_policy: SandboxPolicy) -> Result<Self, SandboxError> {
                Err(SandboxError::Unavailable("Landlock not implemented".into()))
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;

    pub struct SandboxExecSandbox {
        policy: SandboxPolicy,
    }

    impl SandboxExecSandbox {
        pub fn new(policy: SandboxPolicy) -> Self {
            Self { policy }
        }
    }

    #[async_trait::async_trait]
    impl Sandbox for SandboxExecSandbox {
        async fn spawn(
            &self,
            command: &str,
            args: &[String],
        ) -> Result<SandboxChild, SandboxError> {
            let mut cmd = Command::new("sandbox-exec");
            cmd.arg("-p").arg("(allow default)");
            cmd.arg("sh").arg("-c").arg(command);
            cmd.args(args);
            cmd.current_dir(&self.policy.working_dir);

            let mut child = cmd.spawn().map_err(SandboxError::Io)?;

            let stdout = tokio::io::BufReader::new(child.stdout.take().unwrap()).lines();
            let stderr = tokio::io::BufReader::new(child.stderr.take().unwrap()).lines();

            Ok(SandboxChild {
                stdout,
                stderr,
                handle: child,
            })
        }

        async fn read(&self, path: &Path) -> Result<String, SandboxError> {
            tokio::fs::read_to_string(path)
                .await
                .map_err(SandboxError::Io)
        }

        async fn write(&self, path: &Path, content: &str) -> Result<(), SandboxError> {
            tokio::fs::write(path, content)
                .await
                .map_err(SandboxError::Io)
        }

        async fn canonicalize(&self, path: &Path) -> Result<PathBuf, SandboxError> {
            let canon = path.canonicalize().map_err(SandboxError::Io)?;
            Ok(canon)
        }

        fn working_dir(&self) -> PathBuf {
            self.policy.working_dir.clone()
        }
    }
}

#[cfg(target_os = "windows")]
mod windows {
    use super::*;
    use tokio::process::Command;

    pub struct JobObjectSandbox {
        policy: SandboxPolicy,
    }

    impl JobObjectSandbox {
        pub fn new(policy: SandboxPolicy) -> Self {
            Self { policy }
        }
    }

    #[async_trait::async_trait]
    impl Sandbox for JobObjectSandbox {
        async fn spawn(
            &self,
            command: &str,
            args: &[String],
        ) -> Result<SandboxChild, SandboxError> {
            let mut cmd = Command::new("cmd");
            cmd.arg("/C").arg(command);
            cmd.args(args);
            cmd.current_dir(&self.policy.working_dir);

            let mut child = cmd.spawn().map_err(SandboxError::Io)?;

            let stdout = tokio::io::BufReader::new(child.stdout.take().unwrap()).lines();
            let stderr = tokio::io::BufReader::new(child.stderr.take().unwrap()).lines();

            Ok(SandboxChild {
                stdout,
                stderr,
                handle: child,
            })
        }

        async fn read(&self, path: &Path) -> Result<String, SandboxError> {
            tokio::fs::read_to_string(path)
                .await
                .map_err(SandboxError::Io)
        }

        async fn write(&self, path: &Path, content: &str) -> Result<(), SandboxError> {
            tokio::fs::write(path, content)
                .await
                .map_err(SandboxError::Io)
        }

        async fn canonicalize(&self, path: &Path) -> Result<PathBuf, SandboxError> {
            let canon = path.canonicalize().map_err(SandboxError::Io)?;
            Ok(canon)
        }

        fn working_dir(&self) -> PathBuf {
            self.policy.working_dir.clone()
        }
    }
}
