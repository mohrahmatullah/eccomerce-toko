import 'package:image_picker/image_picker.dart';

import 'store_api.dart';

/// Memilih foto dari galeri; MIME diturunkan dari ekstensi (server tetap memverifikasi isi berkas).
class ImageFilePicker implements FilePicker {
  ImageFilePicker([ImagePicker? picker]) : _picker = picker ?? ImagePicker();
  final ImagePicker _picker;

  @override
  Future<KycFile?> pick() async {
    final x = await _picker.pickImage(source: ImageSource.gallery);
    if (x == null) return null;
    final lower = x.name.toLowerCase();
    final mime = lower.endsWith('.png')
        ? 'image/png'
        : lower.endsWith('.webp')
        ? 'image/webp'
        : 'image/jpeg';
    return KycFile(name: x.name, mime: mime, bytes: await x.readAsBytes());
  }
}
