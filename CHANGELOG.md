# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.1](https://github.com/JonathanWoollett-Light/mime2/compare/v0.2.0...v0.2.1) - 2026-12-28

### Added

- update the media types from IANA's registry

## [0.2.0](https://github.com/JonathanWoollett-Light/mime2/compare/v0.1.11...v0.2.0) - 2026-12-20

### Added

- [**breaking**] store a media type as one string, with accessors, ordering and str comparisons

### Other

- look media types up in a generated perfect hash, and drop Mime's slash

## [0.1.11](https://github.com/JonathanWoollett-Light/mime2/compare/v0.1.10...v0.1.11) - 2026-12-20

### Added

- update the media types from IANA's registry

## [0.1.10](https://github.com/JonathanWoollett-Light/mime2/compare/v0.1.9...v0.1.10) - 2026-12-20

### Fixed

- name media types' constants from their subtypes, not IANA's names

## [0.1.9](https://github.com/JonathanWoollett-Light/mime2/compare/v0.1.8...v0.1.9) - 2026-12-20

### Added

- add the audio media types
- make the crate no_std

### Other

- describe the weekly media types update and no_std in the README
- generate the media types with cargo xtask instead of build.rs

## [0.1.8](https://github.com/JonathanWoollett-Light/mime2/compare/v0.1.7...v0.1.8) - 2026-12-20

### Other

- add CI and MSRV shields to the README and fix its markdownlint issues
- allow doc_markdown in the generated docs, and format build.rs
- *(deps)* update Cargo.lock
- check, release and update dependencies as cargo-maintained does
