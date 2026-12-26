---
name: powershell-safe
description: Careful PowerShell commands on Windows
---
- Look before changing: Get-* commands first.
- Use -LiteralPath and quote paths.
- Before deleting or overwriting, list the targets and use -WhatIf.
- Use full cmdlet names, no aliases.
- One step per command. Check $LASTEXITCODE for native programs.
- Never disable security features or elevate without the user asking.
