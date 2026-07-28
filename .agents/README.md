# Agent Skills

Local skills bundle for this repository. `.claude` is a symlink to `.agents/`, so
Claude Code and Codex both find these.

`AGENTS.md` at the repository root is the source of truth for how to work in this
codebase; skills here are task-specific helpers, not general guidance.

## Layout

```text
.agents/
├── README.md                    # this file
└── skills/
    └── pricing-update/SKILL.md  # sync the pricing supplement with Cursor's published rates

.claude -> .agents               # symlink so Claude Code finds them
```

## History

This bundle previously vendored a large set of macOS-first skills (Xcode, AppKit,
SwiftUI, Liquid Glass, code signing, notarization, and macOS test triage), ported
from OpenAI's `build-macos-apps` Codex plugin. The macOS application was removed
when this fork became Linux-only, so those skills were deleted along with it —
they described tooling that no longer applies to anything in this repository, and
leaving them in place would have pointed future agent sessions at a codebase that
does not exist here.

`pricing-update` is kept because pricing is platform-neutral: it maintains
`Sources/OpenUsage/Resources/pricing_supplement.json`, which the shared pricing
engine reads on every platform. It pairs with `script/update_pricing_snapshots.sh`.

`skills-lock.json` at the repository root tracks externally-sourced skills. Every
entry it held was one of the removed macOS skills, so it is now empty.
