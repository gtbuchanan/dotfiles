#!/usr/bin/env bats
#
# Tests for the macOS, Linux and Termux DSC documents
# (home/.chezmoitemplates/dsc/admin.yaml and dsc/user.yaml), checking the
# dependsOn checks dsc runs before applying any of a document.
# test/DscDocuments.Tests.ps1 checks the Windows documents.
#
# Each document renders for every OS and host type through --override-data,
# so the suite checks all of them on any host. A shard that asks the host
# whether a tool is installed still asks the host running the suite.

bats_load_library bats-support
bats_load_library bats-assert

ROOT="$BATS_TEST_DIRNAME/.."
DOCUMENTS="$BATS_FILE_TMPDIR/documents"

# Rendering is the slow part, and both tests read the same documents.
setup_file() {
  command -v chezmoi >/dev/null 2>&1 || skip 'chezmoi not available'
  mkdir -p "$DOCUMENTS"
  local os hosttype document data
  for os in android darwin linux; do
    for hosttype in ewn personal; do
      data=$(printf '{"chezmoi":{"os":"%s"},"codeDir":"code","font":"CaskaydiaCove NF","fontpack":"CascadiaCode","hosttype":"%s"}' "$os" "$hosttype")
      for document in admin user; do
        chezmoi execute-template --source "$ROOT/home" --no-tty --override-data "$data" \
          "{{ includeTemplate \"dsc/$document.yaml\" . }}" \
          >"$DOCUMENTS/$os-$hosttype-$document.yaml"
      done
    done
  done
}

# Prints a document's resources in order, one `resource<TAB>type/name` line
# each, followed by one `depends<TAB>type/name<TAB>type/name` line for each
# resource its dependsOn names.
resources() { # $1 = rendered document
  # BSD awk takes no \x27 in a regex, so the quote comes in as q.
  awk -v q="'" '
    BEGIN { id = "resourceId\\(" q "[^" q "]+" q ", *" q "[^" q "]+" q "\\)" }
    /^  - name:/ { name = $3; next }
    /^    type:/ && name != "" { key = $2 "/" name; print "resource\t" key; name = ""; next }
    key != "" {
      line = $0
      while (match(line, id)) {
        split(substr(line, RSTART, RLENGTH), part, q)
        line = substr(line, RSTART + RLENGTH)
        print "depends\t" key "\t" part[2] "/" part[4]
      }
    }
  ' "$1"
}

# Prints each `dependent -> dependency` whose dependency the document never
# declares, prefixed with the document's file name.
undeclared() { # $1 = rendered document
  resources "$1" | awk -F'\t' -v doc="$(basename "$1")" '
    $1 == "resource" { declared[$2] = 1; next }
    { pending[++n] = $2 " -> " $3; target[n] = $3 }
    END { for (i = 1; i <= n; i++) if (!(target[i] in declared)) print doc ": " pending[i] }
  '
}

# Prints each `dependent -> dependency` whose dependency is declared after
# its dependent, prefixed with the document's file name.
declared_late() { # $1 = rendered document
  resources "$1" | awk -F'\t' -v doc="$(basename "$1")" '
    $1 == "resource" { declared[$2] = 1; next }
    !($3 in declared) { print doc ": " $2 " -> " $3 }
  '
}

# Runs a check over every rendered document, printing what each finds.
each_document() { # $1 = check
  local document
  for document in "$DOCUMENTS"/*.yaml; do
    "$1" "$document"
  done
}

# dsc rejects a document whose dependsOn names a resource it lacks.
@test "every document declares each resource it depends on" {
  run each_document undeclared
  assert_output ''
}

# dsc 3.4.0-preview.4 reports a circular dependency, naming none, when a
# resource comes before a dependency that has dependencies of its own.
@test "every document declares each dependency before its dependents" {
  run each_document declared_late
  assert_output ''
}

# Prints the file name of a user document with no Dscar.Mise/GlobalTools
# instance.
without_mise_install() { # $1 = rendered document
  case $1 in *-user.yaml) ;; *) return ;; esac
  resources "$1" | grep -qx $'resource\tDscar.Mise/GlobalTools/miseInstall' ||
    basename "$1"
}

# Prints each Dscar.Pnpm/GlobalPackageList resource whose dependsOn doesn't name
# mise's install, which is what puts pnpm on a new host.
pnpm_without_mise() { # $1 = rendered document
  resources "$1" | awk -F'\t' -v doc="$(basename "$1")" '
    $1 == "resource" && $2 ~ /^Dscar\.Pnpm\/GlobalPackageList\// { pnpm[$2] = 1 }
    $1 == "depends" && $3 == "Dscar.Mise/GlobalTools/miseInstall" { ordered[$2] = 1 }
    END { for (key in pnpm) if (!(key in ordered)) print doc ": " key }
  '
}

# Prints the file name of a user document with no agentSkills instance.
without_agent_skills() { # $1 = rendered document
  case $1 in *-user.yaml) ;; *) return ;; esac
  resources "$1" | grep -qx $'resource\tDscar.FileSystem/SymlinkList/agentSkills' ||
    basename "$1"
}

@test "every user document links the agent skills" {
  run each_document without_agent_skills
  assert_output ''
}

@test "every user document installs mise's pins" {
  run each_document without_mise_install
  assert_output ''
}

@test "every pnpm global depends on mise's install" {
  run each_document pnpm_without_mise
  assert_output ''
}
