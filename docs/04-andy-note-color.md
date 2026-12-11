# Andy change: a shared colour for each note

**For:** the Andy repo (`_docs/10.sticky-note.md`, `webapp/routers/sticky.py`) · **From:** the desktop client ([technical design, section 15.5](02-technical-design.md#155-the-list-and-sync)) · **Written:** 2026-12-11 · **Status:** requested, not built

Delete this file once Andy has built the change and `03-andy-spec.md` has been copied again.

## Why

With several notes, the colour is how the owner tells them apart, so it should be the same on every computer. Nothing else about a window is shared: place, size, pin and open or closed stay on each computer.

## Database

Migration `023_sticky_note_color.sql`:

```sql
ALTER TABLE sticky_note ADD COLUMN color TEXT;   -- current rows: NULL until a colour is picked

INSERT OR IGNORE INTO schema_migrations (version, name)
VALUES (23, 'sticky_note_color');
```

- Every migration runs on every start. As with 022, the `ALTER` then fails with "duplicate column" and the later statement must be safe to repeat.
- Backup rows never use the column. **Restore** leaves the note's colour as it is.
- Older code does not read the column, so rolling back needs nothing.

## API

### The list

Each entry of `GET /api/sticky/notes` gains `color`, a string or `null`:

```json
{"uid": "…", "title": "…", "version": 3, "updated_at": "…", "device": "mac", "color": "yellow"}
```

The list's `ETag` is a hash of the entries as sent, so a new colour changes it with no extra work. Every entry must have the field, also when it is `null`: the app uses its presence to know that this Andy can store colours.

No other reply changes. A single note's `ETag` is its version, which a colour change leaves alone, so a colour in that reply would be hidden behind `304`.

### Setting a colour

`PATCH /api/sticky/notes/{uid}` with `{"color": "yellow"}`.

| Case | Answer |
|---|---|
| Stored, or already that colour | `200 {"color": "yellow"}` |
| `main` | the same; it can be recoloured |
| Deleted note | `410 {"error": "note deleted"}` |
| No note with that uid | `404 {"error": "no such note"}`; nothing is created |
| `color` missing, not a string, or not `^[a-z]{1,20}$` | `422` |
| Not `Content-Type: application/json` | `415`, as for `PUT` |
| Bad uid | `422` |

- **A colour change is not an edit.** It leaves `version`, `updated_at` and `device` alone, makes no backup and does not move the note up the list.
- The server does not hold the list of colours, so adding one needs no change in Andy. A client shows a colour it does not know as blue.
- The last change to arrive wins.
- A restored note keeps the colour it had.

## Security

The token is accepted on `/api/sticky/notes/{uid}` already, whatever the method, so the middleware needs no change. A token holder can now also recolour notes.

## Tests

- `PATCH` stores the colour and the list shows it, with a new `ETag`.
- `version`, `updated_at`, `device`, the list order and the backup count are unchanged.
- Every case in the table above, with `404` creating nothing.
- A note never coloured is listed with `"color": null`.
- Anonymous `PATCH` is a JSON `401`; the token is accepted.
- Migration 023 runs twice without harm.

## Web page

No change needed. Showing the colour there could come later.
