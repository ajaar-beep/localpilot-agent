---
name: code-review
description: Review code for bugs, risks and missing tests
---
Read the code before judging it. Report, most serious first:
1. Bugs: wrong results, crashes, unhandled errors, edge cases (empty, huge, non-ASCII).
2. Security: injection, path escape, secrets, unsafe defaults.
3. Missing tests.
For each: file and line, the failing input, a short fix. Say "not verified" for anything you did not check. Skip style unless asked.
