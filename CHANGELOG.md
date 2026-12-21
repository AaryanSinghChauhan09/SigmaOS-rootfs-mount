# Changelog

## Unreleased

### Added

- Add fstab parsing and mount orchestration commands (2026-12-06, `ce05b55`)
- Add persistent store and CLI over the component model (2026-12-06, `504edfd`)

### Changed

- declare orphaned fstab(5) module (parser + mount ordering) (2026-12-09, `2b41dba`)
- Replace item-store scaffold with backend-dispatch CLI (2026-12-08, `88b9cdc`)
- Remove rootfs-mount CRUD stub; fstab.rs is the real impl (2026-12-07, `7763b23`)
- Update wiki: Standardize format with AAA pattern, principles, architecture (2026-11-22, `b601c5f`)
