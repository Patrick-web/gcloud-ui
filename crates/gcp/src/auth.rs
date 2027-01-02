//! The login. gcloud owns it; this app only borrows short-lived tokens, in memory.

use async_trait::async_trait;
use cloud_core::{CloudError, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::process::Command;
use tokio::sync::Mutex;

/// Tokens from gcloud live for up to an hour. Asking again earlier is cheap.
const TOKEN_LIFE: Duration = Duration::from_secs(45 * 60);

/// An access token. It cannot be printed by accident.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    pub fn new(secret: impl Into<String>) -> Self {
        Self(secret.into())
    }

    pub(crate) fn secret(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token([hidden])")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub email: String,
}

#[async_trait]
pub trait TokenSource: Send + Sync {
    async fn token(&self) -> Result<Token, CloudError>;
    /// Called after a 401. `refused` is the token that did not work.
    async fn refresh(&self, refused: &Token) -> Result<Token, CloudError>;
    /// Who is signed in. Fails when nobody is.
    async fn account(&self) -> Result<Account, CloudError>;
    /// Opens the browser to sign in and waits for the result.
    async fn sign_in(&self) -> Result<Account, CloudError>;
}

/// Used with the test endpoint, so the real gcloud is never run.
pub struct FixedToken;

/// A token that somebody else made up, for a stand-in that answers only who knows it.
pub struct GivenToken(pub String);

#[async_trait]
impl TokenSource for GivenToken {
    async fn token(&self) -> Result<Token, CloudError> {
        Ok(Token::new(self.0.clone()))
    }
    async fn refresh(&self, _: &Token) -> Result<Token, CloudError> {
        self.token().await
    }
    async fn account(&self) -> Result<Account, CloudError> {
        FixedToken.account().await
    }
    async fn sign_in(&self) -> Result<Account, CloudError> {
        FixedToken.sign_in().await
    }
}

#[async_trait]
impl TokenSource for FixedToken {
    async fn token(&self) -> Result<Token, CloudError> {
        Ok(Token::new("fake-token"))
    }
    async fn refresh(&self, _: &Token) -> Result<Token, CloudError> {
        self.token().await
    }
    async fn account(&self) -> Result<Account, CloudError> {
        Ok(Account {
            email: "ada@example.com".into(),
        })
    }
    async fn sign_in(&self) -> Result<Account, CloudError> {
        self.account().await
    }
}

/// Where to look for gcloud. A desktop app does not get the PATH of the shell.
pub fn gcloud_candidates(home: &Path, path: Option<&str>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::split_paths(path.unwrap_or_default())
        .filter(|d| !d.as_os_str().is_empty())
        .collect();
    dirs.extend(["google-cloud-sdk/bin", ".local/google-cloud-sdk/bin", "bin"].map(|d| home.join(d)));
    if cfg!(windows) {
        // Where the installer puts it, for one user and for everyone.
        dirs.push(home.join("AppData/Local/Google/Cloud SDK/google-cloud-sdk/bin"));
        dirs.extend(
            ["ProgramFiles", "ProgramFiles(x86)"]
                .iter()
                .filter_map(std::env::var_os)
                .map(|root| PathBuf::from(root).join("Google/Cloud SDK/google-cloud-sdk/bin")),
        );
    } else {
        dirs.extend(
            [
                "/opt/homebrew/bin",
                "/opt/homebrew/share/google-cloud-sdk/bin",
                "/opt/homebrew/Caskroom/gcloud-cli/latest/google-cloud-sdk/bin",
                "/opt/homebrew/Caskroom/google-cloud-sdk/latest/google-cloud-sdk/bin",
                "/usr/local/bin",
                "/usr/local/google-cloud-sdk/bin",
                "/usr/local/share/google-cloud-sdk/bin",
                "/usr/lib/google-cloud-sdk/bin",
                "/snap/bin",
                "/opt/google-cloud-sdk/bin",
                "/opt/local/bin",
            ]
            .map(PathBuf::from),
        );
    }
    let name = if cfg!(windows) { "gcloud.cmd" } else { "gcloud" };
    dirs.into_iter().map(|d| d.join(name)).collect()
}

pub fn find_gcloud(home: &Path, path: Option<&str>, exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    gcloud_candidates(home, path).into_iter().find(|p| exists(p))
}

/// The login of the gcloud command line tool.
pub struct Gcloud {
    /// Fixed for tests. Otherwise looked up each time, so a fresh install is noticed.
    binary: Option<PathBuf>,
    cached: Mutex<Option<(Token, Instant)>>,
}

