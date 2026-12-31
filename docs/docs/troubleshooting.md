# Troubleshooting

## The command is not found

Check whether the binary exists and whether its directory is on your PATH

~~~sh
"$HOME/.local/bin/pilotskill" --version
export PATH="$HOME/.local/bin:$PATH"
pilotskill --version
~~~

The one-line installer leaves your shell configuration unchanged.

## No skills are recommended

Confirm the working directory and skill roots

~~~sh
pilotskill doctor
pilotskill preview "Review this code"
pilotskill skills audit
~~~

If you use the indexed route, run `scan` again in the same scope. An explanatory question or a simple task may correctly produce no recommendation.

## A skill is missing

Check that the file is named `SKILL.md` and has valid frontmatter with a name and description. Plugin cache directories are not searched by default. Add a trusted root explicitly if needed.

## Installation refuses to overwrite a file

The one-line installer preserves an existing different file or symbolic link at `~/.local/bin/pilotskill`. Inspect the existing path before moving it. A checksum mismatch stops the install before the destination is created.

## Codex does not show advice

Check `pilotskill status`, confirm the project was scanned and review hook trust in Codex. A recommendation does not prove Codex loaded a skill.

## Report a problem

Open a [GitHub issue](https://github.com/bybyKD/pilotskill/issues) with the command, platform, version and a minimal synthetic example. Remove private paths, prompts and credentials.
