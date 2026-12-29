# dsc-font

The `Dotfiles/Font` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It makes the font files in a directory available to the OS, where installing them there isn't enough: Windows loads only the fonts registered with the user, and Termux renders only `~/.termux/font.ttf`. Placing the files is a job for [`Dotfiles/Download`](../dsc-download/README.md). How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-font manifest` prints the resource manifest, which names the binary as its executable. `install:binaries` writes it beside the binary on Windows and Termux, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema is generated from the `Instance` struct in `src/instance.rs`, so the struct's doc comments are the properties' descriptions. `tests/snapshots/` holds what the binary prints. The struct rejects unknown properties. `set` declares `implementsPretest`.

## Instance properties

1. `path` (required) is the directory holding the font files.
1. `revision` identifies the fonts' current build, such as `[reference(resourceId('Dotfiles/Download', '<name>')).digest]`. Termux reloads its font when it changes.
1. `termuxFont` is a font file directly in `path` for Termux to use. It applies on Termux only and is an error elsewhere, and a `set` fails when the file is missing rather than link to nothing.

`get` and `test` report `registered` on Windows, and for an instance with `termuxFont`, `termuxLinked` and `termuxReloaded`, so a `set` that changes any of them shows the change. `test` adds `_inDesiredState`.

## Windows registration

Each `.ttf`, `.ttc` and `.otf` file directly in `path` gets a value under `HKCU\Software\Microsoft\Windows NT\CurrentVersion\Fonts`, named for the file and its type, such as `Mono-Regular (TrueType)`, and holding the file's full path. A value of that name pointing elsewhere is repointed. A value under any other name is deleted when it points into `path`, as one for a font no longer there does, or at a copy of one of `path`'s fonts in the font folder `path` sits in, matched by file name, as one an earlier installer wrote there under the font's full name does. Values pointing anywhere else are left alone. Two fonts that would register under one name, such as `Mono.ttf` and `Mono.ttc`, fail the instance. `test` compares the files with the registry itself, so no record is kept, and a `path` not created yet holds no fonts. `set` unloads the fonts whose registrations it removes or repoints, loads each font it registers into the session with `AddFontResource`, and broadcasts `WM_FONTCHANGE` even when a step fails partway, so programs started afterwards can use them before the next sign-in. `get` and `test` only read the registry, and a user with no Fonts key has no registrations.

## Termux reload record

`~/.termux/font.ttf` links to `termuxFont`, and `termux-reload-settings` makes open sessions read it. The reload leaves nothing behind to test, so after it succeeds `path` records, in `.font.termux`, the revision and font it reloaded. A reload is due when that record names another, and relinking removes it first, so a reload that fails is retried by the next `set`.

## Platform behavior

Linux and macOS need no instance: fontconfig and CoreText find fonts in their directories themselves.
