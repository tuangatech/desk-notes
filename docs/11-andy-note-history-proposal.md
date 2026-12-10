# Proposal for Andy: keep a history of the sticky note

**For:** the Andy repo · **From:** the Sticky Note desktop client's security review · **Date:** 2026-12-10 · **Status:** proposed, not implemented

## Problem

The sticky note can be lost for good. `save_current` (`webapp/routers/sticky.py`) keeps a backup only when `base_version` is stale:

```python
if base_version != cur["version"] and cur["content"].strip():
```

A save with an up-to-date `base_version` replaces the text with no copy. That covers select all and delete followed by autosave, a client bug, and anyone holding `STICKY_API_TOKEN`. Only the weekly R2 backup remains.

## Proposal

Also keep the replaced text when either is true:

1. **A lot is removed:** the save drops at least 100 characters, or at least half of the note.
2. **No recent copy:** the newest backup is more than 10 minutes old, or there is none.

Blank text is never kept. Stale saves are handled as today.

"Removed" is the stretch of the old text between the start and end it shares with the new one. Typing and appending remove nothing, so continuous typing makes at most one copy every 10 minutes.

No database migration and no API change are needed. Copies are ordinary `backup` rows. `conflict` and `backup_id` are still set only for a stale save, so neither client announces an automatic copy.

## Code

```python
HISTORY_MINUTES = 10  # keep the replaced text if no copy is this recent
BIG_REMOVAL = 100     # or if the save removes this many characters (or half the note)
KEEP_NEWEST = 500     # a copy is pruned only when it is beyond these
KEEP_DAYS = 30        # and also older than this


def removed_chars(old: str, new: str) -> int:
    """Length of the stretch of old that new no longer has (between their common start and common end)."""
    limit = min(len(old), len(new))
    start = 0
    while start < limit and old[start] == new[start]:
        start += 1
    end = 0
    while end < limit - start and old[-1 - end] == new[-1 - end]:
        end += 1
    return len(old) - start - end


async def worth_keeping(db, old: str, new: str, stale: bool) -> bool:
    """True when the text being replaced should be kept as a backup."""
    if not old.strip():
        return False
    if stale or removed_chars(old, new) >= min(BIG_REMOVAL, len(old) / 2):
        return True
    recent = await db.execute_fetchall(
        "SELECT 1 FROM sticky_note WHERE status = 'backup' AND created_at > datetime('now', ?) LIMIT 1",
        [f"-{HISTORY_MINUTES} minutes"],
    )
    return not recent
```

In `save_current`, replace the `backup_id` block. The `INSERT` is unchanged:

```python
stale = base_version != cur["version"]
backup_id = None
if await worth_keeping(db, cur["content"], content, stale):
    cursor = await db.execute(
        """INSERT INTO sticky_note (status, content, version, device, created_at, updated_at)
           VALUES ('backup', ?, ?, ?, datetime('now'), ?)""",
        [cur["content"], cur["version"], cur["device"], cur["updated_at"]],
    )
    if stale:
        backup_id = cursor.lastrowid  # only a clash is reported to the client
    await db.execute(
        """DELETE FROM sticky_note WHERE status = 'backup' AND created_at < datetime('now', ?)
           AND id NOT IN (SELECT id FROM sticky_note WHERE status = 'backup' ORDER BY id DESC LIMIT ?)""",
        [f"-{KEEP_DAYS} days", KEEP_NEWEST],
    )
```

`sticky_put` and `sticky_restore` need no change.

## Sticky page

History adds rows, so the copy you want is easier to miss:

- Raise `BACKUPS_SHOWN` from 20 to 100.
- Show each copy's character count in the list. Several copies can share a first line, and the size shows which one was taken before a deletion.
- Replace the sentence under **Backups** with: "Earlier versions of the note, kept when two devices clash, when a lot of text is removed, and about every 10 minutes while editing."

## Spec changes (`_docs/10.sticky-note.md`)

Update these before the code:

- The decisions table: the "Concurrent edits" and "Versioning" rows (it says there is no history beyond conflict backups).
- The note under the table definition: "Backups are never deleted or archived".
- Section 5: "A backup is made only when the base is stale and the text differs".
- The page description (newest 20) and the test list ("creates no backup").

## Tests (`tests/test_features.py`, `test_sticky`)

Some existing checks count backups and are expected to fail, because a replaced text is now copied too:

- The conflict checks that expect exactly one backup after A and B save, and the blank-note check that expects the count to stay at 1.
- The parallel-save check: expect 16 new backups, not 15.

New checks:

| Case | Expect |
|---|---|
| Clear a long note, then restore the copy | The text is back |
| Clear a short note | Copy kept |
| Append several times in a row | No new copies |
| Fix a typo just after a copy | No new copy |
| Delete a 200-character block | Copy of the text before it |
| First edit when the newest copy is over 10 minutes old | Copy kept |
| Automatic copy on an up-to-date save | `conflict` false, `backup_id` null |
| Stale save | `conflict` true, as today |
| Prune: over 500 copies, some older than 30 days | Only old ones beyond the newest 500 go |

## What it does not cover

- A small deletion (under 100 characters and under half the note) made within 10 minutes of the last copy.
- Someone with the token who saves many times can push older copies off the page. Recent copies are not deleted, so they stay in the database.
- It does not stop anyone with the token or the web password from reading or changing the note.

## What was checked

The rule was run against the table from migration 021 in an in-memory SQLite database, with a simulated clock: clearing long and short notes, 30 minutes of typing (3 copies), paste-over, block deletion, typo fix, the first edit after a day, the reply fields, a flood of saves, pruning, and the known limit above. All behaved as described. It has **not** been run inside Andy, and the existing Andy tests were not run with it.

## Choices to confirm

| Setting | Proposed | Trade-off |
|---|---|---|
| Time between copies | 10 minutes | Shorter loses less and makes more rows |
| "A lot" removed | 100 characters or half | Lower catches more small deletions |
| Pruning | Beyond 500 and older than 30 days | Can be left out; the table then only grows |
