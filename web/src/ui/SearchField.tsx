import { useRef } from "react";
import "./search-field.css";

/** A search field in the stone kit's look, with a button that empties it.
 * Escape empties it first, and only then does what Escape does. */
export function SearchField({
  label,
  placeholder = label,
  value,
  onChange,
  className = "",
}: {
  label: string;
  placeholder?: string;
  value: string;
  onChange: (value: string) => void;
  className?: string;
}) {
  const field = useRef<HTMLInputElement>(null);
  return (
    <div className={`search-field ${className}`}>
      <input
        ref={field}
        type="search"
        className="kit-field"
        aria-label={label}
        placeholder={placeholder}
        autoComplete="off"
        spellCheck={false}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={(event) => {
          if (event.key !== "Escape" || !value) return;
          event.preventDefault();
          event.stopPropagation();
          onChange("");
        }}
      />
      {value && (
        <button
          type="button"
          className="search-field-clear"
          aria-label="Clear the search"
          onClick={() => {
            onChange("");
            field.current?.focus();
          }}
        >
          ×
        </button>
      )}
    </div>
  );
}
