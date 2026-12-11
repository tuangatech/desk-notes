# Multiple notes: points to settle in the Andy spec

**For:** the Andy repo, section 13 of `_docs/10.sticky-note.md`, before it is built · **From:** the desktop client ([technical design, section 15](02-technical-design.md#15-multiple-notes-designed-not-built)) · **Written:** 2026-12-10

Section 13 works for the desktop app as designed. These three answers are not in it. Each has a proposal.

## 1. Reading a deleted or unknown note

What does `GET /api/sticky/notes/{uid}` answer for a soft-deleted note, and for a uid with no note?

**Why it matters:** the app closes a note's window only when the server says the note is gone. A bare `404` is also what a host with nothing deployed answers, which the app treats as "try again later".

**Proposal:**

| Note | Reply |
|---|---|
| Soft deleted | `410` with `{"error": "note deleted"}` |
| No such uid (never existed, or deleted forever) | `404` with `{"error": "no such note"}` |

## 2. Creating a note

What does the first `PUT` to an unknown uid answer, and what does a blank one do?

**Proposal:**

- The app sends `base_version: 0`. The reply is `200 {version: 1, updated_at, conflict: false, backup_id: null}`.
- Blank text to an unknown uid stores nothing and answers `200` with `version: 0`. This happens when an old client clears a note that was deleted forever. A `4xx` would leave it showing an error.

## 3. Repeating a delete

A reply can be lost after the server has acted.

**Proposal:** `DELETE` of a note already deleted, or of an unknown uid, answers success. `DELETE` of `main` is still refused.
