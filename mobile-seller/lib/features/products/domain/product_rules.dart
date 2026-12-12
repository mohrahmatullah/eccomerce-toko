/// Validasi sisi klien produk (server tetap memutuskan; aturan sama dengan `ProductInput::check`).
String? validateProductName(String v) {
  final n = v.trim().runes.length;
  return n >= 3 && n <= 100 ? null : 'Nama produk harus 3 sampai 100 karakter.';
}

/// Harga Rupiah bulat positif; tanpa desimal.
String? validateProductPrice(String v) {
  final p = int.tryParse(v.trim());
  return p != null && p > 0
      ? null
      : 'Harga harus bilangan bulat Rupiah lebih dari 0.';
}

/// Stok tidak negatif, maksimal 3 desimal (NUMERIC).
String? validateProductStock(String v) {
  final s = double.tryParse(v.trim().replaceAll(',', '.'));
  if (s == null || s < 0) return 'Stok tidak boleh negatif.';
  return ((s * 1000).round() - s * 1000).abs() < 1e-6
      ? null
      : 'Stok maksimal 3 angka desimal.';
}