impl Gcloud {
    pub fn installed() -> Self {
        Self {
            binary: None,
            cached: Mutex::new(None),
        }
    }

    pub fn at(binary: PathBuf) -> Self {
        Self {
            binary: Some(binary),
            cached: Mutex::new(None),
        }
    }

    fn binary(&self) -> Result<PathBuf, CloudError> {
        let found = match &self.binary {
            Some(b) => b.is_file().then(|| b.clone()),
            None => find_gcloud(
                &PathBuf::from(
                    std::env::var_os("HOME")
                        .or_else(|| std::env::var_os("USERPROFILE"))
                        .unwrap_or_default(),
                ),
                std::env::var("PATH").ok().as_deref(),
                |p| p.is_file(),
            ),
        };
        found.ok_or_else(|| CloudError::new(ErrorKind::GcloudMissing, ""))
    }

    async fn run(&self, args: &[&str]) -> Result<String, CloudError> {
        let binary = self.binary()?;
        // gcloud is a script that needs python and a few system tools.
        let mut path: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
        if cfg!(unix) {
            path.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"].map(PathBuf::from));
        }
        let path = std::env::join_paths(path).unwrap_or_default();
        let mut command = Command::new(binary);
        // The app has no console on Windows, and each call would open one.
        #[cfg(windows)]
        command.creation_flags(0x0800_0000);
        let output = command
            .args(args)
            .env("PATH", path)
            .env("CLOUDSDK_CORE_DISABLE_PROMPTS", "1")
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .output()
            .await
            .map_err(|e| CloudError::unexpected(format!("gcloud could not be started: {e}")))?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
        } else {
            Err(read_failure(&String::from_utf8_lossy(&output.stderr)))
        }
    }

    async fn fetch(&self) -> Result<Token, CloudError> {
        let token = self.run(&["auth", "print-access-token"]).await?;
        if token.is_empty() {
            return Err(CloudError::new(ErrorKind::SignedOut, ""));
        }
        Ok(Token::new(token))
    }
}

/// Turns what gcloud prints on failure into something the app can act on.
fn read_failure(stderr: &str) -> CloudError {
    let text = stderr.to_lowercase();
    let kind = if text.contains("active account") || text.contains("no credentialed accounts") {
        ErrorKind::SignedOut
    } else if text.contains("reauth") || text.contains("invalid_grant") || text.contains("refreshing auth tokens") {
        ErrorKind::SessionExpired
    } else {
        ErrorKind::Unexpected
    };
    let line = stderr.lines().find(|l| !l.trim().is_empty()).unwrap_or_default();
    CloudError::new(kind, line.trim_start_matches("ERROR: ").trim())
}

#[async_trait]
impl TokenSource for Gcloud {
    async fn token(&self) -> Result<Token, CloudError> {
        // Held while gcloud runs, so many requests at once start it only once.
        let mut cached = self.cached.lock().await;
        if let Some((token, at)) = cached.as_ref()
            && at.elapsed() < TOKEN_LIFE
        {
            return Ok(token.clone());
        }
        let token = self.fetch().await?;
        *cached = Some((token.clone(), Instant::now()));
        Ok(token)
    }

    async fn refresh(&self, refused: &Token) -> Result<Token, CloudError> {
        let mut cached = self.cached.lock().await;
        // Another request may have refreshed it already.
        if let Some((token, _)) = cached.as_ref()
            && token != refused
        {
            return Ok(token.clone());
        }
        *cached = None;
        let token = self.fetch().await?;
        *cached = Some((token.clone(), Instant::now()));
        Ok(token)
    }

    async fn account(&self) -> Result<Account, CloudError> {
        self.token().await?;
        let email = self
            .run(&["auth", "list", "--filter=status:ACTIVE", "--format=value(account)"])
            .await?;
        if email.is_empty() {
            return Err(CloudError::new(ErrorKind::SignedOut, ""));
        }
        Ok(Account { email })
    }

