//! Migration example for rpassword 7.4 => 7.5: move `*_from_bufread` calls to
//! `ConfigBuilder` and the `*_with_config` functions.
//!
//! In 7.5 the config API took owned readers and writers. The current crate is
//! 8.0, which borrowed its config I/O streams, so this runnable example uses
//! the 8.0 borrowed form as the migration reference while labeling the
//! historical 7.5 owned API in comments.

use rpassword::{ConfigBuilder, prompt_password_with_config, read_password_with_config};
use std::io::Cursor;

/*
// Before (7.4): deprecated *_from_bufread usage.
fn old_usage() {
    let mut input = Cursor::new("my-password\n");
    let password = rpassword::read_password_from_bufread(&mut input).unwrap();
    println!("Your password is '{}'", password);

    let mut input = Cursor::new("my-password\r\n");
    let mut output = Cursor::new(Vec::<u8>::new());
    let password = rpassword::prompt_password_from_bufread(
        &mut input,
        &mut output,
        "Your password: ",
    )
    .unwrap();
    println!("Your password is '{}'", password);
}

// Historical (7.5): owned reader/writer usage (does not compile on 8.0).
fn owned_usage() {
    let config = ConfigBuilder::new()
        .input_reader(Cursor::new("my-password\n"))
        .output_discard()
        .build();
    let password = read_password_with_config(config).unwrap();
    println!("Your password is '{}'", password);

    let config = ConfigBuilder::new()
        .input_reader(Cursor::new("my-password\r\n"))
        .output_writer(Cursor::new(Vec::<u8>::new()))
        .build();
    let password = prompt_password_with_config("Your password: ", config).unwrap();
    println!("Your password is '{}'", password);
}
*/

// Current (8.0): borrowed reader/writer form of the 7.5 config API migration.
fn read_password_from_reader() {
    println!("=== read_password_with_config(...) with borrowed input_reader ===");
    let mut input = Cursor::new("my-password\n");
    let config = ConfigBuilder::new()
        .input_reader(&mut input)
        .output_discard()
        .build();

    match read_password_with_config(config) {
        Ok(password) => println!("You entered: '{}'", password),
        Err(e) => eprintln!("Error: {}", e),
    }
}

fn prompt_password_to_writer() {
    println!("\n=== prompt_password_with_config(...) with borrowed input_reader/output_writer ===");
    let mut input = Cursor::new("my-password\r\n");
    let mut output = Cursor::new(Vec::<u8>::new());
    let config = ConfigBuilder::new()
        .input_reader(&mut input)
        .output_writer(&mut output)
        .build();

    match prompt_password_with_config("Your password: ", config) {
        Ok(password) => {
            println!("You entered: '{}'", password);
            println!(
                "Prompt written: '{}'",
                String::from_utf8_lossy(&output.into_inner())
            );
        }
        Err(e) => eprintln!("Error: {}", e),
    }
}

fn main() {
    read_password_from_reader();
    prompt_password_to_writer();
}
