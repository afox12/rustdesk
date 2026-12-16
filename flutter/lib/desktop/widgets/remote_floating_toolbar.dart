import 'dart:math' as math;
import 'package:flutter/material.dart';

const double kFloatingButtonSize = 44.0;
const double kFloatingMenuWidth = 216.0;
const double kFloatingMenuGap = 8.0;
const double kFloatingSubmenuGap = 12.0;
const double kFloatingMenuEdgePadding = 8.0;
const double kFloatingFractionMin = 0.06;
const double kFloatingFractionMax = 0.94;

enum FloatingDockEdge { top, right, bottom, left }

FloatingDockEdge parseFloatingDockEdge(String? value) {
  switch (value) {
    case 'top':
      return FloatingDockEdge.top;
    case 'bottom':
      return FloatingDockEdge.bottom;
    case 'left':
      return FloatingDockEdge.left;
    case 'right':
    default:
      return FloatingDockEdge.right;
  }
}

String floatingDockEdgeToString(FloatingDockEdge edge) {
  switch (edge) {
    case FloatingDockEdge.top:
      return 'top';
    case FloatingDockEdge.right:
      return 'right';
    case FloatingDockEdge.bottom:
      return 'bottom';
    case FloatingDockEdge.left:
      return 'left';
  }
}

bool isHorizontalDockEdge(FloatingDockEdge edge) =>
    edge == FloatingDockEdge.top || edge == FloatingDockEdge.bottom;

class FloatingButtonSnap {
  final FloatingDockEdge edge;
  final double fraction;
  const FloatingButtonSnap(this.edge, this.fraction);
}

FloatingButtonSnap snapFloatingButtonToNearestEdge(
  Offset topLeft,
  Size viewport,
  double buttonSize,
) {
  final w = math.max(buttonSize, viewport.width);
  final h = math.max(buttonSize, viewport.height);
  final cx = (topLeft.dx + buttonSize / 2).clamp(0.0, w);
  final cy = (topLeft.dy + buttonSize / 2).clamp(0.0, h);

  final dLeft = cx;
  final dRight = w - cx;
  final dTop = cy;
  final dBottom = h - cy;

  var edge = FloatingDockEdge.right;
  var best = dRight;
  if (dLeft < best) {
    best = dLeft;
    edge = FloatingDockEdge.left;
  }
  if (dTop < best) {
    best = dTop;
    edge = FloatingDockEdge.top;
  }
  if (dBottom < best) {
    edge = FloatingDockEdge.bottom;
  }

  final rawFraction = isHorizontalDockEdge(edge) ? (cx / w) : (cy / h);
  final fraction =
      rawFraction.clamp(kFloatingFractionMin, kFloatingFractionMax).toDouble();
  return FloatingButtonSnap(edge, fraction);
}

Offset floatingButtonOffset(
  FloatingDockEdge edge,
  double fraction,
  Size viewport,
  double buttonSize, {
  required bool revealed,
}) {
  final maxX = math.max(0.0, viewport.width - buttonSize);
  final maxY = math.max(0.0, viewport.height - buttonSize);
  final f = fraction.clamp(kFloatingFractionMin, kFloatingFractionMax);
  final half = buttonSize / 2;
  switch (edge) {
    case FloatingDockEdge.left:
      return Offset(revealed ? 0.0 : -half, f * maxY);
    case FloatingDockEdge.right:
      return Offset(revealed ? maxX : viewport.width - half, f * maxY);
    case FloatingDockEdge.top:
      return Offset(f * maxX, revealed ? 0.0 : -half);
    case FloatingDockEdge.bottom:
      return Offset(f * maxX, revealed ? maxY : viewport.height - half);
  }
}

class FloatingMenuPlacement {
  final double left;
  final double? top;
  final double? bottom;
  final double maxHeight;
  final bool openSubmenuLeft;

  const FloatingMenuPlacement({
    required this.left,
    required this.top,
    required this.bottom,
    required this.maxHeight,
    required this.openSubmenuLeft,
  });
}

