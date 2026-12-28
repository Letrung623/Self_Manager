if (!Element.prototype.animate) {
  Element.prototype.animate = function () {
    const anim = { onfinish: null as null | (() => void), cancel() {}, finished: Promise.resolve() };
    queueMicrotask(() => anim.onfinish?.());
    return anim as unknown as Animation;
  };
  Element.prototype.getAnimations = () => [];
}

Range.prototype.getClientRects ??= () => [] as unknown as DOMRectList;
