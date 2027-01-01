# Nerd Font

Every terminal, editor, prompt, and diff tool in this repo renders a
Nerd Font so [Starship](https://starship.rs), tmux, airline, and the
Claude statusline can use powerline arrows and other glyphs without
falling back to tofu boxes. Two chezmoi template variables drive the
whole setup; each platform plugs them into its own installer and
config files.

## File Map

| File                                                                                                                                                                                            | Role                                                   |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| [`home/.chezmoi.yaml.tmpl`](../home/.chezmoi.yaml.tmpl)                                                                                                                                         | Defines `.font` and `.fontpack` — the canonical names  |
| [`home/.chezmoidata/nerd-fonts.yaml`](../home/.chezmoidata/nerd-fonts.yaml)                                                                                                                     | Pinned Nerd Fonts release (Renovate-tracked)           |
| [`home/.chezmoitemplates/dsc/user/nerd-font.yaml`](../home/.chezmoitemplates/dsc/user/nerd-font.yaml)                                                                                           | Download and checksum; Windows and Termux registration |
| [`home/.chezmoitemplates/kdiff3rc.cmm`](../home/.chezmoitemplates/kdiff3rc.cmm)                                                                                                                 | KDiff3 font (merge tool)                               |
| [`home/.chezmoitemplates/vscode_settings.json`](../home/.chezmoitemplates/vscode_settings.json)                                                                                                 | Sets `editor.fontFamily` (with Consolas fallback)      |
| [`home/AppData/Local/Packages/Microsoft.WindowsTerminal_*/LocalState/settings.json.tmpl`](../home/AppData/Local/Packages/Microsoft.WindowsTerminal_8wekyb3d8bbwe/LocalState/settings.json.tmpl) | Windows Terminal profile font                          |
| [`home/dot_config/wezterm/wezterm.lua.tmpl`](../home/dot_config/wezterm/wezterm.lua.tmpl)                                                                                                       | WezTerm font                                           |

## Two Variables

The font name a consumer sees and the name an installer takes aren't
the same string, so [`.chezmoi.yaml.tmpl`](../home/.chezmoi.yaml.tmpl) defines both:

- **`.font`** — the **font family** name as the OS reports it. Every app
  config interpolates this into its font-family setting. A Nerd Font carries
  two family names, and the platforms disagree on which one they report: macOS
  reports the typographic name (`CaskaydiaCove Nerd Font`), while Windows GDI
  reports the legacy short one (`CaskaydiaCove NF`), which is also the default
  elsewhere. Most apps resolve either, but Qt on macOS (KDiff3) and the
  `System.Drawing` lookup in the winget install check each accept only the
  name their platform reports.
- **`.fontpack`** — the **Nerd Fonts pack** identifier
  (`CascadiaCode`). Used only by the installers.

Splitting them keeps every consumer pointing at a single source of
truth and makes swapping fonts a two-line edit in
[`.chezmoi.yaml.tmpl`](../home/.chezmoi.yaml.tmpl).

## Platform Installers

Every OS downloads `.fontpack` straight from the Nerd Fonts release pinned in
[`nerd-fonts.yaml`](../home/.chezmoidata/nerd-fonts.yaml) and verifies the
archive against the `SHA-256.txt` published in the same release, failing the
apply on a mismatch or a renamed asset. The DSC user document does this
through a `Dotfiles/Download` resource in its
[`nerd-font`](../home/.chezmoitemplates/dsc/user/nerd-font.yaml) shard, which
reaches the network only when the pinned URL changes.

Windows and Termux need more than the files, which a
[`Dscar/Font`](https://github.com/dscar-rs/dscar/blob/main/crates/font/docs/font.md) resource in the same shard
supplies:

- **Windows** loads only the fonts registered with the user, so the resource
  points each file's value under `HKCU\Software\Microsoft\Windows
NT\CurrentVersion\Fonts` at the pack and loads it into the session.
- **Termux** renders only `~/.termux/font.ttf`; see
  [Termux Quirk](#termux-quirk).

## Nerd Font Install Directory

The pack gets a directory of its own, `<pack>`, inside the user's font
folder, which each OS finds fonts beneath:

- **Linux and Termux** — `~/.local/share/fonts/<pack>`. fontconfig recurses,
  and notices the changed directory on its own, so no `fc-cache` runs.
- **Windows** — `%LOCALAPPDATA%\Microsoft\Windows\Fonts\<pack>`. Each
  registration holds a full path, so a subfolder works. The copies the
  `NerdFonts` PowerShell module left in the font folder itself aren't
  removed automatically: each session holds the registered fonts open until
  it ends, so delete them by hand after the first sign-out once the
  registrations point at the pack.
- **macOS** — `~/Library/Fonts/<pack>`. CoreText finds fonts in subfolders,
  which is where [getnf](https://github.com/getnf/getnf) installs them too,
  and notices new files within seconds.

A bump replaces only the files the previous install placed, which the install
directory lists.

## Termux Quirk

Termux doesn't read system font directories — it renders whatever TTF
sits at `~/.termux/font.ttf`. The `Dscar/Font` resource links that path
to the pack's Mono Regular, so a bump moves the font with no copy, and runs
`termux-reload-settings` whenever the download's digest changes, so open
sessions pick the new font up.

## Adding a New Consumer

Anywhere a new tool's config takes a font name, reference `{{ .font }}`
from a `.tmpl` file. The DSC runner installs the font after chezmoi writes
the files that name it, so on a fresh host a tool started mid-apply falls
back to another font until the apply finishes.
