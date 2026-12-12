/// Format id-ID kanonik (NFR-08): `Rp 12.500` dan `02 Des 2026, 17.00 WIB`. Sama dengan Rust dan TS.
library;

const _months = [
  'Jan',
  'Feb',
  'Mar',
  'Apr',
  'Mei',
  'Jun',
  'Jul',
  'Agu',
  'Sep',
  'Okt',
  'Nov',
  'Des',
];

/// Rupiah bilangan bulat: 12500 -> `Rp 12.500`; negatif `-Rp 500`.
String formatRupiahId(int amount) {
  final digits = amount.abs().toString();
  final b = StringBuffer();
  for (var i = 0; i < digits.length; i++) {
    if (i > 0 && (digits.length - i) % 3 == 0) b.write('.');
    b.write(digits[i]);
  }
  return '${amount < 0 ? '-' : ''}Rp $b';
}

/// Instan (UTC) ke WIB (UTC+7): `2026-12-02T10:00:00Z` -> `02 Des 2026, 17.00 WIB`.
String formatDateTimeWib(DateTime instant) {
  final t = instant.toUtc().add(const Duration(hours: 7));
  String p(int n) => n.toString().padLeft(2, '0');
  return '${p(t.day)} ${_months[t.month - 1]} ${t.year}, ${p(t.hour)}.${p(t.minute)} WIB';
}
