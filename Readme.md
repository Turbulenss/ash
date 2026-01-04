# ash (just an idea yet)

`ash` is a safe replacement for `rm` with restore support, filters, and metadata.

Files are not deleted immediately. They can be listed and restored later.

---

## Remove files

```bash
ash rm <file | wildcard> [options]
```

Options:

* `--size '+60MB,-120MB'`  size filter
* `--older '30d'`          age filter
* `--note 'text'`          attach note
* `--force`                skip safety checks
* `--noconfirm`            no prompt

Examples:

```bash
ash rm *.log --size '+60MB'
ash rm ~/.cache/* --older '30d'
ash rm secrets.txt --note "old key"
```

---

## List removed files

```bash
ash ls [options]
```

Options:

* `--recent`
* `--older '30d'`
* `--dir <path>`
* `--json`

Examples:

```bash
ash ls --recent
ash ls --dir ~/.config --older '30d'
ash ls --json
```

---

## Restore files

```bash
ash restore <file | wildcard> [options]
```

Options:

* `--dir <path>`   restore destination
* `--older '30d'`

Examples:

```bash
ash restore config.json
ash restore *.conf --dir ~/currentdir
```

---

## Time & Size

Time: `10s`, `5m`, `2h`, `7d`, `30d`

Size: `+60MB`, `-120MB`, `+10MB,-1GB`

---

## Notes

* No permanent deletion by default
* Metadata stored per removal
* JSON output is stable for scripting
