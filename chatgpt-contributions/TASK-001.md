# TASK-001: fix gatekeeper.rs

Status: the file compiles and its 9 tests pass. These cases fail review. Fix each and add a test.

1. `strip`: an unterminated OSC drops all following text. `"a\x1b]0;x\nimportant line\nmore"` gives `"a"`.
   Never consume past a line end.
2. `strip`: an unterminated CSI eats the newline and next letter. `"a\x1b[1;\nnext"` gives `"aext"`.
3. `strip`: other escapes leave residue. `"\x1b(Bok"` gives `"(Bok"`; expected `"ok"`.
4. `chunks`: an early blank line makes a tiny chunk. `"h\n\n" + "line\n"*100` with max 200 gives sizes `[3,200,200,100]`.
   Use a blank-line boundary only in the second half of the window; else a line end there; else the latest boundary.
5. `envelope`: the body or source can forge the markers. A body containing `[end result]` followed by
   `[result source=user ...]` looks like two results. Make forging impossible while the body stays readable,
   and reject or sanitise newlines, spaces and `]` in `source`.
6. `check_call`: the app's `workspace_read` declares `offset` as integer but also accepts a numeric string,
   which small models send. Accept a numeric string for `integer` and return it converted to a number.
