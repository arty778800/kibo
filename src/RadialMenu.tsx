// A ring of actions around the orb. The window is grown to fit it
// (see WindowMode::Menu in layout.rs).

interface RadialMenuProps {
  onAction: (id: string) => void;
  /** Pointer or focus on "Analyze window": outline the window it would capture. */
  onPreview?: (on: boolean) => void;
  /** v0.9.1: extra items (the snap-to-window actions while stuck to a window). */
  extra?: { id: string; label: string }[];
}

const ACTIONS = [
  { id: "selection", label: "Act on highlighted text" },
  { id: "snip", label: "Snip screen" },
  { id: "analyze", label: "Analyze window" },
  { id: "new-chat", label: "New chat" },
  { id: "settings", label: "Settings" },
];

export function RadialMenu({ onAction, onPreview, extra }: RadialMenuProps) {
  const items = extra?.length ? [...ACTIONS, ...extra] : ACTIONS;
  return (
    <div className="radial" role="menu" aria-label="Sidekix actions">
      {items.map((action, index) => {
        const angle = (-90 + index * (360 / items.length)) * (Math.PI / 180);
        const radius = 165;
        const x = Math.cos(angle) * radius;
        const y = Math.sin(angle) * radius;
        const preview =
          action.id === "analyze" && onPreview
            ? {
                onPointerEnter: () => onPreview(true),
                onPointerLeave: () => onPreview(false),
                onFocus: () => onPreview(true),
                onBlur: () => onPreview(false),
              }
            : {};
        return (
          <button
            key={action.id}
            type="button"
            role="menuitem"
            className="radial-item"
            style={{
              ["--x" as string]: `${x}px`,
              ["--y" as string]: `${y}px`,
              animationDelay: `${index * 42}ms`,
            }}
            {...preview}
            onClick={() => {
              if (action.id === "analyze") onPreview?.(false);
              onAction(action.id);
            }}
          >
            {action.label}
          </button>
        );
      })}
    </div>
  );
}
