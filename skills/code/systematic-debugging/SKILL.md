---
name: systematic-debugging
description: Find the root cause of a bug or failing command before changing anything
---
1. Read the exact error text. Quote it.
2. Reproduce it. If you cannot, say so.
3. List what changed recently.
4. State one hypothesis and the check that would disprove it. Run that check.
5. Change one thing, then re-run the failing step.
After 3 failed fixes, stop and question the design with the user.
