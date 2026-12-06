0027 - License, README and going public

Files written
- LICENSE.txt: "MNX Open License 1.0". Permissive (use, change, share, sell) with four
  conditions: keep "Copyright (c) 2026 Monsif biy" and the license text; the author name at
  the top of each file stays at the top; products show "Based on MNX by Monsif biy"; changes
  are stated and the names MNX / mnx-glass are not reused as another product's brand.
  Plain English wording, MIT-like in spirit, so it is easy to read and hard to argue about.
  Contributions come in under the same license. Dependencies keep their own licenses.
- README.txt: rewritten for the keyboard (features, install, build, layout, privacy, license,
  short Darija section). The old text described the removed demo app.
- Every .rs / .kt / .kts / .wgsl / .yml / .toml file got a first line:
  "Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt" (139 files; Cargo.lock skipped).
- Cargo.toml: license = "LicenseRef-MNX-Open-1.0", authors = ["Monsif biy"] for all crates.
- App Home page subtitle shows "by Monsif biy".

Checked before going public
- No keystore, password or token in the tree; signing uses GitHub secrets only; .gitignore
  keeps target/, *.jks and *.keystore out.
- Tests pass (cargo test -p mnx-keyboard) and the workspace checks after the header change.

Not a lawyer: the license is custom text; for a special case ask one.
