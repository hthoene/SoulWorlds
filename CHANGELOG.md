# Changelog

Versions follow [SemVer](https://semver.org); below 1.0 a breaking change raises the middle number.

## Unreleased

- The plugin loads and answers `/worlds version`.
- Worlds with their properties are kept in `worlds.toml`, settings in `config.toml`, each with its last
  five versions. A damaged `worlds.toml` is named with its line and never written over.
- `/worlds reload` reads settings, worlds and texts again and names what is different.
  `/worlds config` shows and sets a setting.
