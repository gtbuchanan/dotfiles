# Tests for the Windows DSC documents (home/.chezmoitemplates/dsc/admin.yaml
# and dsc/user.yaml): every resource a `dependsOn` names has to be in the
# same rendered document, or dsc rejects the whole document before applying
# any of it. Shards drop resources by host type, so each document is checked
# under every host type.
#
# The suite skips anywhere but Windows, where the shards it checks render. CI
# has no `chezmoi init` config, so the render supplies the data the shards
# read.

BeforeDiscovery {
  $script:Applicable = $IsWindows -and [bool](Get-Command chezmoi -ErrorAction SilentlyContinue)
  $script:Cases = foreach ($document in 'admin', 'user') {
    foreach ($hosttype in 'ewn', 'personal') {
      @{ Document = $document; HostType = $hosttype }
    }
  }
}

Describe 'Windows DSC documents' -Skip:(-not $script:Applicable) {

  BeforeAll {
    $script:source = Join-Path (Split-Path $PSScriptRoot -Parent) 'home'

    function script:Get-Rendered([string] $Document, [string] $HostType) {
      $data = @{ font = 'CaskaydiaCove NF'; fontpack = 'CascadiaCode'; hosttype = $HostType } |
        ConvertTo-Json -Compress
      $rendered = "{{ includeTemplate `"dsc/$Document.yaml`" . }}" |
        chezmoi execute-template --source $script:source --no-tty --override-data $data
      if ($LASTEXITCODE -ne 0) { throw "rendering dsc/$Document.yaml failed" }
      $rendered -join "`n"
    }
  }

  It 'declares every resource the <Document> document depends on for <HostType>' `
    -ForEach $script:Cases {
    $rendered = Get-Rendered $Document $HostType
    $declared = [regex]::Matches($rendered, '-\s+name:\s*(\S+)\s*\n\s+type:\s*(\S+)') |
      ForEach-Object { "$($_.Groups[2].Value)/$($_.Groups[1].Value)" }
    $referenced = [regex]::Matches($rendered, "resourceId\('([^']+)',\s*'([^']+)'\)") |
      ForEach-Object { "$($_.Groups[1].Value)/$($_.Groups[2].Value)" } |
      Sort-Object -Unique

    $referenced | Where-Object { $_ -notin $declared } | Should -BeNullOrEmpty
  }
}
