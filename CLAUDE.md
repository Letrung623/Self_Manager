# Self Manager — notes for coding agents

- Spec files are fixed: do not edit `WebNOcode_*.md`, `WebNOcode_*.commands.json` or `WebNOcode_FE/`.
- Code map: if `graphify-out/graph.json` exists, ask it before reading many files
  (`graphify def NAME`, `graphify callers NAME`, `graphify outline FILE`,
  `graphify query "<question>"`). Refresh after big changes with `graphify update .`.
  Build it the first time with `/graphify .`.
- Proving a change in the real app: use the `verify-self-manager` skill
  (`scripts/verify.ps1` + `playwright-cli`). It reads the UI as text, not screenshots.
- Checks: `cargo test --workspace`, `npm --prefix ui run check`, `npm --prefix ui test`.
