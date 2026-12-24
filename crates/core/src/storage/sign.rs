//! Signed links (V4). Google signs the text with a key of a service account; this writes the text.

use crate::console::{encode, encode_keeping};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

/// The longest that Google allows.
pub const LONGEST_SECONDS: u32 = 7 * 24 * 3600;
const HOST: &str = "storage.googleapis.com";

pub struct Link {
    path: String,
    query: String,
    /// What has to be signed.
    pub to_sign: String,
}

fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// A link to read one file, for so many seconds from now on.
pub fn link(
    bucket: &str,
    name: &str,
    generation: Option<u64>,
    account: &str,
    now: OffsetDateTime,
    seconds: u32,
) -> Link {
    let now = now.to_offset(time::UtcOffset::UTC);
    let day = format!("{:04}{:02}{:02}", now.year(), u8::from(now.month()), now.day());
    let stamp = format!("{day}T{:02}{:02}{:02}Z", now.hour(), now.minute(), now.second());
    let scope = format!("{day}/auto/storage/goog4_request");
    let path = format!("/{bucket}/{}", encode_keeping(name, "/"));
    // In the order of the alphabet, as the signature needs it.
    let mut query = format!(
        "X-Goog-Algorithm=GOOG4-RSA-SHA256&X-Goog-Credential={}&X-Goog-Date={stamp}&X-Goog-Expires={}&X-Goog-SignedHeaders=host",
        encode(&format!("{account}/{scope}")),
        seconds.min(LONGEST_SECONDS),
    );
    if let Some(g) = generation {
        query += &format!("&generation={g}");
    }
    let request = format!("GET\n{path}\n{query}\nhost:{HOST}\n\nhost\nUNSIGNED-PAYLOAD");
    let to_sign = format!("GOOG4-RSA-SHA256\n{stamp}\n{scope}\n{}", hex(Sha256::digest(request)));
    Link { path, query, to_sign }
}

impl Link {
    pub fn finish(&self, signature: &[u8]) -> String {
        format!(
            "https://{HOST}{}?{}&X-Goog-Signature={}",
            self.path,
            self.query,
            hex(signature)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn the_text_and_the_link_have_the_parts_that_google_checks() {
        let l = link(
            "media",
            "a b/ü?.png",
            None,
            "links@shop.iam.gserviceaccount.com",
            datetime!(2026-02-03 04:05:06 UTC),
            900,
        );
        let lines: Vec<_> = l.to_sign.lines().collect();
        assert_eq!(
            lines[..3],
            [
                "GOOG4-RSA-SHA256",
                "20260203T040506Z",
                "20260203/auto/storage/goog4_request"
            ]
        );
        assert_eq!(lines[3].len(), 64);
        let url = l.finish(&[0xab, 0x01]);
        assert!(url.starts_with(
            "https://storage.googleapis.com/media/a%20b/%C3%BC%3F.png?X-Goog-Algorithm=GOOG4-RSA-SHA256&"
        ));
        assert!(url.contains(
            "X-Goog-Credential=links%40shop.iam.gserviceaccount.com%2F20260203%2Fauto%2Fstorage%2Fgoog4_request&"
        ));
        assert!(url.contains("&X-Goog-Expires=900&") && url.ends_with("&X-Goog-Signature=ab01"));
    }

    #[test]
    fn no_link_lives_longer_than_a_week() {
        let l = link("b", "n", Some(5), "a", OffsetDateTime::UNIX_EPOCH, u32::MAX);
        assert!(
            l.finish(&[])
                .contains("X-Goog-Expires=604800&X-Goog-SignedHeaders=host&generation=5&")
        );
    }
}
