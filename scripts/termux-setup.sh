# shellcheck shell=sh
#
# Setup for gtb termux run, sourced before build:ci in CI's Build (android)
# job. On a device, each step finds its work already done.

# The stub models termux-keystore where the real one is missing
if ! command -v termux-keystore >/dev/null; then
  stub_bin=$(mktemp -d)
  install -m 755 test/stubs/termux-keystore "$stub_bin/termux-keystore"
  PATH="$stub_bin:$PATH"
  export PATH
fi

# hass_vault_test.sh's `chezmoi cat` needs a config answering the hosttype
# prompt, as personal, where hass-cli deploys. lintSkipExternals keeps chezmoi
# from fetching every external, as scripts/lint-templates.sh does.
if [ ! -s "$HOME/.config/chezmoi/chezmoi.yaml" ]; then
  config_tmpl=home/.chezmoi.yaml.tmpl
  hosttype_prompt=$(sed -n 's/.*promptChoiceOnce \. "hosttype" "\([^"]*\)".*/\1/p' "$config_tmpl")
  if [ -z "$hosttype_prompt" ]; then
    echo "termux-setup: could not find the hosttype prompt in $config_tmpl" >&2
    exit 1
  fi
  mkdir -p "$HOME/.config/chezmoi"
  config_tmp=$(mktemp "$HOME/.config/chezmoi/chezmoi.yaml.XXXXXX")
  # Not a pipe: POSIX sh has no pipefail to catch a failed render
  chezmoi execute-template --init --no-tty \
    --promptChoice "$hosttype_prompt=personal" --source "$PWD" \
    <"$config_tmpl" >"$config_tmp"
  sed -i '0,/^data:/s//data:\n  lintSkipExternals: true/' "$config_tmp"
  mv "$config_tmp" "$HOME/.config/chezmoi/chezmoi.yaml"
fi
