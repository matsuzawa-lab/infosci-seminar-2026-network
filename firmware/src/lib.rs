//! ハンズオンで使うM5Stack CoreS3のファームウェア。

#![no_std]

extern crate alloc;

pub mod board;
pub mod config;
pub mod display;
pub mod mqtt;
pub mod touch;
pub mod ui;
pub mod wifi;
