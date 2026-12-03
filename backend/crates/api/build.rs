// Kompilasi ulang saat berkas migrasi berubah (`sqlx::migrate!` menanam isinya untuk /readyz).
fn main() {
    println!("cargo:rerun-if-changed=../../migrations");
}
