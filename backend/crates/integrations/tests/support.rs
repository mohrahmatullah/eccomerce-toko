//! Server stub in-proses: merekam permintaan dan membalas hasil terprogram (tanpa jaringan nyata).
#![allow(dead_code)]

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::routing::any;
use axum::Router;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub struct Recorded {
    pub path: String,
    pub headers: HeaderMap,
    pub body: Bytes,
}

#[derive(Clone)]
pub struct Stub {
    pub base: String,
    pub requests: Arc<Mutex<Vec<Recorded>>>,
}

/// `reply` memetakan permintaan -> (status, body JSON mentah).
pub async fn spawn(reply: impl Fn(&Recorded) -> (u16, String) + Send + Sync + 'static) -> Stub {
    type Shared = (
        Arc<Mutex<Vec<Recorded>>>,
        Arc<dyn Fn(&Recorded) -> (u16, String) + Send + Sync>,
    );
    let requests: Arc<Mutex<Vec<Recorded>>> = Arc::default();
    let shared: Shared = (requests.clone(), Arc::new(reply));
    async fn handle(
        State((log, reply)): State<Shared>,
        uri: Uri,
        headers: HeaderMap,
        body: Bytes,
    ) -> (StatusCode, [(&'static str, &'static str); 1], String) {
        let rec = Recorded {
            path: uri.path().to_owned(),
            headers,
            body,
        };
        let (status, out) = reply(&rec);
        log.lock().unwrap().push(rec);
        (
            StatusCode::from_u16(status).unwrap(),
            [("content-type", "application/json")],
            out,
        )
    }
    let app = Router::new().fallback(any(handle)).with_state(shared);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    Stub { base, requests }
}
