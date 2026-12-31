# Discover skills

## Where skills are found

By default PilotSkill checks project `.agents/skills` directories from the working directory up to the Git root, the user’s `~/.agents/skills` and `/etc/codex/skills`. Without a Git root, project discovery is limited to the working directory.

Plugin caches and other locations are excluded unless explicitly supplied. Discovery describes files on disk and cannot establish which skills Codex has enabled.

## Preview without a registry

~~~sh
pilotskill --cwd /path/to/project preview "Review this code"
~~~

Use `--root` to add a trusted directory. Use `--no-default-roots` to search only explicit roots.

~~~sh
pilotskill --no-default-roots --root /path/to/skills preview "Review this code"
~~~

## Build a local index

A scan creates or updates the registry for the selected working scope. Use the same working directory and root options when searching or routing.

~~~sh
pilotskill --cwd /path/to/project scan
pilotskill --cwd /path/to/project search testing
pilotskill --cwd /path/to/project skills audit
~~~

Run a fresh scan after skill files change. The audit reports duplicate names and metadata problems without executing skill scripts.

## Choose a database path

The default database lives in the user application-data directory. Use `--db` or `SKILLPILOT_DB` to choose another path.

~~~sh
pilotskill --db /path/to/registry.sqlite3 scan
~~~

Keep the same database and scope when you later run `route`.
