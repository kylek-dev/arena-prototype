import * as Dialog from "@radix-ui/react-dialog";
import { useRef, type ReactNode } from "react";
import { Button, Heading } from "@radix-ui/themes";
import { isTextEntry } from "../runtime/focus";
export function Modal({
  title,
  description,
  children,
  close,
  escapeBlocked = false,
  modal = true,
  className = "",
}: {
  title: string;
  description?: string;
  children: ReactNode;
  close: () => void;
  escapeBlocked?: boolean;
  modal?: boolean;
  className?: string;
}) {
  // A window that is not modal never takes the keyboard (ADR 0166): nothing in
  // it has focus until clicked, and the game goes on behind it.
  const previousFocus = useRef(document.activeElement as HTMLElement | null);
  const content = useRef<HTMLDivElement>(null);
  return (
    <Dialog.Root
      open
      modal={modal}
      onOpenChange={(open) => {
        if (!open) close();
      }}
    >
      <Dialog.Portal container={document.getElementById("overlay-theme") ?? undefined}>
        <Dialog.Overlay className="scrim" />
        <Dialog.Content
          ref={content}
          className={`dialog ${modal ? "" : "floating-dialog"} ${className}`}
          data-keyboard-owner={modal ? "true" : undefined}
          {...(description ? {} : { "aria-describedby": undefined })}
          onOpenAutoFocus={(event) => {
            if (!modal) event.preventDefault();
          }}
          onEscapeKeyDown={(e) => {
            // Escape in a text field elsewhere (the chat) is that field's.
            const active = document.activeElement;
            const elsewhere = isTextEntry(active) && !content.current?.contains(active);
            if (escapeBlocked || (!modal && elsewhere)) e.preventDefault();
          }}
          onCloseAutoFocus={(e) => {
            e.preventDefault();
            // Never out of a text field the player went on to.
            if (!modal && isTextEntry(document.activeElement)) return;
            const previous = previousFocus.current;
            if (previous?.isConnected) previous.focus();
            else document.getElementById("arena")?.focus();
          }}
          onPointerDownOutside={(e) => e.preventDefault()}
          onInteractOutside={(e) => e.preventDefault()}
        >
          <div className="dialog-heading">
            <Dialog.Title asChild>
              <Heading size="5">{title}</Heading>
            </Dialog.Title>
            <Dialog.Close asChild>
              <Button variant="ghost" color="gray" aria-label={`Close ${title}`}>
                ×
              </Button>
            </Dialog.Close>
          </div>
          {description && <Dialog.Description>{description}</Dialog.Description>}
          {/* Only the body scrolls: the dialog keeps its stone frame (drawn
              by its ::before, which would scroll away with the content). */}
          <div className="dialog-body">{children}</div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
