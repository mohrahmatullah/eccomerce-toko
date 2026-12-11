import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';

abstract class ReviewsApi {
  Future<void> submit(String orderId, {required int rating, String? comment});
}

class DioReviewsApi implements ReviewsApi {
  DioReviewsApi(this._dio);
  final Dio _dio;

  @override
  Future<void> submit(
    String orderId, {
    required int rating,
    String? comment,
  }) async {
    try {
      await _dio.post<void>(
        '/buyer/orders/$orderId/review',
        data: {
          'rating': rating,
          if (comment != null && comment.isNotEmpty) 'comment': comment,
        },
        options: Options(extra: {'auth': true}),
      );
    } on DioException catch (e) {
      throw mapDioError(e);
    }
  }
}

final reviewsApiProvider = Provider<ReviewsApi>(
  (ref) => DioReviewsApi(ref.watch(dioProvider)),
);
