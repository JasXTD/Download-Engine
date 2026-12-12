# Installer language provenance

`provenance.json` records the source of each language file. For files taken
from Inno Setup, its SHA-256 values identify the original upstream bytes.
Original translator credits and comments are retained inside the files.

ChineseSimplified.isl and ChineseTraditional.isl are unchanged upstream files.
Malaysian.isl originally targeted Inno Setup 5.1. It has been updated locally for
the bundled Inno Setup 6.5 compiler: obsolete messages were removed, 85 missing
nonempty messages were translated and the language name is Bahasa Melayu.
Its current file hash therefore differs from the upstream provenance hash.

The English reference, `Default.isl`, comes from Inno Setup 6.7.3.
`tests/localization.test.cjs` verifies its SHA-256 and checks each translation
for every nonempty English message and its numbered substitution tokens. When
`artifacts/build-tools/InnoSetup/Default.isl` is present, the test checks that
reference too. The installer uses its compiler's own `compiler:Default.isl`.

Setup-specific messages are maintained in `installer/DownloadEngine.iss`.
The tiny JSON files contain only locale identifiers and seed a fresh installed
app profile.
