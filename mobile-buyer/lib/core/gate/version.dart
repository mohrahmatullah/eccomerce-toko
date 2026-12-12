/// `major.minor.patch` (sufiks pra-rilis diabaikan); null bila tidak valid.
List<int>? parseVersion(String v) {
  final core = v.split(RegExp('[-+]')).first;
  final parts = core.split('.');
  if (parts.length != 3) return null;
  final nums = [for (final p in parts) int.tryParse(p)];
  return nums.contains(null) ? null : nums.cast<int>();
}

/// `true` bila [current] lebih lama dari [minimum]. Sama = diizinkan (FRD §6.1).
/// Versi tidak valid dianggap lebih lama (gagal tertutup), kecuali minimum tidak valid.
bool isOlderVersion(String current, String minimum) {
  final min = parseVersion(minimum);
  if (min == null) return false;
  final cur = parseVersion(current);
  if (cur == null) return true;
  for (var i = 0; i < 3; i++) {
    if (cur[i] != min[i]) return cur[i] < min[i];
  }
  return false;
}
