//! An S3-compatible bucket (R2, AWS S3, B2, MinIO): SigV4 presigned requests
//! (rusty-s3) over HTTPS (ureq on rustls, the bucket's certificate checked by
//! the operating system's own store of authorities). The archive puts, gets and lists; it
//! has no way to delete, so nothing it uploaded can be lost by its hand. A
//! bucket's public address (R2's r2.dev or a domain of its own) is read with
//! plain GETs and no keys, so anyone can take what the founder's archive put
//! there without loading any node.

use n333_run_std::socks::Via;
use rusty_s3::actions::ListObjectsV2;
use rusty_s3::{Credentials, S3Action, UrlStyle};
use std::sync::{Arc, RwLock};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use std::time::Duration;

/// How the bucket is reached: as the node dials (`crate::node::status` sets it
/// at each look), so under Tor or the VPN lock the uploads go the same way and
/// while that way is down nothing goes.
static ROUTE: RwLock<Via> = RwLock::new(Via::Direct);

/// Sets how the bucket is reached from now on.
pub(crate) fn set_route(via: Via) {
    if let Ok(mut r) = ROUTE.write() {
        *r = via;
    }
}

/// How long a presigned request stays good: long enough for a slow upload.
const SIGNED_FOR: Duration = Duration::from_secs(3600);

/// How long one request may take in all.
const REQUEST: Duration = Duration::from_secs(600);

/// The most bytes one object read may bring.
const MAX_OBJECT: u64 = 64 << 30;

/// What the archive does with a bucket. A store for tests stands in for it.
pub(crate) trait Store {
    /// Writes `body` as object `key` (replacing one of that name).
    fn put(&self, key: &str, body: &[u8]) -> Result<(), String>;
    /// Every object under `prefix`: its key and size.
    fn list(&self, prefix: &str) -> Result<Vec<(String, u64)>, String>;
    /// Object `key`, `None` when there is none.
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, String>;
}

/// A bucket at an endpoint.
pub(crate) struct Bucket {
    bucket: rusty_s3::Bucket,
    creds: Credentials,
}

impl Bucket {
    /// The bucket `name` at `endpoint` (`https://...`; `http://` only for a
    /// stand-in in a test network), in `region` (`auto` for R2).
    pub(crate) fn new(endpoint: &str, name: &str, region: &str, key: &str, secret: &str) -> Result<Self, String> {
        let url: url::Url = endpoint.parse().map_err(|e| format!("{endpoint}: {e}"))?;
        let bucket = rusty_s3::Bucket::new(url, UrlStyle::Path, name.to_string(), region.to_string()).map_err(|e| format!("{endpoint}: {e}"))?;
        Ok(Self { bucket, creds: Credentials::new(key, secret) })
    }
}

fn status_error(what: &str, code: u16) -> String {
    format!("{what}: HTTP {code}")
}

/// A client that goes the way [`ROUTE`] says now; none while that way is down.
fn agent() -> Result<ureq::Agent, String> {
    let proxy = match ROUTE.read().map_or(Via::Down, |r| *r) {
        Via::Direct => None,
        // socks5h: the name is looked up at the other end, never here.
        Via::Socks(p) => Some(ureq::Proxy::new(&format!("socks5h://{p}")).map_err(|e| e.to_string())?),
        Via::Down => return Err("the node's way out is down (Tor not ready, or the VPN off)".into()),
    };
    // The system's store of authorities rather than a list fixed in this
    // program, which goes stale as authorities are added and retired.
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    Ok(ureq::Agent::config_builder().timeout_global(Some(REQUEST)).http_status_as_error(false).proxy(proxy).tls_config(tls).build().into())
}

/// GETs object `key` at `url`: `None` when there is none.
fn read_object(agent: &ureq::Agent, url: &str, key: &str) -> Result<Option<Vec<u8>>, String> {
    let mut r = agent.get(url).call().map_err(|e| format!("{key}: {e}"))?;
    match r.status().as_u16() {
        404 => Ok(None),
        s if (200..300).contains(&s) => r.body_mut().with_config().limit(MAX_OBJECT).read_to_vec().map(Some).map_err(|e| format!("{key}: {e}")),
        s => Err(status_error(key, s)),
    }
}

/// A bucket read at its public address: no keys, no listing, no writing.
pub(crate) struct Public {
    base: String,
}

