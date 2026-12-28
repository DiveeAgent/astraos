# The same places for programs in a login shell as in the rest of the session:
# ours, those for the system, and what tpkg brings.
for d in /System/Core /usr/sbin /sbin /var/tpkg/bin; do
	case ":$PATH:" in *":$d:"*) ;; *) PATH="$PATH:$d" ;; esac
done
unset d
export PATH
