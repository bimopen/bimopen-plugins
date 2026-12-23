<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# Contributing

We accept a contribution only when every part of it can be published as open source and its
origin is clean.

- **Licence.** Code is the contributor's own work, or comes from software under an open-source
  licence compatible with this repository's (AGPL-3.0-or-later), with its notices kept.
  A plugin of yours under another licence, closed source included, is welcome in BIMopen: keep it
  in a repository of your own.
- **Origin of format knowledge.** What a plugin knows about a file format comes from published
  specifications, open standards, or a documented clean-room process: the people who study a
  format and the people who write the code are kept apart, and only a written description passes
  between them. We do not accept work based on decompiled or disassembled software, leaked or
  licensed SDKs, documents under a non-disclosure agreement, or terms of use that forbid it.
- **No third-party content.** Nothing taken from inside someone else's files (components,
  templates, icons, texts, sample projects) unless its licence allows redistribution.
- **Trademarks** are named only to identify a format.
- **Sign-off.** Every commit carries a `Signed-off-by:` line (`git commit -s`), by which the
  author certifies the [Developer Certificate of Origin](https://developercertificate.org/):
  they have the right to submit the work under the repository's licence.
- **Tests.** A plugin passes the conformance tests of its contract, in the 15 languages of the
  program.

A pull request that does not meet these rules is closed, whatever its quality.
