import { useRef } from "react";

export function PaneResizer({ label, width, constrain, resize, direction = 1 }: {
  label: string;
  width: number;
  constrain: (width: number) => number;
  resize: (width: number) => void;
  direction?: 1 | -1;
}) {
  const drag = useRef<{ pointer: number; x: number; width: number }>();
  const widthAt = (x: number) => {
    const start = drag.current!;
    return constrain(start.width + (x - start.x) * direction);
  };
  return <div
    className="pane-resizer" role="separator" aria-label={label} aria-orientation="vertical"
    aria-valuenow={width} tabIndex={0}
    onKeyDown={event => {
      if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
      event.preventDefault();
      resize(constrain(width + (event.key === "ArrowRight" ? 20 : -20) * direction));
    }}
    onPointerDown={event => {
      if (event.button !== 0 || drag.current) return;
      event.preventDefault();
      event.currentTarget.focus();
      event.currentTarget.setPointerCapture(event.pointerId);
      drag.current = { pointer: event.pointerId, x: event.clientX, width };
      event.currentTarget.style.setProperty("--resize-guide", "0px");
      event.currentTarget.dataset.dragging = "true";
    }}
    onPointerMove={event => {
      if (drag.current?.pointer !== event.pointerId) return;
      const offset = (widthAt(event.clientX) - drag.current.width) * direction;
      event.currentTarget.style.setProperty("--resize-guide", String(offset) + "px");
    }}
    onPointerUp={event => {
      if (drag.current?.pointer !== event.pointerId) return;
      resize(widthAt(event.clientX));
      event.currentTarget.releasePointerCapture(event.pointerId);
    }}
    onLostPointerCapture={event => {
      if (drag.current?.pointer !== event.pointerId) return;
      drag.current = undefined;
      delete event.currentTarget.dataset.dragging;
      event.currentTarget.style.removeProperty("--resize-guide");
    }}
  />;
}
