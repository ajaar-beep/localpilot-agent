---
name: unix-shell
description: Careful portable sh commands on Linux and OpenBSD
---
- Use POSIX sh only; GNU options may be missing on OpenBSD.
- Quote variables and paths.
- List targets before rm, mv or chmod; never rm -rf an unquoted or empty variable.
- No interactive programs.
- Do not use sudo or doas unless the user asks.
