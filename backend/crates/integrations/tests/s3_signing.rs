//! media-upload-pipeline 1.2 (M05): klien S3 terhadap storage dev sungguhan (RustFS di localhost:9000).
//! Tes dilewati bila storage tidak terjangkau supaya suite tetap hijau tanpa docker (lihat `reachable`).

use chrono::{Duration, Utc};
use integrations::s3::{PresignedPost, S3Client, S3Config};

fn client() -> S3Client {
    S3Client::new(S3Config {
        endpoint: std::env::var("S3_ENDPOINT").unwrap_or_else(|_| "http://localhost:9000".into()),
        region: "us-east-1".into(),
        bucket: std::env::var("S3_BUCKET").unwrap_or_else(|_| "daridanke-media".into()),
        access_key: std::env::var("S3_ACCESS_KEY").unwrap_or_else(|_| "minioadmin".into()),
        secret_key: std::env::var("S3_SECRET_KEY").unwrap_or_else(|_| "minioadmin".into()),
    })
}

async fn reachable(c: &S3Client) -> bool {
    c.get_object("tidak-ada-probe").await.is_ok()
}

/// multipart/form-data buatan sendiri: field kebijakan dulu, `file` terakhir.
fn multipart(post: &PresignedPost, body: &[u8]) -> (String, Vec<u8>) {
    let boundary = "----ddk-test-boundary";
    let mut out = Vec::new();
    for (k, v) in &post.fields {
        out.extend(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .into_bytes(),
        );
    }
    out.extend(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"x\"\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes());
    out.extend(body);
    out.extend(format!("\r\n--{boundary}--\r\n").into_bytes());
    (format!("multipart/form-data; boundary={boundary}"), out)
}

async fn upload(post: &PresignedPost, body: &[u8]) -> u16 {
    let (ct, bytes) = multipart(post, body);
    reqwest::Client::new()
        .post(&post.url)
        .header("content-type", ct)
        .body(bytes)
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

#[tokio::test]
async fn presigned_post_enforces_size_range_and_roundtrips_get_and_delete() {
    let c = client();
    if !reachable(&c).await {
        eprintln!("S3 dev tidak terjangkau; dilewati");
        return;
    }
    let key = format!("private/test-{}.bin", std::process::id());
    let post = c.presign_post(&key, "image/jpeg", 1000, 300, Utc::now());
    assert_eq!(
        upload(&post, &vec![7u8; 5000]).await / 100,
        4,
        "di atas content-length-range ditolak storage"
    );
    assert_eq!(c.get_object(&key).await.unwrap(), None);

    assert_eq!(
        upload(&post, &vec![7u8; 500]).await / 100,
        2,
        "dalam rentang diterima"
    );
    assert_eq!(c.get_object(&key).await.unwrap().unwrap().len(), 500);

    let url = c.presign_get(&key, 60, Utc::now());
    let got = reqwest::get(&url).await.unwrap();
    assert_eq!(got.status().as_u16(), 200);
    assert_eq!(got.bytes().await.unwrap().len(), 500);

    c.delete_object(&key).await.unwrap();
    assert_eq!(c.get_object(&key).await.unwrap(), None);
    c.delete_object(&key).await.unwrap(); // idempoten
}

#[tokio::test]
async fn signed_get_url_is_refused_after_expiry_and_when_tampered() {
    let c = client();
    if !reachable(&c).await {
        return;
    }
    let key = format!("private/exp-{}.bin", std::process::id());
    c.put_object(&key, "image/jpeg", vec![1, 2, 3])
        .await
        .unwrap();
    // diterbitkan 2 menit lalu dengan TTL 60 dtk -> sudah kedaluwarsa
    let old = c.presign_get(&key, 60, Utc::now() - Duration::seconds(120));
    assert_eq!(reqwest::get(&old).await.unwrap().status().as_u16(), 403);
    let fresh = c.presign_get(&key, 60, Utc::now());
    assert_eq!(reqwest::get(&fresh).await.unwrap().status().as_u16(), 200);
    assert_eq!(
        reqwest::get(fresh.replace(&key, "private/lain.bin"))
            .await
            .unwrap()
            .status()
            .as_u16()
            / 100,
        4
    );
    c.delete_object(&key).await.unwrap();
}

#[test]
fn m05_presigned_fields_carry_the_exact_key_and_policy() {
    let c = client();
    let p = c.presign_post("private/abc.jpg", "image/jpeg", 5_000_000, 300, Utc::now());
    assert_eq!(p.fields["key"], "private/abc.jpg");
    assert_eq!(p.fields["Content-Type"], "image/jpeg");
    assert!(p.url.ends_with("/daridanke-media"));
    let policy = String::from_utf8(
        base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            &p.fields["policy"],
        )
        .unwrap(),
    )
    .unwrap();
    assert!(policy.contains("content-length-range"));
}
