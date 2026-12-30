//! What the environment decides at the start. See docs/decisions/0004-endpoint-override.md.

use cloud_gcp::{Cloud, Endpoint, FixedToken, Gcloud, GivenToken, TokenSource};
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

/// Whose login the app uses.
#[derive(Debug, PartialEq)]
pub enum Login {
    /// The gcloud installed on this Mac.
    Gcloud,
    /// A named binary.
    GcloudAt(PathBuf),
    /// None at all: a made-up token for the test endpoint.
    MadeUp,
    /// The secret of the stand-in that the app started itself.
    Secret(String),
}

pub struct Config {
    pub endpoint: Endpoint,
    pub login: Login,
    pub data_dir: PathBuf,
}

impl Config {
    pub fn read(get: impl Fn(&str) -> Option<OsString>) -> Result<Self, String> {
        let endpoint = match get("GCLOUD_UI_ENDPOINT") {
            Some(base) => Endpoint::local(&base.to_string_lossy()).map_err(|e| e.to_string())?,
            None => Endpoint::google(),
        };
        let login = match get("GCLOUD_UI_GCLOUD") {
            Some(path) => Login::GcloudAt(path.into()),
            None if endpoint.is_google() => Login::Gcloud,
            None => Login::MadeUp,
        };
        let data_dir = get("GCLOUD_UI_DATA_DIR").map_or_else(
            || {
                let home = PathBuf::from(get("HOME").or_else(|| get("USERPROFILE")).unwrap_or_default());
                crate::store::default_dir(&home, !endpoint.is_google())
            },
            PathBuf::from,
        );
        Ok(Self {
            endpoint,
            login,
            data_dir,
        })
    }

    pub fn cloud(self) -> Cloud {
        let auth: Arc<dyn TokenSource> = match self.login {
            Login::Gcloud => Arc::new(Gcloud::installed()),
            Login::GcloudAt(path) => Arc::new(Gcloud::at(path)),
            Login::MadeUp => Arc::new(FixedToken),
            Login::Secret(secret) => Arc::new(GivenToken(secret)),
        };
        Cloud::new(self.endpoint, auth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(vars: &'static [(&str, &str)]) -> Result<Config, String> {
        Config::read(|name| vars.iter().find(|(n, _)| *n == name).map(|(_, v)| v.into()))
    }

    #[test]
    fn the_test_endpoint_never_runs_the_real_gcloud() {
        let c = read(&[("GCLOUD_UI_ENDPOINT", "http://127.0.0.1:8790"), ("HOME", "/Users/ada")]).unwrap();
        assert_eq!(c.login, Login::MadeUp);
        assert!(c.data_dir.ends_with("gcloud-ui-test"), "real settings stay untouched");
        let c = read(&[("HOME", "/Users/ada")]).unwrap();
        assert_eq!(c.login, Login::Gcloud);
        assert!(c.data_dir.ends_with("gcloud-ui"));
    }

    #[test]
    fn an_endpoint_elsewhere_stops_the_start() {
        assert!(read(&[("GCLOUD_UI_ENDPOINT", "https://evil.example")]).is_err());
        assert!(read(&[("GCLOUD_UI_ENDPOINT", "http://127.0.0.1.evil.example")]).is_err());
    }
}
