import { Button as RadixButton } from "@radix-ui/themes";
import type { ComponentProps } from "react";

/** The windows' button: Radix's, in the stone kit's look (ADR 0185). The
 * main action of a set, the one without a `variant`, is lit; `color="red"`
 * marks one that takes something away. */
export function Button({ className = "", ...props }: ComponentProps<typeof RadixButton>) {
  const main = props.variant === undefined && props.color === undefined;
  return (
    <RadixButton
      {...props}
      className={`kit-button ${main ? "kit-main " : ""}${className}`.trim()}
    />
  );
}