    async fn sign_in(&self) -> Result<Account, CloudError> {
        self.run(&["auth", "login", "--brief"]).await?;
        *self.cached.lock().await = None;
        self.account().await
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::Runtime;

    /// A stand-in for gcloud. Tests never run the real one.
    fn script(dir: &Path, body: &str) -> PathBuf {
        let path = dir.join("gcloud");
        write_program(
            &path,
            &format!("#!/bin/sh\necho \"$@\" >> {}/calls\n{body}\n", dir.display()),
        );
        path
    }

    /// Writes a file that is then run. Another process writes it: while this one has it open for
    /// writing, a test beside this one can start a program, which takes the open file along for a
    /// moment, and Linux then refuses to run it ("text file busy").
    fn write_program(path: &Path, text: &str) {
        use std::io::Write;
        let mut writer = std::process::Command::new("/bin/sh")
            .args(["-c", "cat > \"$0\" && chmod 755 \"$0\""])
            .arg(path)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        writer.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
        assert!(writer.wait().unwrap().success());
    }

    fn calls(dir: &Path) -> usize {
        std::fs::read_to_string(dir.join("calls"))
            .unwrap_or_default()
            .lines()
            .count()
    }

    #[test]
    fn gcloud_is_found_outside_the_path() {
        let home = Path::new("/Users/ada");
        let at = |wanted: &'static str| move |p: &Path| p == Path::new(wanted);
        for wanted in [
            "/Users/ada/google-cloud-sdk/bin/gcloud",
            "/opt/homebrew/bin/gcloud",
            "/usr/local/google-cloud-sdk/bin/gcloud",
        ] {
            assert_eq!(
                find_gcloud(home, Some("/usr/bin:/bin"), at(wanted)),
                Some(PathBuf::from(wanted))
            );
        }
        assert_eq!(
            find_gcloud(home, Some("/custom:/bin"), at("/custom/gcloud")),
            Some("/custom/gcloud".into())
        );
        assert_eq!(find_gcloud(home, None, |_| false), None);
    }

    #[test]
    fn tokens_never_print() {
        let token = Token::new("ya29.secret");
        assert!(!format!("{token:?}").contains("secret"));
        assert!(!format!("{:?}", Some(token)).contains("secret"));
    }

    #[test]
    fn one_token_serves_many_requests_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let g = std::sync::Arc::new(Gcloud::at(script(dir.path(), "echo tok-1")));
        Runtime::new().block_on(async {
            let all = futures::future::join_all((0..10).map(|_| g.token())).await;
            assert!(all.iter().all(|t| t.as_ref().unwrap().secret() == "tok-1"));
        });
        assert_eq!(calls(dir.path()), 1);
    }

    #[test]
    fn refresh_asks_gcloud_again_but_only_once_for_the_same_token() {
        let dir = tempfile::tempdir().unwrap();
        let g = Gcloud::at(script(
            dir.path(),
            &format!("echo tok-$(wc -l < {}/calls | tr -d ' ')", dir.path().display()),
        ));
        Runtime::new().block_on(async {
            let first = g.token().await.unwrap();
            let second = g.refresh(&first).await.unwrap();
            assert_ne!(first, second);
            assert_eq!(g.refresh(&first).await.unwrap(), second);
        });
        assert_eq!(calls(dir.path()), 2);
    }

    #[test]
    fn signed_out_missing_and_expired_are_told_apart() {
        let dir = tempfile::tempdir().unwrap();
        let rt = Runtime::new();
        let fail = |text: &str| {
            let g = Gcloud::at(script(dir.path(), &format!("echo \"{text}\" >&2; exit 1")));
            rt.block_on(g.token()).unwrap_err().kind
        };
        assert_eq!(
            fail("ERROR: (gcloud.auth.print-access-token) You do not currently have an active account selected."),
            ErrorKind::SignedOut
        );
        assert_eq!(
            fail("ERROR: There was a problem refreshing auth tokens for account ada: Reauthentication failed."),
            ErrorKind::SessionExpired
        );
        let missing = Gcloud::at(dir.path().join("nothing-here"));
        assert_eq!(rt.block_on(missing.token()).unwrap_err().kind, ErrorKind::GcloudMissing);
    }

    #[test]
    fn signing_in_is_noticed_without_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let flag = dir.path().join("signed-in");
        let g = Gcloud::at(script(
            dir.path(),
            &format!(
                "case \"$2\" in login) touch {f};; list) echo ada@example.com;; *) [ -f {f} ] && echo tok || {{ echo 'no active account' >&2; exit 1; }};; esac",
                f = flag.display()
            ),
        ));
        Runtime::new().block_on(async {
            assert_eq!(g.account().await.unwrap_err().kind, ErrorKind::SignedOut);
            assert_eq!(g.sign_in().await.unwrap().email, "ada@example.com");
            assert_eq!(g.account().await.unwrap().email, "ada@example.com");
        });
    }
}
