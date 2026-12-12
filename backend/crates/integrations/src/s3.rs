//! Klien S3-compatible minimal (RustFS di dev; R2/S3 di prod) dengan AWS SigV4, gaya path.
//! Presigned POST memakai kebijakan `content-length-range` agar storage sendiri membatasi ukuran.

use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone)]
pub struct S3Config {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
}

impl S3Config {
    /// `S3_ENDPOINT`, `S3_BUCKET`, `S3_ACCESS_KEY`, `S3_SECRET_KEY` (+ `S3_REGION`, default `us-east-1`).
    /// Tidak lengkap -> `None` (fitur media nonaktif, bukan gagal naik).
    pub fn from_env() -> Option<Self> {
        let var = |n: &str| std::env::var(n).ok().filter(|v| !v.is_empty());
        Some(Self {
            endpoint: var("S3_ENDPOINT")?,
            region: var("S3_REGION").unwrap_or_else(|| "us-east-1".into()),
            bucket: var("S3_BUCKET")?,
            access_key: var("S3_ACCESS_KEY")?,
            secret_key: var("S3_SECRET_KEY")?,
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum S3Error {
    #[error("storage menolak (HTTP {0})")]
    Http(u16),
    #[error("jaringan: {0}")]
    Network(String),
}

#[derive(Debug, Clone)]
pub struct PresignedPost {
    pub url: String,
    /// Field form yang wajib dikirim sebelum field `file`.
    pub fields: BTreeMap<String, String>,
}

#[derive(Clone)]
pub struct S3Client {
    http: reqwest::Client,
    cfg: S3Config,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn sha_hex(b: &[u8]) -> String {
    hex(&Sha256::digest(b))
}

fn hmac(key: &[u8], data: &str) -> Vec<u8> {
    let mut m = HmacSha256::new_from_slice(key).expect("HMAC menerima kunci apa pun");
    m.update(data.as_bytes());
    m.finalize().into_bytes().to_vec()
}

/// Percent-encode RFC 3986; `keep_slash` untuk path.
fn enc(s: &str, keep_slash: bool) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b'/' if keep_slash => out.push('/'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

impl S3Client {
    pub fn new(cfg: S3Config) -> Self {
        Self {
            http: crate::http_client(),
            cfg,
        }
    }

    pub fn bucket(&self) -> &str {
        &self.cfg.bucket
    }

    fn host(&self) -> String {
        self.cfg
            .endpoint
            .split("://")
            .nth(1)
            .unwrap_or(&self.cfg.endpoint)
            .trim_end_matches('/')
            .to_owned()
    }

    fn base(&self) -> String {
        self.cfg.endpoint.trim_end_matches('/').to_owned()
    }

    fn signing_key(&self, date: &str) -> Vec<u8> {
        let k = hmac(format!("AWS4{}", self.cfg.secret_key).as_bytes(), date);
        let k = hmac(&k, &self.cfg.region);
        let k = hmac(&k, "s3");
        hmac(&k, "aws4_request")
    }

    fn scope(&self, date: &str) -> String {
        format!("{date}/{}/s3/aws4_request", self.cfg.region)
    }

    fn object_path(&self, key: &str) -> String {
        format!("/{}/{}", enc(&self.cfg.bucket, false), enc(key, true))
    }

    /// Form unggah bertanda tangan. Storage menolak berkas di luar `1..=max_bytes` atau tipe selain `content_type`.
    pub fn presign_post(
        &self,
        key: &str,
        content_type: &str,
        max_bytes: i64,
        ttl_secs: i64,
        now: DateTime<Utc>,
    ) -> PresignedPost {
        let date = now.format("%Y%m%d").to_string();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let credential = format!("{}/{}", self.cfg.access_key, self.scope(&date));
        let expiration = (now + Duration::seconds(ttl_secs))
            .format("%Y-%m-%dT%H:%M:%S.000Z")
            .to_string();
        let policy = json!({
            "expiration": expiration,
            "conditions": [
                {"bucket": self.cfg.bucket},
                {"key": key},
                {"Content-Type": content_type},
                ["content-length-range", 1, max_bytes],
                {"x-amz-algorithm": "AWS4-HMAC-SHA256"},
                {"x-amz-credential": credential},
                {"x-amz-date": amz_date},
            ]
        });
        let policy_b64 = base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            policy.to_string(),
        );
        let signature = hex(&hmac(&self.signing_key(&date), &policy_b64));
        let fields = BTreeMap::from([
            ("key".to_owned(), key.to_owned()),
            ("Content-Type".to_owned(), content_type.to_owned()),
            ("x-amz-algorithm".to_owned(), "AWS4-HMAC-SHA256".to_owned()),
            ("x-amz-credential".to_owned(), credential),
            ("x-amz-date".to_owned(), amz_date),
            ("policy".to_owned(), policy_b64),
            ("x-amz-signature".to_owned(), signature),
        ]);
        PresignedPost {
            url: format!("{}/{}", self.base(), enc(&self.cfg.bucket, false)),
            fields,
        }
    }

    /// URL baca bertanda tangan (SigV4 query) berlaku `ttl_secs` sejak `now`.
    pub fn presign_get(&self, key: &str, ttl_secs: i64, now: DateTime<Utc>) -> String {
        let date = now.format("%Y%m%d").to_string();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let credential = format!("{}/{}", self.cfg.access_key, self.scope(&date));
        let mut q = BTreeMap::from([
            ("X-Amz-Algorithm", "AWS4-HMAC-SHA256".to_owned()),
            ("X-Amz-Credential", credential),
            ("X-Amz-Date", amz_date.clone()),
            ("X-Amz-Expires", ttl_secs.to_string()),
            ("X-Amz-SignedHeaders", "host".to_owned()),
        ]);
        let query = q
            .iter()
            .map(|(k, v)| format!("{}={}", enc(k, false), enc(v, false)))
            .collect::<Vec<_>>()
            .join("&");
        let path = self.object_path(key);
        let canonical = format!(
            "GET\n{path}\n{query}\nhost:{}\n\nhost\nUNSIGNED-PAYLOAD",
            self.host()
        );
        let sts = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{}\n{}",
            self.scope(&date),
            sha_hex(canonical.as_bytes())
        );
        let sig = hex(&hmac(&self.signing_key(&date), &sts));
        q.insert("X-Amz-Signature", sig);
        let query = q
            .iter()
            .map(|(k, v)| format!("{}={}", enc(k, false), enc(v, false)))
            .collect::<Vec<_>>()
            .join("&");
        format!("{}{path}?{query}", self.base())
    }

    async fn signed(
        &self,
        method: &str,
        key: &str,
        content_type: Option<&str>,
        body: Vec<u8>,
    ) -> Result<reqwest::Response, S3Error> {
        let now = Utc::now();
        let date = now.format("%Y%m%d").to_string();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let payload = sha_hex(&body);
        let path = self.object_path(key);
        let canonical = format!(
            "{method}\n{path}\n\nhost:{}\nx-amz-content-sha256:{payload}\nx-amz-date:{amz_date}\n\nhost;x-amz-content-sha256;x-amz-date\n{payload}",
            self.host()
        );
        let sts = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{}\n{}",
            self.scope(&date),
            sha_hex(canonical.as_bytes())
        );
        let sig = hex(&hmac(&self.signing_key(&date), &sts));
        let auth = format!(
            "AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature={sig}",
            self.cfg.access_key,
            self.scope(&date)
        );
        let m = reqwest::Method::from_bytes(method.as_bytes())
            .map_err(|e| S3Error::Network(e.to_string()))?;
        let mut req = self
            .http
            .request(m, format!("{}{path}", self.base()))
            .header("x-amz-date", amz_date)
            .header("x-amz-content-sha256", payload)
            .header("authorization", auth);
        if let Some(ct) = content_type {
            req = req.header("content-type", ct);
        }
        req.body(body).send().await.map_err(|e| crate::s3_net(&e))
    }

    /// Isi objek, atau `None` bila tidak ada (404).
    pub async fn get_object(&self, key: &str) -> Result<Option<Vec<u8>>, S3Error> {
        let res = self.signed("GET", key, None, vec![]).await?;
        match res.status().as_u16() {
            200 => Ok(Some(
                res.bytes().await.map_err(|e| crate::s3_net(&e))?.to_vec(),
            )),
            404 => Ok(None),
            s => Err(S3Error::Http(s)),
        }
    }

    pub async fn put_object(
        &self,
        key: &str,
        content_type: &str,
        body: Vec<u8>,
    ) -> Result<(), S3Error> {
        let res = self.signed("PUT", key, Some(content_type), body).await?;
        if res.status().is_success() {
            Ok(())
        } else {
            Err(S3Error::Http(res.status().as_u16()))
        }
    }

    /// Menghapus objek; objek yang sudah tidak ada dianggap berhasil.
    pub async fn delete_object(&self, key: &str) -> Result<(), S3Error> {
        let res = self.signed("DELETE", key, None, vec![]).await?;
        match res.status().as_u16() {
            200 | 204 | 404 => Ok(()),
            s => Err(S3Error::Http(s)),
        }
    }
}
