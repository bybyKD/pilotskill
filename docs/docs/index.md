# Quick start

## What you’ll do

Install the CLI, preview a task against your local skill files and optionally connect PilotSkill to Codex. The first preview does not change your Codex settings.

## 1. Install the binary

On Apple Silicon macOS or x86-64 Linux, run

~~~sh
curl -fsSL https://bybykd.github.io/pilotskill/install.sh | sh
~~~

The installer downloads a pinned beta, verifies its SHA-256 and places `pilotskill` in `~/.local/bin`. It refuses to overwrite a different existing file.

If that directory is not on your PATH, run the binary by its full path or add it for your current shell

~~~sh
export PATH="$HOME/.local/bin:$PATH"
pilotskill --version
~~~

Review the [installer source](../install.sh) or see [installation options](install.html) for other platforms.

## 2. Try a preview

Run this from a project directory that contains or can discover your skills

~~~sh
pilotskill preview "Diagnose the bug and write regression tests"
~~~

PilotSkill lists relevant skills and a short reason for each. An empty result can be useful when the task does not need a skill. To try the bundled sample catalog without any installed skills, run `pilotskill demo`.

:::note
An empty preview is normal when the task has no matching skill. Run `pilotskill demo` to see a sample recommendation.
:::

## 3. Connect Codex if you want

Preview the integration plan first

~~~sh
pilotskill install
~~~

Review the paths, changes and approval hash. Apply only after reviewing the plan. Continue with [Connect Codex](connect-codex.html) for the approval and hook-trust steps.

## Next steps

- [Discover skills](discovery.html) explains which folders are searched.
- [Route a task](routing.html) covers the local registry and context budget.
- [Troubleshoot](troubleshooting.html) if a command or recommendation looks wrong.

## Windows

On x86-64 Windows, open PowerShell and run

~~~powershell
irm https://bybykd.github.io/pilotskill/install.ps1 | iex
~~~

See [installation options](install.html) for the installed path and upgrade instructions.
