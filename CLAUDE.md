# Self Manager — notes for coding agents

- Spec files are fixed: do not edit `WebNOcode_*.md`, `WebNOcode_*.commands.json` or `WebNOcode_FE/`.
- Code map: if `graphify-out/graph.json` exists, ask it before reading many files
  (`graphify def NAME`, `graphify callers NAME`, `graphify outline FILE`,
  `graphify query "<question>"`). Refresh after big changes with `graphify update .`.
  Build it the first time with `/graphify .`.
- Seeing the running app: use the `inspect-ui` skill (`scripts/dev-inspect.ps1` +
  `playwright-cli snapshot`), which reads the screen as text instead of screenshots.
- Checks: `cargo test --workspace`, `npm --prefix ui run check`, `npm --prefix ui test`.
