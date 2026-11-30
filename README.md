# Rustastic Password

`rpassword` makes it easy to read passwords from Rust code in console applications on all platforms, Unix, Windows, WASM and more.
It's similar to Linux's C function `getpass()` or Python's `getpass` module.

![rpassword logo and headline](rpassword.png)

## Usage

Add `rpassword` as a dependency in Cargo.toml:

```toml
[dependencies]
rpassword = "7.5"
```

Then use it in your code:

```rust
use std::io::{Cursor, Write};
use rpassword::{ConfigBuilder};

fn main() {
    // By default, reads and writes to the console, hides password as it is typed 
    let password = rpassword::prompt_password("Your password: ").unwrap();
    println!("Your password is {}", password);
    
    // Behavior is customizable to accommodate custom use-cases and testing
    // See documentation for more details
     let config = rpassword::ConfigBuilder::new()
         .input_data("my-password\n")
         .output_discard()
         .password_feedback_mask('*')
         .build();
    
     let password = rpassword::read_password_with_config(config).unwrap();
     println!("Your password is {}", password);
}
```

See examples and docs at [https://docs.rs/rpassword](https://docs.rs/rpassword).

See the upgrade path in [UPGRADE.md](UPGRADE.md).

## Caller-provided password storage

On native Unix and Windows, `prompt_password_into` accepts an empty buffer
implementing `PasswordBuffer` and returns that buffer directly:

```rust,no_run
use rpassword::{ConfigBuilder, prompt_password_into};

fn main() -> std::io::Result<()> {
    let bytes = prompt_password_into(
        "Password: ",
        ConfigBuilder::new().build(),
        Vec::<u8>::new(),
    )?;
    Ok(())
}
```

`String` and `Vec<u8>` use ordinary heap storage. A caller-owned implementation
can provide wiping or locked memory, including cleanup during growth and editing.
The interface borrows text through a scoped callback and propagates storage
errors. rpassword does not depend on a particular protected-memory library.
Existing password functions retain their signatures and return `String`.

## License

The source code is released under the Apache 2.0 license.
