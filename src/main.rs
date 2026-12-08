#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-dmintegrity — device-mapper integrity inspector.
//!
//! Usage:
//!   sigmaos-dmintegrity targets        # integrity targets + params
//!   sigmaos-dmintegrity status         # dm status for integrity targets
//!   sigmaos-dmintegrity all            # all dm target types

use dm_integrity as lib;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: sigmaos-dmintegrity <targets|status|all>");
        return ExitCode::from(2);
    }
    match args[1].as_str() {
        "targets" => match lib::table() {
            Ok(t) => {
                let v = lib::parse_table(&t);
                if v.is_empty() {
                    println!("no integrity targets");
                }
                for i in &v {
                    println!(
                        "{}: journal={} data={} mode={:?} hash={} buf={:?} fix={}",
                        i.name,
                        i.journal_dev,
                        i.data_dev,
                        i.mode,
                        i.hash,
                        i.buffer_sectors,
                        i.fix_payload
                    );
                }
                println!("{} integrity target(s)", v.len());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        },
        "status" => match (lib::table(), lib::status()) {
            (Ok(t), Ok(st)) => {
                let v = lib::parse_table(&t);
                for i in &v {
                    let s = st.get(&i.name).map(String::as_str).unwrap_or("?");
                    println!("{}: {}", i.name, s);
                }
                println!("{} integrity target(s)", v.len());
                ExitCode::SUCCESS
            }
            (Err(e), _) | (_, Err(e)) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        },
        "all" => match lib::table() {
            Ok(t) => {
                let m = lib::all_targets(&t);
                for (n, ty) in &m {
                    println!("{n}: {ty}");
                }
                println!("{} dm target(s)", m.len());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("usage: sigmaos-dmintegrity <targets|status|all>");
            ExitCode::from(2)
        }
    }
}