impl Public {
    /// The bucket whose objects are at `base`/KEY (`https://...`; `http://`
    /// only for a stand-in in a test network).
    pub(crate) fn new(base: &str) -> Result<Self, String> {
        let url: url::Url = base.parse().map_err(|e| format!("{base}: {e}"))?;
        if !matches!(url.scheme(), "https" | "http") || url.host_str().is_none() {
            return Err(format!("{base}: not a web address"));
        }
        Ok(Self { base: base.trim_end_matches('/').to_string() })
    }
}

impl Store for Public {
    fn put(&self, key: &str, _: &[u8]) -> Result<(), String> {
        Err(format!("{key}: a public address is read only"))
    }

    fn list(&self, prefix: &str) -> Result<Vec<(String, u64)>, String> {
        Err(format!("list {prefix}: a public address cannot be listed"))
    }

    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, String> {
        read_object(&agent()?, &format!("{}/{key}", self.base), key)
    }
}

impl Store for Bucket {
    fn put(&self, key: &str, body: &[u8]) -> Result<(), String> {
        let url = self.bucket.put_object(Some(&self.creds), key).sign(SIGNED_FOR);
        let r = agent()?.put(url.as_str()).send(body).map_err(|e| format!("{key}: {e}"))?;
        if r.status().is_success() { Ok(()) } else { Err(status_error(key, r.status().as_u16())) }
    }

    fn list(&self, prefix: &str) -> Result<Vec<(String, u64)>, String> {
        let mut out = Vec::new();
        let mut token: Option<String> = None;
        loop {
            let mut action = self.bucket.list_objects_v2(Some(&self.creds));
            action.with_prefix(prefix);
            if let Some(t) = &token {
                action.with_continuation_token(t.clone());
            }
            let url = action.sign(SIGNED_FOR);
            let mut r = agent()?.get(url.as_str()).call().map_err(|e| format!("list {prefix}: {e}"))?;
            if !r.status().is_success() {
                return Err(status_error(&format!("list {prefix}"), r.status().as_u16()));
            }
            let text = r.body_mut().with_config().limit(16 << 20).read_to_string().map_err(|e| format!("list {prefix}: {e}"))?;
            let page = ListObjectsV2::parse_response(&text).map_err(|e| format!("list {prefix}: {e}"))?;
            out.extend(page.contents.into_iter().map(|c| (c.key, c.size.unwrap_or(0))));
            match page.next_continuation_token {
                Some(t) => token = Some(t),
                None => return Ok(out),
            }
        }
    }

    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, String> {
        read_object(&agent()?, self.bucket.get_object(Some(&self.creds), key).sign(SIGNED_FOR).as_str(), key)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// The presigned GET of the AWS SigV4 documentation ("Authenticating
    /// Requests: Using Query Parameters"), signed by the library: the known-good
    /// control that the signing this archive relies on is SigV4.
    #[test]
    fn signs_the_documented_presigned_request() {
        let url: url::Url = "https://s3.amazonaws.com".parse().unwrap();
        let bucket = rusty_s3::Bucket::new(url, UrlStyle::VirtualHost, "examplebucket", "us-east-1").unwrap();
        let creds = Credentials::new("AKIAIOSFODNN7EXAMPLE", "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY"); // secret-scan: allow the AWS documentation example key
        let time = "2013-05-24T00:00:00Z".parse().unwrap();
        let signed = bucket.get_object(Some(&creds), "test.txt").sign_with_time(Duration::from_secs(86400), &time);
        let sig = signed.query_pairs().find(|(k, _)| k == "X-Amz-Signature").map(|(_, v)| v.to_string()).unwrap();
        assert_eq!(sig, "aeeed9bbccd4d02ee5c0109b86d86835f995330da4c265957d157751f604d404");
    }

    /// A public address read over TLS the system's store checks: the release's
    /// manifest on GitHub, through its redirect to the file server; and a
    /// certificate no store should take, refused. Over the internet, so only on
    /// asking: `cargo test -- --ignored`.
    #[test]
    #[ignore = "reaches github.com and badssl.com"]
    fn public_addresses_come_over_tls_the_system_checks() {
        let release = Public::new("https://github.com/needmoretruth/333/releases/download/v0.33.3").unwrap();
        let bytes = release.get("333-manifest.txt").unwrap().unwrap();
        assert!(bytes.starts_with(b"333-manifest 1\n"), "{}", String::from_utf8_lossy(&bytes));
        let e = Public::new("https://untrusted-root.badssl.com").unwrap().get("x").unwrap_err();
        assert!(e.to_lowercase().contains("certificate"), "{e}");
    }
}
