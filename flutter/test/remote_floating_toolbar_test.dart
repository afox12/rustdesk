import 'package:flutter/material.dart';
import 'package:flutter_hbb/desktop/widgets/remote_floating_toolbar.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('remote_floating_toolbar geometry', () {
    const viewport = Size(1280, 720);

    test('snaps dragged button to nearest of four edges', () {
      final nearLeft = snapFloatingButtonToNearestEdge(
        const Offset(30, 300),
        viewport,
        kFloatingButtonSize,
      );
      expect(nearLeft.edge, FloatingDockEdge.left);

      final nearRight = snapFloatingButtonToNearestEdge(
        const Offset(1210, 300),
        viewport,
        kFloatingButtonSize,
      );
      expect(nearRight.edge, FloatingDockEdge.right);

      final nearTop = snapFloatingButtonToNearestEdge(
        const Offset(600, 12),
        viewport,
        kFloatingButtonSize,
      );
      expect(nearTop.edge, FloatingDockEdge.top);

      final nearBottom = snapFloatingButtonToNearestEdge(
        const Offset(600, 665),
        viewport,
        kFloatingButtonSize,
      );
      expect(nearBottom.edge, FloatingDockEdge.bottom);
    });

    test('hides exactly half the button when resting and reveals fully flush', () {
      const half = kFloatingButtonSize / 2;

      final leftHidden = floatingButtonOffset(
        FloatingDockEdge.left,
        0.5,
        viewport,
        kFloatingButtonSize,
        revealed: false,
      );
      final leftShown = floatingButtonOffset(
        FloatingDockEdge.left,
        0.5,
        viewport,
        kFloatingButtonSize,
        revealed: true,
      );
      expect(leftHidden.dx, -half);
      expect(leftShown.dx, 0.0);

      final rightHidden = floatingButtonOffset(
        FloatingDockEdge.right,
        0.5,
        viewport,
        kFloatingButtonSize,
        revealed: false,
      );
      final rightShown = floatingButtonOffset(
        FloatingDockEdge.right,
        0.5,
        viewport,
        kFloatingButtonSize,
        revealed: true,
      );
      expect(rightHidden.dx, viewport.width - half);
      expect(rightShown.dx, viewport.width - kFloatingButtonSize);

      final topHidden = floatingButtonOffset(
        FloatingDockEdge.top,
        0.5,
        viewport,
        kFloatingButtonSize,
        revealed: false,
      );
      expect(topHidden.dy, -half);

      final bottomHidden = floatingButtonOffset(
        FloatingDockEdge.bottom,
        0.5,
        viewport,
        kFloatingButtonSize,
        revealed: false,
      );
      expect(bottomHidden.dy, viewport.height - half);
    });

    test('places popup menu beside button within viewport bounds', () {
      final rightButton = floatingButtonOffset(
        FloatingDockEdge.right,
        0.35,
        viewport,
        kFloatingButtonSize,
        revealed: true,
      );
      final rightPlacement = computeFloatingMenuPlacement(
        viewport: viewport,
        buttonPos: rightButton,
        edge: FloatingDockEdge.right,
      );
      expect(
        rightPlacement.left + kFloatingMenuWidth,
        lessThanOrEqualTo(rightButton.dx),
      );
      expect(rightPlacement.openSubmenuLeft, isTrue);

      final leftButton = floatingButtonOffset(
        FloatingDockEdge.left,
        0.8,
        viewport,
        kFloatingButtonSize,
        revealed: true,
      );
      final leftPlacement = computeFloatingMenuPlacement(
        viewport: viewport,
        buttonPos: leftButton,
        edge: FloatingDockEdge.left,
      );
      expect(leftPlacement.left, greaterThanOrEqualTo(kFloatingButtonSize));
      expect(leftPlacement.bottom, isNotNull);
      expect(leftPlacement.top, isNull);
      expect(leftPlacement.openSubmenuLeft, isFalse);
    });
  });
}
