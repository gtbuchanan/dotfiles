<#
.SYNOPSIS
  The real dsc executable rather than mise's shim.

.DESCRIPTION
  dsc finds its resources in its own directory, which the shim's caller has
  no other way to locate. A host that lacks it gets its pin from
  ~/.config/mise/conf.d/dsc.toml first: nothing else installs it before a
  runner needs it. Naming the tool makes mise check the whole lockfile, which
  costs seconds, so an installed dsc skips that.
#>
function Find-Dsc {
  $dsc = mise -C $HOME which dsc 2>$null
  if ($LASTEXITCODE -eq 0 -and $dsc) {
    return $dsc
  }
  mise -C $HOME install github:PowerShell/DSC | Out-Host
  $dsc = mise -C $HOME which dsc
  if ($LASTEXITCODE -ne 0 -or -not $dsc) {
    throw 'dsc is not installed. See ~/.config/mise/conf.d/dsc.toml.'
  }
  $dsc
}
