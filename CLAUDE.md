# Self Manager — notes for coding agents

- Spec files are fixed: do not edit anything in `webNOcode_for_SM/` (`WebNOcode_*.md`, `WebNOcode_*.commands.json`, `WebNOcode_FE/`).
- Before changing a feature or the UI, read `docs/README.md` (map of the living spec and design guide)
  and the feature file it points to; update that file in the same commit when behaviour changes.
- Code map: if `graphify-out/graph.json` exists, ask it before reading many files
  (`graphify def NAME`, `graphify callers NAME`, `graphify outline FILE`,
  `graphify query "<question>"`). Refresh after big changes with `graphify update .`.
  Build it the first time with `/graphify .`.
- Proving a change in the real app: use the `verify-self-manager` skill
  (`scripts/verify.ps1` + `playwright-cli`). It reads the UI as text, not screenshots.
- Checks: `cargo test --workspace`, `npm --prefix ui run check`, `npm --prefix ui test`.
