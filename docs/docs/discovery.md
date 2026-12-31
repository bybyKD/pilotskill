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


## Install bundled skills

PilotSkill includes 26 optional skills in six packs. Preview a pack before installing it.

~~~sh
pilotskill skills packs
pilotskill skills install essential
pilotskill skills install essential --yes
pilotskill scan
~~~

Use `pilotskill skills install all --yes` to install every pack, or replace `essential` with a skill name. Existing or modified directories are skipped. To remove an unchanged pack, run `pilotskill skills uninstall essential --yes`. Restart Codex if it does not discover the skills immediately.

The installer does not execute bundled scripts. Some workflows require external tools. See the [catalog and licenses](https://github.com/bybyKD/pilotskill/blob/main/bundles/README.md).


## Intelligent Skill Manager

Detect project technologies, recommend skills and inspect health locally.

~~~sh
pilotskill skills detect
pilotskill skills recommend "Build a React website"
pilotskill skills doctor
pilotskill ui
pilotskill web
~~~

Use [the manager guide](https://github.com/bybyKD/pilotskill/blob/main/docs/MANAGER.md) for trusted source updates, team profiles, evaluation, dashboards and marketplace submissions.

The browser workspace opens at the local address printed by `pilotskill web`. It provides project detection, a searchable library, reviewed installation previews, recommendations, source checks and local analytics. Add `--measurements PATH` to view a saved report. The workspace defaults to the project skill directory and stops with Ctrl+C.