FloatingMenuPlacement computeFloatingMenuPlacement({
  required Size viewport,
  required Offset buttonPos,
  required FloatingDockEdge edge,
  double buttonSize = kFloatingButtonSize,
  double menuWidth = kFloatingMenuWidth,
}) {
  final maxLeft = math.max(
    kFloatingMenuEdgePadding,
    viewport.width - menuWidth - kFloatingMenuEdgePadding,
  );
  double rawLeft;
  switch (edge) {
    case FloatingDockEdge.left:
      rawLeft = buttonPos.dx + buttonSize + kFloatingMenuGap;
      break;
    case FloatingDockEdge.right:
      rawLeft = buttonPos.dx - menuWidth - kFloatingMenuGap;
      break;
    case FloatingDockEdge.top:
    case FloatingDockEdge.bottom:
      rawLeft = buttonPos.dx + buttonSize / 2 - menuWidth / 2;
      break;
  }
  final left = rawLeft.clamp(kFloatingMenuEdgePadding, maxLeft).toDouble();

  final maxHeight = math.max(
    120.0,
    math.min(560.0, viewport.height - kFloatingMenuEdgePadding * 2),
  );
  final maxAnchor = math.max(kFloatingMenuEdgePadding, viewport.height - 120.0);
  double? top;
  double? bottom;
  if (edge == FloatingDockEdge.top) {
    top = (buttonPos.dy + buttonSize + kFloatingMenuGap)
        .clamp(kFloatingMenuEdgePadding, maxAnchor)
        .toDouble();
  } else if (edge == FloatingDockEdge.bottom) {
    bottom = (viewport.height - buttonPos.dy + kFloatingMenuGap)
        .clamp(kFloatingMenuEdgePadding, maxAnchor)
        .toDouble();
  } else {
    final cy = buttonPos.dy + buttonSize / 2;
    if (cy <= viewport.height / 2) {
      top = buttonPos.dy.clamp(kFloatingMenuEdgePadding, maxAnchor).toDouble();
    } else {
      bottom = (viewport.height - (buttonPos.dy + buttonSize))
          .clamp(kFloatingMenuEdgePadding, maxAnchor)
          .toDouble();
    }
  }

  final openSubmenuLeft = left + menuWidth + 220.0 > viewport.width;

  return FloatingMenuPlacement(
    left: left,
    top: top,
    bottom: bottom,
    maxHeight: maxHeight,
    openSubmenuLeft: openSubmenuLeft,
  );
}

class FloatingMenuScope extends InheritedWidget {
  final VoidCallback closeMenu;
  final bool openSubmenuLeft;
  final void Function(MenuController controller) onSubmenuOpen;
  final bool Function() hasOpenSubmenu;

  const FloatingMenuScope({
    Key? key,
    required this.closeMenu,
    required this.openSubmenuLeft,
    required this.onSubmenuOpen,
    required this.hasOpenSubmenu,
    required Widget child,
  }) : super(key: key, child: child);

  static FloatingMenuScope? maybeOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<FloatingMenuScope>();

  @override
  bool updateShouldNotify(FloatingMenuScope oldWidget) =>
      openSubmenuLeft != oldWidget.openSubmenuLeft;
}

class FloatingSubmenuAnchor extends StatelessWidget {
  final MenuController controller;
  final bool openLeft;
  final MenuStyle? style;
  final VoidCallback? onOpen;
  final List<Widget> menuChildren;
  final MenuAnchorChildBuilder builder;

  const FloatingSubmenuAnchor({
    Key? key,
    required this.controller,
    required this.openLeft,
    this.style,
    this.onOpen,
    required this.menuChildren,
    required this.builder,
  }) : super(key: key);

  @override
  Widget build(BuildContext context) {
    final originalDir = Directionality.of(context);
    final baseStyle = style ?? const MenuStyle();
    final alignedStyle = baseStyle.copyWith(
      alignment: openLeft ? Alignment.topLeft : Alignment.topRight,
    );
    final alignmentOffset = Offset(
      openLeft ? -kFloatingSubmenuGap : kFloatingSubmenuGap,
      0,
    );

    final anchor = MenuAnchor(
      controller: controller,
      alignmentOffset: alignmentOffset,
      style: alignedStyle,
      onOpen: onOpen,
      menuChildren: openLeft
          ? menuChildren
              .map((child) => Directionality(
                    textDirection: originalDir,
                    child: child,
                  ))
              .toList()
          : menuChildren,
      builder: (context, controller, child) {
        final built = builder(context, controller, child);
        if (!openLeft) return built;
        return Directionality(
          textDirection: originalDir,
          child: built,
        );
      },
    );

    if (!openLeft) return anchor;
    return Directionality(
      textDirection: TextDirection.rtl,
      child: anchor,
    );
  }
}
