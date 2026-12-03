// Kompilasi ulang saat berkas migrasi berubah (sqlx::migrate! menanam isinya).
fn main() {
    println!("cargo:rerun-if-changed=../../migrations");
}
