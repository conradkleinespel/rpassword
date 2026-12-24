//! Migration example for rpassword 7.4 => 8.0: move `*_from_bufread` calls
//! directly to the 8.0 borrowed `ConfigBuilder` API.
//!
//! The 7.4 wrappers are removed in 8.0, and 8.0's `input_reader` and
//! `output_writer` borrow `&mut` streams, so bind readers and writers first.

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
*/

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
