# Tests for the Windows DSC documents (home/.chezmoitemplates/dsc/admin.yaml
# and dsc/user.yaml), checking the dependsOn checks dsc runs before applying
# any of a document. Shards drop resources by host type, so each document is
# checked under every host type.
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

    # The document's resources in order, each as its type/name key and the
    # keys its dependsOn names.
    function script:Get-Resource([string] $Document, [string] $HostType) {
      $data = @{
        codeDir = 'Code'
        font = 'CaskaydiaCove NF'
        fontpack = 'CascadiaCode'
        hosttype = $HostType
      } | ConvertTo-Json -Compress
      $rendered = "{{ includeTemplate `"dsc/$Document.yaml`" . }}" |
        chezmoi execute-template --source $script:source --no-tty --override-data $data
      if ($LASTEXITCODE -ne 0) { throw "rendering dsc/$Document.yaml failed" }
      [regex]::Split(($rendered -join "`n"), '(?m)^  - (?=name:)') | Select-Object -Skip 1 |
        ForEach-Object {
          $head = [regex]::Match($_, 'name:\s*(\S+)\s*\n\s+type:\s*(\S+)')
          $references = [regex]::Matches($_, "resourceId\('([^']+)',\s*'([^']+)'\)")
          [pscustomobject]@{
            Key = "$($head.Groups[2].Value)/$($head.Groups[1].Value)"
            DependsOn = @($references | ForEach-Object { "$($_.Groups[1])/$($_.Groups[2])" })
          }
        }
    }
  }

  # dsc rejects a document whose dependsOn names a resource it lacks.
  It 'declares every resource the <Document> document depends on for <HostType>' `
    -ForEach $script:Cases {
    $resources = Get-Resource $Document $HostType

    $resources.DependsOn | Where-Object { $_ -notin $resources.Key } | Should -BeNullOrEmpty
  }

  # dsc 3.4.0-preview.4 reports a circular dependency, naming none, when a
  # resource comes before a dependency that has dependencies of its own.
  It 'declares each dependency of the <Document> document before its dependents for <HostType>' `
    -ForEach $script:Cases {
    $resources = Get-Resource $Document $HostType

    $late = for ($i = 0; $i -lt $resources.Count; $i++) {
      $earlier = $resources[0..$i].Key
      $resources[$i].DependsOn | Where-Object { $_ -notin $earlier } |
        ForEach-Object { "$($resources[$i].Key) -> $_" }
    }
    $late | Should -BeNullOrEmpty
  }

  It 'links the agent skills from the user document for <HostType>' `
    -ForEach ($script:Cases | Where-Object Document -EQ 'user') {
    $resources = Get-Resource $Document $HostType

    $resources.Key | Should -Contain 'Dscar.FileSystem/SymlinkList/agentSkills'
  }

  It 'installs mise''s pins from the user document for <HostType>' `
    -ForEach ($script:Cases | Where-Object Document -EQ 'user') {
    $resources = Get-Resource $Document $HostType

    $resources.Key | Should -Contain 'Dscar.Mise/GlobalTools/miseInstall'
  }

  # mise's install is what puts pnpm on a new host.
  It 'orders every pnpm global of the <Document> document after mise''s install for <HostType>' `
    -ForEach $script:Cases {
    $resources = Get-Resource $Document $HostType

    $resources | Where-Object Key -Like 'Dscar.Pnpm/GlobalPackageList/*' |
      Where-Object DependsOn -NotContains 'Dscar.Mise/GlobalTools/miseInstall' |
      ForEach-Object Key | Should -BeNullOrEmpty
  }
}
