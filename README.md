# Scripting Library

A personal collection of tools for everyday development and desktop tasks. Each tool runs independently. Use the directory below to find the script and environment you need.

## Tool directory

| Tool | Environment | What it does |
| --- | --- | --- |
| [Git push helper for Linux](linux/gitpush%20%28updated%29/gitpush.sh) | Bash and Git | Stages changes, commits, and pushes to `origin`. Supports amending the last commit and pulling before a push. |
| [Git push helper for Windows](windows/gitpush.sh) | Git Bash | Stages changes across the current repository, commits on the checked-out branch, and pushes the named local branch to `origin`. |
| [Disk Detective](linux/disk_detective.py) | Linux desktop, Python 3, Tkinter | Lists installed packages and folders by size. Review the removal commands before confirming deletion. |
| [Package maintenance](linux/start.sh) | Debian or Ubuntu, APT, sudo | Refreshes the package index, upgrades packages, and removes unused dependencies. The upgrade and removal steps use `-y`. |
| [Touchpad reset](linux/mouse.sh) | Linux, sudo | Reloads the `i2c_hid_acpi` kernel module to recover an unresponsive touchpad or mouse that uses that driver. |
| [Checkbox selector](office/script.js) | Browser developer console | Selects checkboxes on list pages such as Zoho Marketing. Replace the sample names with one name per line. Matching is case-insensitive and includes partial matches. |
| [NotesVault](NotesVault/) | Web browser | Edits rich-text notes in a local folder, with a browser-storage fallback and ZIP export. |
| [Zipper](zipper/README.md) | Rust and Cargo to build | Archives a file or directory as a ZIP. When archiving a repository, it respects `.gitignore` and skips `.env*` files by default. |

## Usage examples

Run these examples from the root of this repository.

### Commit and push changes

On Linux, inspect the available options before choosing a branch. The second command stages changes, commits them, and pushes to `main`. The `--main` flag keeps the helper from switching to `master` when both branches exist.

```bash
bash "linux/gitpush (updated)/gitpush.sh" --help
bash "linux/gitpush (updated)/gitpush.sh" "Update README" main --main
```

An empty message (`""`) amends the previous commit and pushes with `--force-with-lease`. The `--pull` option pulls before committing. The separate `pull` command resets the checkout to the remote branch and removes untracked files and directories after confirmation. For setup as a reusable shell command, see the [Linux installation guide](linux/gitpush%20%28updated%29/README.md).

On Windows, run the helper in Git Bash. It commits on the checked-out branch, so pass that branch's name as the second argument.

```bash
bash windows/gitpush.sh "Update README" "$(git branch --show-current)"
```

### Open NotesVault

Serve the app locally with Python 3, then open [NotesVault on localhost](http://localhost:8000) and choose **Select Vault Folder**. If the browser lacks folder access, NotesVault offers browser storage.

```bash
python3 -m http.server 8000 --bind 127.0.0.1 --directory NotesVault
```

### Archive a project with Zipper

Install the CLI from this checkout and archive the `NotesVault` folder. This creates `~/Downloads/NotesVault.zip`.

```bash
cargo install --path ./zipper
zipper NotesVault
```

Use `-o` to choose a different output directory or ZIP filename. See the [Zipper usage guide](zipper/USAGE.md) for more examples.

## License

These tools are free to use. This repository does not include a formal license.
