import 'dart:convert';
import 'dart:math';
import 'dart:ui' as ui;
import 'package:flutter/rendering.dart';
import '../command/director_failure.dart';
import '../locate/semantics_reader.dart';

Future<Map<String, Object?>> captureScreen({required double maxWidth}) async {
  final view = primaryRenderView();
  final layer = view.debugLayer;
  if (layer is! OffsetLayer) {
    throw const DirectorFailure('capture_unavailable', 'Screenshots need a debug build of the demo app');
  }
  final physical = view.flutterView.physicalSize;
  final ratio = min(1.0, maxWidth / physical.width);
  final image = await layer.toImage(Offset.zero & physical, pixelRatio: ratio);
  final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
  final result = <String, Object?>{
    'width': image.width,
    'height': image.height,
    'png': base64Encode(bytes!.buffer.asUint8List()),
  };
  image.dispose();
  return result;
}
