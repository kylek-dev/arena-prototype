/** The shield at the left end of a cast bar no interrupt can stop. */
export function GuardMark() {
  return (
    <svg className="cast-guard" viewBox="0 0 24 28" aria-hidden="true">
      <path
        className="cast-guard-rim"
        d="M12 1 L22.5 4.5 V13 C22.5 20 18 24.5 12 27 C6 24.5 1.5 20 1.5 13 V4.5 Z"
      />
      <path
        className="cast-guard-face"
        d="M12 4.4 L19.4 6.9 V13 C19.4 18.2 16.2 21.6 12 23.7 C7.8 21.6 4.6 18.2 4.6 13 V6.9 Z"
      />
      <path className="cast-guard-light" d="M12 4.4 V23.7 C7.8 21.6 4.6 18.2 4.6 13 V6.9 Z" />
    </svg>
  );
}
