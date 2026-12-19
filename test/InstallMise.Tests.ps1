# Tests for the Windows mise installer
# (home/.chezmoiscripts/windows/run_onchange_before_00-install-mise.ps1.tmpl),
# which installs the version pinned in home/.chezmoidata/mise.yaml through the
# install.ps1 that release publishes. The Linux and macOS counterpart is
# covered by install_mise_test.sh.
#
# Each case runs the rendered script in a child pwsh, as in
# RdpCommand.Tests.ps1, so the MISE_ variables it sets never reach Pester's own
# session. Nothing real is reached: $HOME and the temp directory point into a
# sandbox, and an `Invoke-WebRequest` function shadowing the cmdlet serves a
# fake install.ps1 from a fixture directory and logs each URL. The fake records
# the MISE_ variables it ran with, so what is asserted is which installer the
# script fetches and what it asks that installer to do; the installer's own
# behavior is upstream's to test.
#
# The script deploys only on Windows and builds Windows paths, so the suite
# skips anywhere else.
#
#   mise run test:pester [-- -FilterName '*install mise*']

BeforeDiscovery {
  $script:Applicable = $IsWindows -and [bool](Get-Command chezmoi -ErrorAction SilentlyContinue)
}

Describe 'install mise' -Skip:(-not $script:Applicable) {

  BeforeAll {
    $script:root = Split-Path $PSScriptRoot -Parent
    $script:chezmoiSource = Join-Path $script:root 'home'
    $script:source = Join-Path $script:chezmoiSource `
      '.chezmoiscripts/windows/run_onchange_before_00-install-mise.ps1.tmpl'

    $script:rendered = Join-Path ([IO.Path]::GetTempPath()) "install-mise-$PID.ps1"
    Get-Content -LiteralPath $script:source -Raw |
      chezmoi execute-template --source $script:chezmoiSource --no-tty |
      Set-Content -LiteralPath $script:rendered -Encoding utf8
    $script:version = chezmoi execute-template --source $script:chezmoiSource --no-tty `
      '{{ .mise_version }}'

    $script:probe = Join-Path ([IO.Path]::GetTempPath()) "install-mise-probe-$PID.ps1"
    Set-Content -LiteralPath $script:probe -Encoding utf8 -Value @'
param([string] $Rendered, [string] $Sandbox)
$ErrorActionPreference = 'Stop'
# A run under `mise run` inherits mise's own MISE_ variables; start without
# them so only what the script sets reaches the installer.
Get-ChildItem env:MISE_* | Remove-Item
$env:INSTALLER_ENV = Join-Path $Sandbox 'installer.env'
$env:TEMP = $env:TMP = Join-Path $Sandbox 'temp'
function Invoke-WebRequest {
  param([string] $Uri, [string] $OutFile, [switch] $UseBasicParsing)
  Add-Content -LiteralPath (Join-Path $Sandbox 'downloads.log') -Value $Uri
  $published = Join-Path $Sandbox "release/$(($Uri -split '/')[-1])"
  if (-not (Test-Path -LiteralPath $published)) {
    throw "Response status code does not indicate success: 404 (Not Found)."
  }
  Copy-Item -LiteralPath $published -Destination $OutFile
}
Set-Variable -Name HOME -Value $Sandbox -Force
& $Rendered
'@

    function script:Invoke-Installer {
      & pwsh -NoLogo -NoProfile -NonInteractive -File $script:probe `
        -Rendered $script:rendered -Sandbox $script:sandbox *> $null
      $LASTEXITCODE
    }

    # Publishes an install.ps1 that records the MISE_ variables it ran with,
    # then runs $Then.
    function script:Publish-Installer([string] $Then = '') {
      Set-Content -LiteralPath (Join-Path $script:sandbox 'release/install.ps1') `
        -Encoding utf8 -Value @"
Get-ChildItem env:MISE_* |
  ForEach-Object { "`$(`$_.Name)=`$(`$_.Value)" } |
  Set-Content -LiteralPath `$env:INSTALLER_ENV
$Then
"@
    }

    # The value the installer ran with for variable $Name, or nothing.
    function script:Get-InstallerSaw([string] $Name) {
      $recorded = Join-Path $script:sandbox 'installer.env'
      if (-not (Test-Path -LiteralPath $recorded)) { return }
      Get-Content -LiteralPath $recorded |
        Where-Object { $_.StartsWith("$Name=") } |
        ForEach-Object { $_.Substring($Name.Length + 1) }
    }
  }

  AfterAll {
    foreach ($path in $script:rendered, $script:probe) {
      if ($path) { Remove-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue }
    }
  }

  BeforeEach {
    $script:sandbox = Join-Path ([IO.Path]::GetTempPath()) "install-mise-test-$PID-$(New-Guid)"
    foreach ($dir in 'release', 'temp') {
      New-Item -ItemType Directory -Path (Join-Path $script:sandbox $dir) -Force | Out-Null
    }
  }

  AfterEach {
    if ([IO.Directory]::Exists($script:sandbox)) {
      [IO.Directory]::Delete($script:sandbox, $true)
    }
  }

  It 'fetches the installer from the pinned release' {
    Publish-Installer

    Invoke-Installer
    Get-Content -LiteralPath (Join-Path $script:sandbox 'downloads.log') -TotalCount 1 |
      Should -Be "https://github.com/jdx/mise/releases/download/v$script:version/install.ps1"
  }

  It 'runs the installer' {
    Publish-Installer

    Invoke-Installer | Should -Be 0
    Join-Path $script:sandbox 'installer.env' | Should -Exist
  }

  It 'asks for the pinned version' {
    Publish-Installer

    Invoke-Installer
    Get-InstallerSaw 'MISE_VERSION' | Should -Be $script:version
  }

  It 'installs into the local bin' {
    Publish-Installer

    Invoke-Installer
    Get-InstallerSaw 'MISE_INSTALL_PATH' | Should -Be "$script:sandbox\.local\bin\mise.exe"
  }

  It 'downloads only from GitHub' {
    Publish-Installer

    Invoke-Installer
    Get-InstallerSaw 'MISE_INSTALL_FROM_GITHUB' | Should -Be '1'
  }

  It 'leaves the user Path alone' {
    Publish-Installer

    Invoke-Installer
    Get-InstallerSaw 'MISE_INSTALL_MODIFY_PATH' | Should -Be '0'
  }

  It 'removes the downloaded installer when it fails' {
    Publish-Installer -Then "throw 'installer failed'"

    Invoke-Installer | Should -Not -Be 0
    Get-ChildItem -LiteralPath (Join-Path $script:sandbox 'temp') | Should -BeNullOrEmpty
  }
}
