import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/network/connectivity.dart';
import '../../../core/network/error_mapper.dart';
import '../../../core/theme/app_tokens.dart';
import '../../../core/widgets/ddk_layout.dart';
import '../data/reviews_api.dart';

const reviewMaxLength = 500;

/// Beri ulasan satu kali per pesanan (BUY-RVW-01). Mengembalikan `true` ke layar sebelumnya bila terkirim.
class ReviewPage extends ConsumerStatefulWidget {
  const ReviewPage({super.key, required this.orderId});
  final String orderId;

  @override
  ConsumerState<ReviewPage> createState() => _ReviewPageState();
}

class _ReviewPageState extends ConsumerState<ReviewPage> {
  final _comment = TextEditingController();
  var _rating = 0;
  var _busy = false;
  String? _error;

  @override
  void dispose() {
    _comment.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      await ref
          .read(reviewsApiProvider)
          .submit(
            widget.orderId,
            rating: _rating,
            comment: _comment.text.trim(),
          );
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(const SnackBar(content: Text('Ulasan terkirim')));
      context.pop(true);
      return;
    } on ApiException catch (e) {
      if (mounted) setState(() => _error = e.message);
    }
    if (mounted) setState(() => _busy = false);
  }

  @override
  Widget build(BuildContext context) {
    final offline = isOffline(ref);
    return Scaffold(
      appBar: AppBar(title: const Text('Beri ulasan')),
      body: DdkViewport(
        child: ListView(
          padding: const EdgeInsets.all(16),
          children: [
            Card(
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      'Bagaimana pesanan Anda?',
                      style: Theme.of(context).textTheme.titleMedium
                          ?.copyWith(fontWeight: FontWeight.w600),
                    ),
                    const SizedBox(height: 8),
                    Row(
                      children: [
                        for (var i = 1; i <= 5; i++)
                          Semantics(
                            identifier: 'review_rating_star_$i',
                            selected: _rating >= i,
                            child: IconButton(
                              tooltip: '$i bintang',
                              iconSize: 32,
                              color: _rating >= i
                                  ? AppTokens.warning
                                  : AppTokens.mutedForeground,
                              onPressed: () => setState(() => _rating = i),
                              icon: Icon(
                                _rating >= i ? Icons.star : Icons.star_border,
                              ),
                            ),
                          ),
                      ],
                    ),
                  ],
                ),
              ),
            ),
            const SizedBox(height: 12),
            Semantics(
              identifier: 'review_comment',
              child: TextField(
                controller: _comment,
                maxLength: reviewMaxLength,
                maxLines: 4,
                decoration: const InputDecoration(
                  labelText: 'Komentar (opsional)',
                ),
              ),
            ),
            if (_error != null)
              Semantics(
                identifier: 'review_error',
                container: true,
                child: Padding(
                  padding: const EdgeInsets.only(top: 8),
                  child: DdkNotice(
                    _error!,
                    icon: Icons.error_outline,
                    tone: DdkTone.danger,
                  ),
                ),
              ),
            if (offline)
              const Padding(
                padding: EdgeInsets.only(top: 8),
                child: DdkNotice(
                  'Mengirim ulasan memerlukan koneksi internet.',
                  icon: Icons.wifi_off_outlined,
                ),
              ),
            const SizedBox(height: 16),
            Semantics(
              identifier: 'review_submit',
              child: FilledButton(
                style: FilledButton.styleFrom(
                  backgroundColor: AppTokens.accent,
                  foregroundColor: AppTokens.onAccent,
                  minimumSize: const Size.fromHeight(52),
                ),
                onPressed: _rating == 0 || _busy || offline ? null : _submit,
                child: const Text('Kirim ulasan'),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
