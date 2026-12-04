//! auth-rbac-isolation-M04: rute di grup terproteksi tanpa extractor autentikasi menggagalkan lint CI.

use api::route_guard::{lint, lint_repo};

const OK_HANDLERS: &str = r#"
pub async fn list(auth: AuthSeller, State(state): State<AppState>) -> Result<Json<Vec<u8>>, AppError> { todo!() }
pub async fn cart(_: AuthBuyer) -> AppError { todo!() }
pub async fn summary(auth: AuthAdmin) -> AppError { todo!() }
"#;

#[test]
fn m04_route_without_extractor_is_reported_by_name() {
    let app = r#"
        let v1 = Router::new()
            .route("/seller/orders", get(seller::list_unguarded))
            .route("/buyer/cart", get(buyer::cart))
            .route("/public/config", get(public::config));
    "#;
    let seller = "pub async fn list_unguarded(State(state): State<AppState>) -> Result<Json<u8>, AppError> { todo!() }";
    let buyer = OK_HANDLERS;
    let public = "pub async fn config(State(state): State<AppState>) -> AppError { todo!() }";
    let found = lint(
        app,
        &[("seller", seller), ("buyer", buyer), ("public", public)],
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].route, "/seller/orders");
    assert_eq!(found[0].handler, "seller::list_unguarded");
    assert!(found[0].to_string().contains("/seller/orders"));
}

#[test]
fn m04_every_protected_method_chain_is_checked() {
    let app = r#"
        .route("/admin/settings/{key}", put(admin::set).delete(admin::wipe))
        .route("/me", get(me::me))
    "#;
    let admin = "pub async fn set(auth: AuthAdmin) -> u8 { 0 }\npub async fn wipe(State(s): State<AppState>) -> u8 { 0 }";
    let me = "pub async fn me(auth: AnyAuth) -> u8 { 0 }";
    let found = lint(app, &[("admin", admin), ("me", me)]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].handler, "admin::wipe");
}

#[test]
fn m04_unresolvable_handler_in_protected_group_fails_closed() {
    let app = r#".route("/seller/x", get(seller::missing))"#;
    let found = lint(app, &[("seller", "pub async fn other(a: AuthSeller) {}")]);
    assert_eq!(found.len(), 1);
    assert!(found[0].reason.contains("tidak ditemukan"));
}

#[test]
fn m04_wildcard_group_stubs_and_all_real_routes_are_guarded() {
    let found = lint_repo(env!("CARGO_MANIFEST_DIR"));
    assert!(found.is_empty(), "rute tanpa extractor: {found:#?}");
}
