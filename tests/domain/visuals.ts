// The shipped looks as one text (ADR 0213), as the dev server hands them out.
const files = import.meta.glob<string>("../../assets/data/visuals/**/*.toml", {
  query: "?raw",
  import: "default",
  eager: true,
});

export const visuals = Object.values(files).join("\n");
