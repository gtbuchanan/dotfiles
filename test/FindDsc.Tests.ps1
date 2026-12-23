# Tests for Find-Dsc (home/.chezmoitemplates/find-dsc.ps1), which the Windows
# DSC runners include to find the real dsc executable, installing its mise
# pin on a host that lacks it. find_dsc in find-dsc.sh is its POSIX
# counterpart, covered by find_dsc.bats.
#
# The partial is plain PowerShell, so it is dot-sourced as it stands rather
# than rendered. mise is mocked: dsc is installed once the mock has seen an
# install, or from the start where a case says so.

Describe 'Find-Dsc' {

  BeforeAll {
    . (Join-Path (Split-Path $PSScriptRoot -Parent) 'home/.chezmoitemplates/find-dsc.ps1')
  }

  BeforeEach {
    $script:installed = $false
    $script:calls = [Collections.Generic.List[string]]::new()
    Mock mise {
      $script:calls.Add("$args")
      if ($args -contains 'install') {
        $script:installed = $true
        $global:LASTEXITCODE = 0
      }
      elseif ($script:installed) {
        $global:LASTEXITCODE = 0
        '/opt/dsc/dsc'
      }
      else {
        $global:LASTEXITCODE = 1
      }
    }
  }

  It 'returns the installed dsc' {
    $script:installed = $true

    Find-Dsc | Should -Be '/opt/dsc/dsc'
  }

  It 'leaves an installed dsc to mise' {
    $script:installed = $true

    $null = Find-Dsc

    $script:calls | Should -Not -Contain "-C $HOME install github:PowerShell/DSC"
  }

  It 'installs the dsc pin when mise has none' {
    Find-Dsc | Should -Be '/opt/dsc/dsc'
  }

  It 'throws when the install leaves no dsc' {
    Mock mise { $global:LASTEXITCODE = 1 }

    { Find-Dsc } | Should -Throw '*dsc is not installed*'
  }
}
