// A hint for one control, from the designs.here "Tooltip and popover" design (free, used under
// its licence): the hint shows on hover (after a short pause) and on keyboard focus, and never
// takes the pointer. Adapted for Sidekix: the hint opens below the control (the header is at the top
// of the panel), `align="end"` keeps it inside the panel for the control at the right edge, and
// the wrapper springs on hover and press.

import { cloneElement, useId, type ReactElement } from "react";
import { motion } from "motion/react";

export function OrbTip({
  text,
  align = "center",
  children,
}: {
  text: string;
  align?: "center" | "end";
  children: ReactElement<{ "aria-describedby"?: string }>;
}) {
  const id = useId();
  return (
    <motion.span
      className="dh-tip"
      data-align={align}
      whileHover={{ scale: 1.08 }}
      whileTap={{ scale: 0.9 }}
      transition={{ type: "spring", stiffness: 520, damping: 22 }}
    >
      {cloneElement(children, { "aria-describedby": id })}
      <span className="dh-tip-bubble" role="tooltip" id={id}>
        {text}
      </span>
    </motion.span>
  );
}
