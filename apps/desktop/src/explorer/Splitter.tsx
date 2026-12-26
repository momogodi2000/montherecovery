// SPDX-License-Identifier: GPL-3.0-or-later
/** A column edge that moves with the mouse or the arrow keys. */
export function Splitter({
  label,
  width,
  resize,
  direction,
}: {
  label: string;
  width: number;
  resize: (width: number) => void;
  /** 1 when dragging right widens the pane, -1 for the right-hand pane. */
  direction: 1 | -1;
}) {
  const set = (value: number) =>
    resize(Math.min(480, Math.max(160, Math.round(value))));
  return (
    <div
      className="splitter"
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={width}
      aria-valuemin={160}
      aria-valuemax={480}
      tabIndex={0}
      onKeyDown={(e) => {
        const step =
          e.key === "ArrowRight" ? 16 : e.key === "ArrowLeft" ? -16 : 0;
        if (!step) return;
        e.preventDefault();
        set(width + step * direction);
      }}
      onPointerDown={(e) => {
        const from = e.clientX;
        const target = e.currentTarget;
        target.setPointerCapture(e.pointerId);
        const move = (ev: PointerEvent) =>
          set(width + (ev.clientX - from) * direction);
        const stop = () => {
          target.removeEventListener("pointermove", move);
          target.removeEventListener("pointerup", stop);
          target.removeEventListener("pointercancel", stop);
        };
        target.addEventListener("pointermove", move);
        target.addEventListener("pointerup", stop);
        target.addEventListener("pointercancel", stop);
      }}
    />
  );
}
