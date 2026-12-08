import 'dart:ui';
import 'package:flutter/rendering.dart';
import 'screen_node.dart';

RenderView primaryRenderView() => RendererBinding.instance.renderViews.first;

Size logicalScreenSize() {
  final view = primaryRenderView().flutterView;
  return view.physicalSize / view.devicePixelRatio;
}

List<ScreenNode> readScreenNodes() {
  final view = primaryRenderView();
  final root = view.owner?.semanticsOwner?.rootSemanticsNode;
  if (root == null) return const [];
  final scale = 1 / view.flutterView.devicePixelRatio;
  final found = <ScreenNode>[];
  _collect(root, Matrix4.diagonal3Values(scale, scale, 1), found);
  return found;
}

void _collect(SemanticsNode node, Matrix4 parent, List<ScreenNode> found) {
  final transform = node.transform;
  final global = transform == null ? parent : parent.multiplied(transform);
  final data = node.getSemanticsData();
  if (node.isInvisible || data.flagsCollection.isHidden) return;
  final rect = MatrixUtils.transformRect(global, node.rect).intersect(Offset.zero & logicalScreenSize());
  final screenNode = _screenNodeOf(data, rect);
  if (!rect.isEmpty && screenNode.isInformative) found.add(screenNode);
  node.visitChildren((child) {
    _collect(child, global, found);
    return true;
  });
}

ScreenNode _screenNodeOf(SemanticsData data, Rect rect) => ScreenNode(
  rect: rect,
  identifier: data.identifier,
  label: data.attributedLabel.string,
  value: data.attributedValue.string,
  tooltip: data.tooltip,
  hint: data.attributedHint.string,
  traits: _traitsOf(data.flagsCollection),
);

Set<String> _traitsOf(SemanticsFlags flags) => {
  if (flags.isButton) 'button',
  if (flags.isTextField) 'textField',
  if (flags.isLink) 'link',
  if (flags.isHeader) 'header',
  if (flags.isEnabled == Tristate.isFalse) 'disabled',
  if (flags.isSelected == Tristate.isTrue) 'selected',
  if (flags.isFocused == Tristate.isTrue) 'focused',
};
