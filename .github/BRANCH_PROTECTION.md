# Branch protection: main, version121-V and version121-IV

Goal: **the owner can maintain both branches directly; every other collaborator must go through a Pull Request and cannot push, force-push, or delete them.**

**Status: active.** `main` was protected on 2026-11-23; `version121-IV` received the same rule when the 1.2.1-IV official line was created on 2026-11-29; `version121-V` received it when the 1.2.1-V official line was created on 2026-12-03. The owner keeps the `enforce_admins = false` emergency direct-push path; non-owners still need a Pull Request.

## Branch roles

| Branch | Role |
|---|---|
| `main` | Development line: new versions and candidate releases continue here |
| `version121-V` | Current official **1.2.1-V** patch line: the released `ov1.2.1-V` build lives here, and fixes for this version are committed here instead of `main` |
| `version121-IV` | Historical official **1.2.1-IV** patch line: keep it frozen unless a 1.2.1-IV-specific fix is required |

## Effective rule (all protected branches)

- Require a pull request before merging (at least 1 approval)
- Require review from Code Owners (`.github/CODEOWNERS` = `@CuKhros`)
- Dismiss stale pull request approvals when new commits are pushed
- Require conversation resolution before merging
- Do not allow force pushes
- Do not allow deletions
- `enforce_admins = false`: the owner keeps an emergency direct-push path; non-owners have no push permission and cannot bypass the PR flow

The same payload can be re-applied to either branch with:

```bash
BRANCH=version121-V   # or main / version121-IV
cat <<'JSON' | gh api --method PUT "repos/CuKhros/FeatherAgent/branches/$BRANCH/protection" --input -
{
  "required_status_checks": null,
  "enforce_admins": false,
  "required_pull_request_reviews": {
    "dismiss_stale_reviews": true,
    "require_code_owner_reviews": true,
    "required_approving_review_count": 1
  },
  "restrictions": null,
  "allow_force_pushes": false,
  "allow_deletions": false,
  "required_conversation_resolution": true
}
JSON
```

## Working with the official branch

- The local worktrees for the official lines are expected beside the main checkout; build and package from there.
- Fixes for 1.2.1-V go to `version121-V`; 1.2.1-IV is historical and frozen unless it needs a specific fix; unrelated new development goes to `main`.
- Prefer cherry-picking a fix to `main` when it also applies to development, rather than merging the whole official branch back.
- Visibility is public by explicit owner decision (2026-11-23); branch protection is a separate control and should not be used as a reason to change visibility silently.
