# shellcheck shell=bash
# Puts ~/.local/bin on PATH ahead of the rest, as .profile does, where the
# shell running the apply didn't. A first apply starts before .profile
# exists, and the apply installs what later scripts run into ~/.local/bin:
# mise, then the resources' programs, such as claude.
case ":$PATH:" in
*":$HOME/.local/bin:"*) ;;
*) PATH="$HOME/.local/bin:$PATH" ;;
esac
