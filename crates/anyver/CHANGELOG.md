# Changelog

## 0.3.1

### Features

- `VersionReq`, `Comparator`, and `Operator` implement `Hash`.

## 0.3.0

### Breaking Changes

- `Eq`, `Hash`, and `Ord` of `Version` include the spelling, so `5`, `5.0`, `05`, and
  `5+build.7` are different values. `Version::cmp_precedence` compares by precedence,
  which ignores trailing zeros, leading zeros, and build metadata. `Ord` orders by
  precedence and breaks ties by spelling. Requirement matching is unchanged.
- The fields of `Comparator` are private. Use `Comparator::new`, `Comparator::wildcard`,
  and the accessors.
- `Operator` is `#[non_exhaustive]`.
- `Version::build_metadata` returns `Option<&str>`.
- `ParseError` no longer implements `Serialize` and `Deserialize`, and some messages
  changed.
- The `serde` feature is no longer enabled by default.

### Features

- `Version::cmp_precedence` and `Version::prerelease`.
- `Comparator::new`, `Comparator::wildcard`, and accessors.
- `VersionReq` implements `FromIterator<Comparator>` and `From<Comparator>`.

## 0.2.0

### Breaking Changes

- A comparator's version without a prerelease denotes a line: all versions whose
  release components start with it, including prereleases. `>=3,<4` matches `3.0-rc.1`
  but not `4.0-rc.1`. `>` and `<=` depend on how many components the requirement
  spells, as in Cargo. `==` and `!=` stay exact.

### Features

- Wildcards, such as `3.*` and `!=3.*`, match or exclude a whole line.

## 0.1.0

Initial release.
