# Upgrade Policy for `rpassword`

## Overview

This policy outlines the versioning and upgrade path for `rpassword`.

Please report any upgrading issues or feedback to the project's issue tracker.

## rpassword 7.4 => 7.5

**Before doing this, consider upgrading to 8.0, see the 7.4 => 8.0 migration path
further down.** There was a breaking change between 7.5 and 8.0. Migrating to 8.0
immediately means you have a single migration to do instead of two.

In 7.4, input was read with the `read_password_from_bufread` and
`prompt_password_from_bufread` functions. In 7.5 those functions are deprecated
in favor of `ConfigBuilder` and the `*_with_config` functions.

### Before (7.4):

```rust
use std::io::Cursor;
use rpassword::{prompt_password_from_bufread, read_password_from_bufread};

let mut input = Cursor::new("my-password\n");
let password = read_password_from_bufread(&mut input).unwrap();

let mut input = Cursor::new("my-password\r\n");
let mut output = Cursor::new(Vec::<u8>::new());
let password = prompt_password_from_bufread(&mut input, &mut output, "Your password: ").unwrap();
```

### After (7.5):

```rust
use std::io::Cursor;
use rpassword::{prompt_password_with_config, read_password_with_config, ConfigBuilder};

let config = ConfigBuilder::new()
    .input_reader(Cursor::new("my-password\n"))
    .output_discard()
    .build();
let password = read_password_with_config(config).unwrap();

let config = ConfigBuilder::new()
    .input_reader(Cursor::new("my-password\r\n"))
    .output_writer(Cursor::new(Vec::<u8>::new()))
    .build();
let password = prompt_password_with_config("Your password: ", config).unwrap();
```

See `examples/migrate_740_to_750.rs` for a runnable 7.4-to-7.5 example.

## rpassword 7.4 => 8.0

To move directly from 7.4 `*_from_bufread` calls to the 8.0 borrowed config
API, apply both migration stages:

1. Replace the deprecated `*_from_bufread` calls with `ConfigBuilder` and the
   `*_with_config` functions. This is required for 8.0, which removes the
   deprecated `*_from_bufread` functions.
2. Bind the reader and writer to local variables and pass them as `&mut`
   borrows instead of owned values (the 8.0 stage described below).

### Before (7.4)

```rust
use std::io::Cursor;
use rpassword::{prompt_password_from_bufread, read_password_from_bufread};

let mut input = Cursor::new("my-password\n");
let password = read_password_from_bufread(&mut input).unwrap();

let mut input = Cursor::new("my-password\r\n");
let mut output = Cursor::new(Vec::<u8>::new());
let password = prompt_password_from_bufread(&mut input, &mut output, "Your password: ").unwrap();
```

### After (8.0)

```rust
use std::io::Cursor;
use rpassword::{prompt_password_with_config, read_password_with_config, ConfigBuilder};

let mut input = Cursor::new("my-password\n");
let config = ConfigBuilder::new()
    .input_reader(&mut input)
    .output_discard()
    .build();
let password = read_password_with_config(config).unwrap();

let mut input = Cursor::new("my-password\r\n");
let mut output = Cursor::new(Vec::<u8>::new());
let config = ConfigBuilder::new()
    .input_reader(&mut input)
    .output_writer(&mut output)
    .build();
let password = prompt_password_with_config("Your password: ", config).unwrap();
```

See `examples/migrate_740_to_800.rs` for a runnable 7.4-to-8.0 example.

## rpassword 7.5 => 8.0

rpassword 8.0 makes two breaking changes from 7.5:

1. It removes the deprecated `read_password_from_bufread` and
   `prompt_password_from_bufread` functions.
2. Its config API moved `input_reader` and `output_writer` from owned, boxed
   readers/writers to mutable borrows held by the config.

Existing callers that used the removed functions must migrate to
`read_password_with_config` / `prompt_password_with_config`, and callers that
passed owned readers/writers need to bind them and pass `&mut` references.

### Before (7.5):

```rust
use std::io::Cursor;
use rpassword::{ConfigBuilder, prompt_password_with_config};

let config = ConfigBuilder::new()
    .input_reader(Cursor::new("my-password\n"))
    .output_writer(Cursor::new(Vec::<u8>::new()))
    .build();
let password = prompt_password_with_config("Your password: ", config).unwrap();
```

### After (8.0):

```rust
use std::io::Cursor;
use rpassword::{ConfigBuilder, prompt_password_with_config};

let mut input = Cursor::new("my-password\n");
let mut output = Cursor::new(Vec::<u8>::new());
let config = ConfigBuilder::new()
    .input_reader(&mut input)
    .output_writer(&mut output)
    .build();
let password = prompt_password_with_config("Your password: ", config).unwrap();
```

See `examples/migrate_750_to_800.rs` for a runnable migration example.

## Versioning Rules

### Patch Versions (`x.y.Z`)
- **Definition**: Bug fixes, performance improvements, and minor documentation updates.
- **Compatibility**: Fully backward-compatible. No breaking changes.
- **User Action**: Safe to upgrade without code modifications.

### Minor Versions (`x.Y.z`)
- **Definition**: New features, enhancements, and deprecations.
- **Compatibility**: Backward-compatible. Deprecated APIs remain functional but emit warnings.
- **User Action**:
    1. Upgrade to the latest minor version.
    2. Address deprecation warnings to prepare for the next major version.

### Major Versions (`X.y.z`)
- **Definition**: Breaking changes, API redesigns, or significant architectural shifts.
- **Compatibility**: Not backward-compatible. Deprecated APIs may be removed.
- **User Action**:
    1. Upgrade to the latest minor version of the current major release.
    2. Fix all deprecation warnings.
    3. Upgrade to the next major version.
