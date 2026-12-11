# Multiple notes: points to settle in the Andy spec

**For:** the Andy repo, section 13 of `_docs/10.sticky-note.md`, before it is built · **From:** the desktop client ([technical design, section 15](02-technical-design.md#15-multiple-notes-designed-not-built)) · **Written:** 2026-12-10

**Status: all three answered** (2026-12-11), in [Andy spec, section 13.3](10-sticky-note.md#133-api), which is the contract. The questions and proposals below are kept as written.

Section 13 works for the desktop app as designed. These three answers are not in it. Each has a proposal.

## 1. Reading a deleted or unknown note

**Answered** ([13.3](10-sticky-note.md#133-api)): as proposed, `410 note deleted` and `404 no such note`.

What does `GET /api/sticky/notes/{uid}` answer for a soft-deleted note, and for a uid with no note?

**Why it matters:** the app closes a note's window only when the server says the note is gone. A bare `404` is also what a host with nothing deployed answers, which the app treats as "try again later".

**Proposal:**

| Note | Reply |
|---|---|
| Soft deleted | `410` with `{"error": "note deleted"}` |
| No such uid (never existed, or deleted forever) | `404` with `{"error": "no such note"}` |

## 2. Creating a note

**Answered** ([13.3](10-sticky-note.md#133-api)): as proposed, with `updated_at: null` for the blank save. Two additions: blank text with `base_version` above 0 answers `404 no such note`, and a 21st note answers `409`.

What does the first `PUT` to an unknown uid answer, and what does a blank one do?

**Proposal:**

- The app sends `base_version: 0`. The reply is `200 {version: 1, updated_at, conflict: false, backup_id: null}`.
- Blank text to an unknown uid stores nothing and answers `200` with `version: 0`. This happens when an old client clears a note that was deleted forever. A `4xx` would leave it showing an error.

## 3. Repeating a delete

**Answered** ([13.3](10-sticky-note.md#133-api)): as proposed. The reply is `200 {"deleted": true}`; `main` answers `403`.

A reply can be lost after the server has acted.

**Proposal:** `DELETE` of a note already deleted, or of an unknown uid, answers success. `DELETE` of `main` is still refused.
