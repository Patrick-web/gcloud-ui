//! The stand-in that the app starts for its sample data listens on this computer, where other programs
//! and web pages can reach it too. It answers only who knows its secret.

use fakecloud::{FakeCloud, PROD};
use std::io::{Read as _, Write as _};

/// The status line of what comes back.
fn ask(cloud: &FakeCloud, method: &str, path: &str, token: Option<&str>) -> String {
    let at = cloud.url().trim_start_matches("http://").to_string();
    let mut wire = std::net::TcpStream::connect(&at).unwrap();
    let token = token
        .map(|t| format!("authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    let body = "{}";
    let request = format!(
        "{method} {path} HTTP/1.1\r\nhost: {at}\r\n{token}content-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    // All at once. A stranger is refused before the body is read, and what is written after the
    // refusal breaks the connection, answer and all: `write!` on the socket sends piece by piece.
    wire.write_all(request.as_bytes()).unwrap();
    let mut back = String::new();
    wire.read_to_string(&mut back).unwrap();
    back.lines().next().unwrap_or_default().to_string()
}

#[test]
fn only_who_knows_the_secret_is_answered() {
    let folder = tempfile::tempdir().unwrap();
    let (cloud, secret) = FakeCloud::start_private(folder.path().join("seeds"));
    let list = format!("/spanner.googleapis.com/v1/projects/{PROD}/instances");
    for token in [None, Some("fake-token"), Some("")] {
        assert!(ask(&cloud, "GET", &list, token).contains("401"), "{token:?}");
        assert!(ask(&cloud, "POST", "/__faults", token).contains("401"), "{token:?}");
    }
    assert!(ask(&cloud, "GET", &list, Some(&secret)).contains("200"));
}

#[test]
fn every_start_has_its_own_secret() {
    let folder = tempfile::tempdir().unwrap();
    let (_one, first) = FakeCloud::start_private(folder.path().into());
    let (_two, second) = FakeCloud::start_private(folder.path().into());
    assert!(first.len() >= 32 && first != second);
}
