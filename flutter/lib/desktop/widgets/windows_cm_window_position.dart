import 'dart:io';
import 'package:flutter/material.dart';
import 'package:window_manager/window_manager.dart';
import 'package:window_size/window_size.dart' as window_size;

/// Alpine Remote: the connection window (an access request, or the chat) sits in the middle of
/// the screen it is on, so the user can't miss it.
Future<void> setWindowsCmWindowBounds(Size size) async {
  window_size.PlatformWindow? window;
  try {
    window = await window_size.getWindowInfo();
  } catch (e) {
    debugPrint('Failed to get the CM window screen: $e');
  }
  final screen = window?.screen;
  if (window == null || screen == null) {
    await windowManager.setSizeAlignment(size, Alignment.center);
    return;
  }

  // Keep monitor coordinates and window dimensions in physical pixels.
  final scaledSize = size * window.scaleFactor;
  final frame = screen.visibleFrame;
  await windowManager.setBounds(
    Rect.fromLTWH(
      frame.left + (frame.width - scaledSize.width) / 2,
      frame.top + (frame.height - scaledSize.height) / 2,
      scaledSize.width,
      scaledSize.height,
    ),
    ignoreDevicePixelRatio: true,
  );
}

/// Alpine Remote: puts the window in the bottom-right corner of the screen it is on, just above
/// the taskbar / Dock, with a small margin.
Future<void> setAlpineIndicatorBounds(Size size) async {
  window_size.PlatformWindow? window;
  try {
    window = await window_size.getWindowInfo();
  } catch (e) {
    debugPrint('Failed to get the CM window screen: $e');
  }
  final screen = window?.screen;
  if (window == null || screen == null) {
    await windowManager.setSizeAlignment(size, Alignment.bottomRight);
    return;
  }
  if (!Platform.isWindows) {
    await windowManager.setSizeAlignment(size, Alignment.bottomRight);
    return;
  }
  // Monitor coordinates and window dimensions in physical pixels, with a small margin.
  final scaledSize = size * window.scaleFactor;
  final m = 12.0 * window.scaleFactor;
  await windowManager.setBounds(
    Rect.fromLTWH(
      screen.visibleFrame.right - scaledSize.width - m,
      screen.visibleFrame.bottom - scaledSize.height - m,
      scaledSize.width,
      scaledSize.height,
    ),
    ignoreDevicePixelRatio: true,
  );
}
